// Mock of the League client's champion select (LCU `/lol-champ-select/v1/session`)
// as a spectator of a tournament-draft custom game sees it, replayed in time.
//
// Timeline (from `start`, in seconds of the draft clock):
//   0 .. PLANNING_SEC                 PLANNING (no actions yet)
//   then STEPS.length turns of `stepSec` each (BAN_PICK): a champion is
//     hovered after 35% of the turn and locked at its end
//   then FINALIZATION_SEC             FINALIZATION (everything locked; skins chosen)
//   then GAME_STARTING_SEC            GAME_STARTING
//   then the session is gone (404), as after the game has loaded
//
// Shapes follow the real session; only the fields the app reads, plus a few
// common ones, are filled in.

export const PLANNING_SEC = 3;
export const FINALIZATION_SEC = 15;
export const GAME_STARTING_SEC = 5;
/** Tournament draft gives 30 s a turn; the mock's turns are shorter (stepSec). */
const TURN_MS = 30_000;
const HOVER_AT = 0.35;

const SPELL = { flash: 4, teleport: 12, smite: 11, ignite: 14, heal: 7, exhaust: 3 };

// 0-4 are blue (team 1), 5-9 red (team 2), in role order. Same players
// and champions as mock/db.json's playerlist. `skins`: the skin chosen in
// finalization, as [seconds into finalization, skin number] from then on.
// Some change their minds while the skin art is rising on the broadcast
// (from about 2.5 s in, over 10 s: until about 12.5 s).
const MEMBERS = [
  { name: "Riot Tuxedo", position: "top", spells: ["flash", "teleport"], skins: [[0, 1]] },
  { name: "Player 1", position: "jungle", spells: ["flash", "smite"], skins: [[0, 1]] },
  // Ahri: three times.
  { name: "SupremeMidLaneWizard", position: "middle", spells: ["flash", "ignite"], skins: [[0, 2], [4, 14], [7, 7], [11, 15]] },
  // Jinx: once, early.
  { name: "Player 3", position: "bottom", spells: ["flash", "heal"], skins: [[0, 1], [6, 29]] },
  { name: "Player 4", position: "utility", spells: ["flash", "exhaust"], skins: [[0, 3]] },
  // Darius: once, late.
  { name: "Riot Gene", position: "top", spells: ["flash", "teleport"], skins: [[0, 1], [10.5, 15]] },
  // Lee Sin: once, midway.
  { name: "Player 6", position: "jungle", spells: ["flash", "smite"], skins: [[0, 3], [9, 11]] },
  { name: "Player 7", position: "middle", spells: ["flash", "ignite"], skins: [[0, 1]] },
  { name: "Player 8", position: "bottom", spells: ["flash", "heal"], skins: [[0, 1]] },
  // Thresh: from the default skin, just after the rise has started.
  { name: "Player 9", position: "utility", spells: ["flash", "exhaust"], skins: [[0, 0], [3.5, 13]] },
];

/**
 * The cell each of MEMBERS sits in: the lobby isn't in role order. As a
 * spectator may see it, champion select has no roles; the lobby does.
 */
const CELL = [2, 0, 4, 1, 3, 7, 9, 5, 8, 6];
const byCell = (list) => list.map((_, cell) => list[CELL.indexOf(cell)]);

/** The lobby (`/lol-lobby/v2/lobby`), with the roles the players picked. */
export const lobby = () => {
  const slots = byCell(
    MEMBERS.map((m, i) => ({
      botPosition: "NONE",
      firstPositionPreference: m.position.toUpperCase(),
      isBot: false,
      isSpectator: false,
      puuid: `mock-puuid-${i}`,
      secondPositionPreference: "UNSELECTED",
      summonerId: 1000 + i,
      teamId: 0,
    }))
  );
  return {
    gameConfig: {
      customSpectators: [],
      customTeam100: slots.slice(0, 5),
      customTeam200: slots.slice(5),
      isCustom: true,
      queueId: 3130,
    },
  };
};

/** The skin `m` has chosen `sec` seconds into finalization. */
const skinAt = (m, sec) => m.skins.filter(([at]) => at <= sec).at(-1)?.[1] ?? 0;

// Tournament draft: ban 3 each, pick 3 each (B R R B B R), ban 2 each, pick 2 each (R B B R).
// [type, actor (in MEMBERS), champion id, champion hovered first (changed mind)]
export const STEPS = [
  ["ban", 0, 268], // Azir
  ["ban", 5, 429], // Kalista
  ["ban", 1, 113], // Sejuani
  ["ban", 6, 110, 68], // Varus (hovered Rumble first)
  ["ban", 2, 526], // Rell
  ["ban", 7, 897], // K'Sante
  ["pick", 1, 254], // B1 Vi
  ["pick", 7, 238], // R1 Zed
  ["pick", 6, 64], // R2 Lee Sin
  ["pick", 3, 222], // B2 Jinx
  ["pick", 4, 117], // B3 Lulu
  ["pick", 9, 412], // R3 Thresh
  ["ban", 8, 111], // Nautilus
  ["ban", 3, 58], // Renekton
  ["ban", 9, 57], // Maokai
  ["ban", 4, 68], // Rumble
  ["pick", 8, 51], // R4 Caitlyn
  ["pick", 2, 103, 7], // B4 Ahri (hovered LeBlanc first)
  ["pick", 0, 516], // B5 Ornn
  ["pick", 5, 122], // R5 Darius
];

/** The session `t` seconds into the draft, or null once it has ended. */
export const sessionAt = (t, { stepSec = 6, now = Date.now() } = {}) => {
  const draftEnd = PLANNING_SEC + STEPS.length * stepSec;
  if (t >= draftEnd + FINALIZATION_SEC + GAME_STARTING_SEC) return null;

  // Which turn is in progress, and how far into it.
  const turn = t < PLANNING_SEC ? -1 : Math.min(STEPS.length, Math.floor((t - PLANNING_SEC) / stepSec));
  const into = t < PLANNING_SEC ? 0 : (t - PLANNING_SEC - turn * stepSec) / stepSec;

  const actions = STEPS.map(([type, cell, champion, firstHover], i) => {
    const completed = i < turn;
    const inProgress = i === turn;
    let championId = 0;
    if (completed) championId = champion;
    else if (inProgress && into >= HOVER_AT) championId = firstHover && into < 0.7 ? firstHover : champion;
    return [
      {
        id: i + 1,
        actorCellId: CELL[cell],
        championId,
        completed,
        isAllyAction: false,
        isInProgress: inProgress,
        pickTurn: i + 1,
        type,
      },
    ];
  });

  const finalization = t >= draftEnd;
  const lockedChampion = (cell) => {
    const i = STEPS.findIndex(([type, c]) => type === "pick" && c === cell);
    return i >= 0 && i < turn ? STEPS[i][2] : 0;
  };
  const members = byCell(MEMBERS.map((m, cell) => {
    const championId = lockedChampion(cell);
    return {
      assignedPosition: "",
      cellId: CELL[cell],
      championId,
      championPickIntent: 0,
      gameName: m.name,
      tagLine: "JP1",
      nameVisibilityType: "VISIBLE",
      puuid: `mock-puuid-${cell}`,
      selectedSkinId: championId * 1000 + (finalization ? skinAt(m, t - draftEnd) : 0),
      spell1Id: SPELL[m.spells[0]],
      spell2Id: SPELL[m.spells[1]],
      summonerId: 1000 + cell,
      team: cell < 5 ? 1 : 2,
      wardSkinId: -1,
    };
  }));

  let phase, left, total;
  if (t < PLANNING_SEC) [phase, left, total] = ["PLANNING", (PLANNING_SEC - t) * 1000, PLANNING_SEC * 1000];
  else if (!finalization) [phase, left, total] = ["BAN_PICK", TURN_MS - into * stepSec * 1000, TURN_MS];
  else if (t < draftEnd + FINALIZATION_SEC)
    [phase, left, total] = ["FINALIZATION", (draftEnd + FINALIZATION_SEC - t) * 1000, FINALIZATION_SEC * 1000];
  else
    [phase, left, total] = [
      "GAME_STARTING",
      (draftEnd + FINALIZATION_SEC + GAME_STARTING_SEC - t) * 1000,
      GAME_STARTING_SEC * 1000,
    ];

  const banned = (team) =>
    actions
      .flat()
      .filter((a) => a.type === "ban" && a.completed && (a.actorCellId < 5) === (team === 1))
      .map((a) => a.championId);

  return {
    actions: t < PLANNING_SEC ? [] : actions,
    allowBattleBoost: false,
    allowRerolling: false,
    allowSkinSelection: true,
    bans: { myTeamBans: banned(1), numBans: 10, theirTeamBans: banned(2) },
    benchEnabled: false,
    chatDetails: { mucJwtDto: {}, multiUserChatId: "", multiUserChatPassword: "" },
    counter: turn + 1,
    gameId: 6400000001,
    hasSimultaneousBans: false,
    hasSimultaneousPicks: false,
    isCustomGame: true,
    isSpectating: true,
    localPlayerCellId: -1,
    lockedEventIndex: -1,
    myTeam: members.slice(0, 5),
    pickOrderSwaps: [],
    recoveryCounter: 0,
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
