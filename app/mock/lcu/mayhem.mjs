// Mock of the League client's champion select (LCU `/lol-champ-select/v1/session`)
// in ARAM: Mayhem, replayed in time.
//
// Timeline (from `start`, in seconds; the real lengths):
//   0 .. PICK_SEC                     BAN_PICK: every player is offered two
//     champions (cards), or three with a "blessing", and takes one, all at
//     the same time. Each has one `pick` action, in a single turn, in
//     progress until its champion is in. The cards a player leaves go on
//     the team's bench at once. A player who takes none gets the first card
//     when the time is up
//   then FINALIZATION_SEC             FINALIZATION: players swap with their
//     team's bench and choose skins and spells
//   then GAME_STARTING_SEC            GAME_STARTING
//   then the session is gone (404), as after the game has loaded
//
// Shapes and timings follow a session recorded in a custom Mayhem game
// (queue 3270, game mode KIWI) on 2026-12-04, as a player: no bans, no
// positions, `benchEnabled`, and a swap changes both the member's and its
// action's champion. The cards, the bench during BAN_PICK and its size (ten
// places a team) follow the League client's own champion select (patch
// 16.23), which completes the pick when a card is clicked.
//
// That game had one player. The session has a single `benchChampions`, and
// what it holds for a spectator of two full teams is not known: assumed here
// are both teams' picks and the bench of team 1 (a spectator's `myTeam`).

export const PICK_SEC = 15;
export const FINALIZATION_SEC = 30;
export const GAME_STARTING_SEC = 3;

const SPELL = { flash: 4, mark: 32, ghost: 6, heal: 7, ignite: 14, exhaust: 3, barrier: 21, clarity: 13 };

// Cells 0-4 are team 1, 5-9 team 2, in lobby order.
//   cards: the champions offered (two, or three with a blessing); the first is the one taken
//   pickAt: seconds into BAN_PICK when it is taken (PICK_SEC: left to the clock)
//   swaps: [seconds into finalization, champion taken from the team's bench]
//   skins: [seconds into finalization, skin number] from then on
//   spells: [seconds into finalization, spell 1, spell 2] from then on
const MEMBERS = [
  // The recorded player: Yorick, then Aphelios from the bench with a skin, then back to the default skin.
  { name: "Riot Tuxedo", cards: [83, 27, 523], pickAt: 15, swaps: [[9, 523]], skins: [[9, 9], [22, 0]], spells: [[0, "mark", "flash"], [15, "ignite", "flash"], [18, "ghost", "flash"]] },
  { name: "Player 1", cards: [103, 22], pickAt: 4, swaps: [], skins: [[0, 2], [6, 14]], spells: [[0, "mark", "flash"]] },
  { name: "SupremeMidLaneWizard", cards: [157, 64], pickAt: 7, swaps: [], skins: [[3, 9]], spells: [[0, "mark", "flash"]] },
  { name: "Player 3", cards: [53, 412, 111], pickAt: 11, swaps: [[20, 111]], skins: [[0, 0]], spells: [[0, "mark", "exhaust"]] },
  { name: "Player 4", cards: [222, 51], pickAt: 2, swaps: [], skins: [[0, 1], [12, 29]], spells: [[0, "heal", "flash"]] },
  { name: "Riot Gene", cards: [122, 86], pickAt: 6, swaps: [], skins: [[5, 15]], spells: [[0, "mark", "flash"]] },
  { name: "Player 6", cards: [45, 61, 134], pickAt: 15, swaps: [], skins: [[0, 8]], spells: [[0, "clarity", "flash"]] },
  { name: "Player 7", cards: [202, 81], pickAt: 9, swaps: [[14, 81]], skins: [[0, 1], [14, 0], [19, 5]], spells: [[0, "heal", "flash"], [16, "barrier", "flash"]] },
  { name: "Player 8", cards: [37, 117], pickAt: 3, swaps: [], skins: [[0, 6]], spells: [[0, "mark", "flash"]] },
  { name: "Player 9", cards: [59, 254], pickAt: 13, swaps: [], skins: [[0, 0]], spells: [[0, "mark", "flash"]] },
];

const teamOf = (cell) => (cell < 5 ? 1 : 2);
// The team whose bench the session carries (see the note on spectators above).
const BENCH_TEAM = 1;

/** The last of `changes` (each starting with its time) at or before `sec`. */
const lastAt = (changes, sec) => changes.filter(([at]) => at <= sec).at(-1);

/** The session `t` seconds into champion select, or null once it has ended. */
export const sessionAt = (t, { now = Date.now() } = {}) => {
  if (t >= PICK_SEC + FINALIZATION_SEC + GAME_STARTING_SEC) return null;
  const picking = t < PICK_SEC;
  // Seconds into finalization (it lasts into GAME_STARTING).
  const final = t - PICK_SEC;

  // The champion each player holds, and each team's bench (at most ten
  // champions: five players leave one or two cards each). In time order:
  // a pick puts the cards left on the bench, a swap takes one from it and
  // puts the champion given up at its end.
  const champions = MEMBERS.map(() => 0);
  const benches = { 1: [], 2: [] };
  const picks = MEMBERS.map((m, cell) => ({ at: m.pickAt, cell }))
    .filter((p) => p.at <= t)
    .sort((a, b) => a.at - b.at);
  for (const { cell } of picks) {
    const [taken, ...left] = MEMBERS[cell].cards;
    champions[cell] = taken;
    benches[teamOf(cell)].push(...left);
  }
  const swaps = MEMBERS.flatMap((m, cell) => m.swaps.map(([at, champion]) => ({ at, cell, champion })))
    .filter((s) => !picking && s.at <= final)
    .sort((a, b) => a.at - b.at);
  for (const { cell, champion } of swaps) {
    const bench = benches[teamOf(cell)];
    bench.splice(bench.indexOf(champion), 1);
    bench.push(champions[cell]);
    champions[cell] = champion;
  }

  const members = MEMBERS.map((m, cell) => {
    const championId = champions[cell];
    const [, spell1, spell2] = lastAt(m.spells, Math.max(0, final));
    const skin = picking ? 0 : (lastAt(m.skins, final)?.[1] ?? 0);
    return {
      assignedPosition: "",
      cellId: cell,
      championId,
      championPickIntent: 0,
      gameName: m.name,
      tagLine: "JP1",
      nameVisibilityType: "VISIBLE",
      puuid: `mock-puuid-${cell}`,
      selectedSkinId: championId * 1000 + (championId ? skin : 0),
      spell1Id: SPELL[spell1],
      spell2Id: SPELL[spell2],
      summonerId: 1000 + cell,
      team: teamOf(cell),
      wardSkinId: -1,
    };
  });

  // One turn: everyone picks at the same time.
  const actions = [
    members.map((m, cell) => ({
      actorCellId: cell,
      championId: m.championId,
      completed: m.championId !== 0,
      id: cell,
      isAllyAction: cell < 5,
      isInProgress: m.championId === 0,
      pickTurn: 0,
      type: "pick",
    })),
  ];

  let phase, left, total;
  if (picking) [phase, left, total] = ["BAN_PICK", (PICK_SEC - t) * 1000, PICK_SEC * 1000];
  else if (final < FINALIZATION_SEC) [phase, left, total] = ["FINALIZATION", (FINALIZATION_SEC - final) * 1000, FINALIZATION_SEC * 1000];
  else [phase, left, total] = ["GAME_STARTING", 0, 0];

  return {
    actions,
    allowBattleBoost: true,
    allowRerolling: true,
    allowSkinSelection: true,
    allowSubsetChampionPicks: true,
    bans: { myTeamBans: [], numBans: 0, theirTeamBans: [] },
    benchChampions: benches[BENCH_TEAM].map((championId) => ({ championId, isPriority: false })),
    benchEnabled: true,
    chatDetails: { mucJwtDto: {}, multiUserChatId: "", multiUserChatPassword: "" },
    counter: 2,
    gameId: 6400000002,
    hasSimultaneousBans: true,
    hasSimultaneousPicks: true,
    isCustomGame: true,
    isSpectating: true,
    localPlayerCellId: -1,
    lockedEventIndex: -1,
    myTeam: members.slice(0, 5),
    pickOrderSwaps: [],
    positionSwaps: [],
    queueId: 3270,
    rerollsRemaining: 0,
    skipChampionSelect: false,
    theirTeam: members.slice(5),
    timer: {
      adjustedTimeLeftInPhase: Math.round(Math.max(0, left)),
      internalNowInEpochMs: now,
      isInfinite: false,
      phase,
      totalTimeInPhase: total,
    },
    trades: [],
  };
};

