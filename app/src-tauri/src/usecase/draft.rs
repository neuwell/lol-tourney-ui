//! The draft (bans and picks) as the broadcast shows it, from the champion
//! select session the League client gives a spectator.

use std::collections::HashMap;

use serde::Serialize;

use crate::repository::lcu::{Action, ChampSelectSession, Member};
use crate::usecase::side::TeamSide;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DraftPhase {
    /// Before the first ban: players declare intents.
    Planning,
    BanPick,
    /// Everything locked; trades, runes and skins.
    Finalization,
    GameStarting,
    Unknown,
}

impl DraftPhase {
    fn from_lcu(phase: &str) -> Self {
        match phase {
            "PLANNING" => Self::Planning,
            "BAN_PICK" => Self::BanPick,
            "FINALIZATION" => Self::Finalization,
            "GAME_STARTING" => Self::GameStarting,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum DraftActionKind {
    Ban,
    Pick,
}

/// The turn in progress.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DraftTurn {
    pub side: TeamSide,
    pub kind: DraftActionKind,
    /// 1-based count of this side's bans (or picks) so far, this one included:
    /// "BLUE PICK 2".
    pub number: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DraftBan {
    /// The champion banned; `None` until locked (or for a skipped ban).
    pub champion_id: Option<i32>,
    /// The champion hovered while this ban is in progress.
    pub hover_id: Option<i32>,
    pub active: bool,
    /// The ban is over (locked, or skipped with nothing).
    pub done: bool,
}

/// One of a side's pick turns, in draft order (B1, B2, ...): what the
/// broadcast shows while it is still hidden who plays which role.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DraftPickTurn {
    /// The champion locked in on this turn.
    pub champion_id: Option<i32>,
    /// The champion hovered while this turn is in progress.
    pub hover_id: Option<i32>,
    pub active: bool,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DraftPick {
    #[cfg_attr(test, ts(type = "number"))]
    pub cell_id: i64,
    /// Riot ID game name; empty when the client hides it.
    pub player_name: String,
    /// `top`, `jungle`, `middle`, `bottom` or `utility`. Custom games assign
    /// none; then it is taken from the lobby order (top first).
    pub position: String,
    /// The champion locked in.
    pub champion_id: Option<i32>,
    /// The champion hovered while this player's pick is in progress.
    pub hover_id: Option<i32>,
    pub active: bool,
    /// Skin number of the champion (Data Dragon `<Champion>_<n>.jpg`).
    pub skin_num: u32,
    #[cfg_attr(test, ts(type = "number"))]
    pub spell1_id: u64,
    #[cfg_attr(test, ts(type = "number"))]
    pub spell2_id: u64,
    /// Which pick of the side this is in draft order (1-5), once it has a turn.
    pub pick_order: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct DraftTeam {
    /// Per player, in role order (top to support).
    pub picks: Vec<DraftPick>,
    /// Per pick turn, in draft order.
    pub pick_turns: Vec<DraftPickTurn>,
    /// In draft order.
    pub bans: Vec<DraftBan>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Draft {
    #[cfg_attr(test, ts(type = "number"))]
    pub game_id: u64,
    pub phase: DraftPhase,
    /// When the current phase (or turn) runs out, in epoch milliseconds on the
    /// League client's clock; `None` when it has no limit.
    pub ends_at_ms: Option<f64>,
    /// Length of the current phase (or turn), milliseconds.
    pub total_ms: f64,
    pub blue: DraftTeam,
    pub red: DraftTeam,
    pub turn: Option<DraftTurn>,
    /// Every pick is locked: the roles can be shown and the champions matched
    /// to their players.
    pub revealed: bool,
    /// Ban and pick turns finished / in all.
    pub steps_done: u32,
    pub steps_total: u32,
    /// ARAM: the champions on the bench, in the client's order. Empty in
    /// modes without one.
    pub bench: Vec<i32>,
}

fn side_of(member: &Member) -> TeamSide {
    if member.team == 2 {
        TeamSide::Red
    } else {
        TeamSide::Blue
    }
}

/// Role order, top first.
const ROLES: [&str; 5] = ["top", "jungle", "middle", "bottom", "utility"];

/// Puts a team's players in role order. A player whose role the client
/// didn't send (an AI player, or a custom game that assigns none) or whose
/// role another player already has gets the first role left, in lobby order;
/// the others keep theirs.
fn order_by_role(picks: &mut [DraftPick]) {
    let mut taken = [false; ROLES.len()];
    let mut unknown = Vec::new();
    for (i, p) in picks.iter().enumerate() {
        match ROLES.iter().position(|r| *r == p.position) {
            Some(r) if !taken[r] => taken[r] = true,
            _ => unknown.push(i),
        }
    }
    let mut left = (0..ROLES.len()).filter(|r| !taken[*r]);
    for i in unknown {
        picks[i].position = left.next().map_or("", |r| ROLES[r]).to_string();
    }
    let rank = |p: &DraftPick| {
        ROLES
            .iter()
            .position(|r| *r == p.position)
            .unwrap_or(ROLES.len())
    };
    // Stable: players with no role left (more than five) stay in lobby order, last.
    picks.sort_by_key(rank);
}

fn nonzero(id: i32) -> Option<i32> {
    (id > 0).then_some(id)
}

/// Ban and pick actions in draft order; other kinds (`ten_bans_reveal`) left out.
fn draft_actions(session: &ChampSelectSession) -> Vec<(&Action, DraftActionKind)> {
    session
        .actions
        .iter()
        .flatten()
        .filter_map(|a| match a.kind.as_str() {
            "ban" => Some((a, DraftActionKind::Ban)),
            "pick" => Some((a, DraftActionKind::Pick)),
            _ => None,
        })
        .collect()
}

/// `names` fills in players whose name champion select hides (by summoner id).
pub fn compute(session: &ChampSelectSession, names: &HashMap<u64, String>) -> Draft {
    let members: Vec<&Member> = session.my_team.iter().chain(&session.their_team).collect();
    let side_of_cell: HashMap<i64, TeamSide> =
        members.iter().map(|m| (m.cell_id, side_of(m))).collect();
    let actions = draft_actions(session);

    let mut blue = DraftTeam::default();
    let mut red = DraftTeam::default();
    let mut turn = None;
    // Per side and kind: how many turns so far, for "BLUE PICK 2" and the pick order.
    let mut counts: HashMap<(TeamSide, DraftActionKind), u32> = HashMap::new();
    let mut pick_order: HashMap<i64, u32> = HashMap::new();

    for (action, kind) in &actions {
        let Some(&side) = side_of_cell.get(&action.actor_cell_id) else {
            continue;
        };
        let count = counts.entry((side, *kind)).or_default();
        *count += 1;
        if action.is_in_progress && !action.completed && turn.is_none() {
            turn = Some(DraftTurn {
                side,
                kind: *kind,
                number: *count,
            });
        }
        match kind {
            DraftActionKind::Ban => {
                let team = if side == TeamSide::Blue {
                    &mut blue
                } else {
                    &mut red
                };
                team.bans.push(DraftBan {
                    champion_id: if action.completed {
                        nonzero(action.champion_id)
                    } else {
                        None
                    },
                    hover_id: if action.is_in_progress && !action.completed {
                        nonzero(action.champion_id)
                    } else {
                        None
                    },
                    active: action.is_in_progress && !action.completed,
                    done: action.completed,
                });
            }
            DraftActionKind::Pick => {
                pick_order.entry(action.actor_cell_id).or_insert(*count);
                let team = if side == TeamSide::Blue {
                    &mut blue
                } else {
                    &mut red
                };
                let active = action.is_in_progress && !action.completed;
                team.pick_turns.push(DraftPickTurn {
                    champion_id: if action.completed {
                        nonzero(action.champion_id)
                    } else {
                        None
                    },
                    hover_id: if active {
                        nonzero(action.champion_id)
                    } else {
                        None
                    },
                    active,
                    done: action.completed,
                });
            }
        }
    }

    let mut cells: Vec<&Member> = members.clone();
    cells.sort_by_key(|m| m.cell_id);
    for m in cells {
        let mine: Vec<&Action> = actions
            .iter()
            .filter(|(a, k)| *k == DraftActionKind::Pick && a.actor_cell_id == m.cell_id)
            .map(|(a, _)| *a)
            .collect();
        let in_progress = mine.iter().find(|a| a.is_in_progress && !a.completed);
        let locked = if mine.is_empty() {
            // No pick turn (blind modes, or the actions aren't shown): trust the member.
            nonzero(m.champion_id)
        } else if mine.iter().any(|a| a.completed) {
            // After trades in finalization the member holds the champion it ended up with.
            nonzero(m.champion_id).or_else(|| {
                mine.iter()
                    .rev()
                    .find(|a| a.completed)
                    .and_then(|a| nonzero(a.champion_id))
            })
        } else {
            None
        };
        let hover = in_progress
            .and_then(|a| nonzero(a.champion_id))
            .or_else(|| in_progress.and(nonzero(m.champion_id)));
        let champion = locked.or(hover);
        let skin_num = match champion {
            Some(c) if m.selected_skin_id / 1000 == c as i64 => (m.selected_skin_id % 1000) as u32,
            _ => 0,
        };
        let name = if m.game_name.is_empty() {
            names.get(&m.summoner_id).cloned().unwrap_or_default()
        } else {
            m.game_name.clone()
        };
        let pick = DraftPick {
            cell_id: m.cell_id,
            player_name: name,
            position: m.assigned_position.to_ascii_lowercase(),
            champion_id: locked,
            hover_id: if locked.is_none() { hover } else { None },
            active: in_progress.is_some(),
            skin_num,
            spell1_id: m.spell1_id,
            spell2_id: m.spell2_id,
            pick_order: pick_order.get(&m.cell_id).copied(),
        };
        if side_of(m) == TeamSide::Blue {
            blue.picks.push(pick);
        } else {
            red.picks.push(pick);
        }
    }

    order_by_role(&mut blue.picks);
    order_by_role(&mut red.picks);
    let pick_actions: Vec<_> = actions
        .iter()
        .filter(|(_, k)| *k == DraftActionKind::Pick)
        .collect();
    let revealed = !pick_actions.is_empty() && pick_actions.iter().all(|(a, _)| a.completed);

    let timer = &session.timer;
    Draft {
        game_id: session.game_id,
        phase: DraftPhase::from_lcu(&timer.phase),
        ends_at_ms: (!timer.is_infinite && timer.internal_now_in_epoch_ms > 0)
            .then(|| (timer.internal_now_in_epoch_ms + timer.adjusted_time_left_in_phase) as f64),
        total_ms: timer.total_time_in_phase as f64,
        blue,
        red,
        turn,
        revealed,
        steps_done: actions.iter().filter(|(a, _)| a.completed).count() as u32,
        steps_total: actions.len() as u32,
        bench: session
            .bench_champions
            .iter()
            .filter_map(|b| nonzero(b.champion_id))
            .collect(),
    }
}

/// Summoner ids whose name champion select left empty.
pub fn missing_names(session: &ChampSelectSession) -> Vec<u64> {
    session
        .my_team
        .iter()
        .chain(&session.their_team)
        .filter(|m| m.game_name.is_empty() && m.summoner_id > 0)
        .map(|m| m.summoner_id)
        .collect()
}

/// Game flow phases where no draft is under way or about to be played: the
/// client is in the lobby, queueing, or done with a game. The champion select
/// scene goes back to waiting. Any other phase (`ChampSelect`, `GameStart`,
/// `InProgress`, and any unknown) keeps the last draft on screen.
pub fn is_idle_phase(phase: &str) -> bool {
    matches!(
        phase,
        "None"
            | "Lobby"
            | "Matchmaking"
            | "CheckedIntoTournament"
            | "ReadyCheck"
            | "WaitingForStats"
            | "PreEndOfGame"
            | "EndOfGame"
            | "TerminatedInError"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_session() -> ChampSelectSession {
        serde_json::from_str(include_str!("../../../mock/lcu/session.json")).unwrap()
    }

    fn ids(bans: &[DraftBan]) -> Vec<Option<i32>> {
        bans.iter().map(|b| b.champion_id).collect()
    }

    /// mock/lcu/session.json: turn 18 of 20, blue's 4th pick hovering LeBlanc.
    #[test]
    fn mid_draft() {
        let d = compute(&mock_session(), &HashMap::new());
        assert_eq!(d.phase, DraftPhase::BanPick);
        assert_eq!(d.ends_at_ms, Some(1763450000000.0 + 27000.0));
        assert_eq!(d.total_ms, 30000.0);
        assert_eq!((d.steps_done, d.steps_total), (17, 20));
        assert_eq!(
            d.turn,
            Some(DraftTurn {
                side: TeamSide::Blue,
                kind: DraftActionKind::Pick,
                number: 4
            })
        );
        assert_eq!(
            ids(&d.blue.bans),
            vec![Some(268), Some(113), Some(526), Some(58), Some(68)]
        );
        assert_eq!(
            ids(&d.red.bans),
            vec![Some(429), Some(110), Some(897), Some(111), Some(57)]
        );
        assert!(d.blue.bans.iter().all(|b| b.done && !b.active));

        let blue: Vec<_> = d
            .blue
            .picks
            .iter()
            .map(|p| (p.cell_id, p.champion_id, p.hover_id, p.active))
            .collect();
        assert_eq!(
            blue,
            vec![
                (0, None, None, false),
                (1, Some(254), None, false),
                (2, None, Some(7), true),
                (3, Some(222), None, false),
                (4, Some(117), None, false),
            ]
        );
        let order: Vec<_> = d.blue.picks.iter().map(|p| p.pick_order).collect();
        assert_eq!(order, vec![Some(5), Some(1), Some(4), Some(2), Some(3)]);
        let red: Vec<_> = d.red.picks.iter().map(|p| p.champion_id).collect();
        assert_eq!(red, vec![None, Some(64), Some(238), Some(51), Some(412)]);

        assert!(!d.revealed);
        let turns: Vec<_> = d
            .blue
            .pick_turns
            .iter()
            .map(|t| (t.champion_id, t.hover_id, t.active))
            .collect();
        assert_eq!(
            turns,
            vec![
                (Some(254), None, false),
                (Some(222), None, false),
                (Some(117), None, false),
                (None, Some(7), true),
                (None, None, false),
            ]
        );
        let red_turns: Vec<_> = d.red.pick_turns.iter().map(|t| t.champion_id).collect();
        assert_eq!(
            red_turns,
            vec![Some(238), Some(64), Some(412), Some(51), None]
        );

        let mid = &d.blue.picks[2];
        assert_eq!(mid.player_name, "SupremeMidLaneWizard");
        assert_eq!(mid.position, "middle");
        assert_eq!((mid.spell1_id, mid.spell2_id), (4, 14));
    }

    #[test]
    fn bans_in_progress_and_pending() {
        let mut s = mock_session();
        // Back to the 4th ban (red's 2nd), hovering Rumble.
        for (i, a) in s.actions.iter_mut().flatten().enumerate() {
            a.completed = i < 3;
            a.is_in_progress = i == 3;
            if i == 3 {
                a.champion_id = 68;
            } else if i > 3 {
                a.champion_id = 0;
            }
        }
        for m in s.my_team.iter_mut().chain(s.their_team.iter_mut()) {
            m.champion_id = 0;
        }
        let d = compute(&s, &HashMap::new());
        assert_eq!(
            d.turn,
            Some(DraftTurn {
                side: TeamSide::Red,
                kind: DraftActionKind::Ban,
                number: 2
            })
        );
        let red = &d.red.bans;
        assert_eq!(red[0].champion_id, Some(429));
        assert!(red[1].active && red[1].hover_id == Some(68) && red[1].champion_id.is_none());
        assert!(!red[2].active && !red[2].done);
        assert!(d
            .blue
            .picks
            .iter()
            .chain(&d.red.picks)
            .all(|p| p.champion_id.is_none()));
    }

    #[test]
    fn finalization_uses_traded_champions_and_skins() {
        let mut s = mock_session();
        for a in s.actions.iter_mut().flatten() {
            a.completed = true;
            a.is_in_progress = false;
        }
        s.timer.phase = "FINALIZATION".to_string();
        // Blue's mid (cell 2) locked LeBlanc in the actions, then traded for Ahri with skin 2.
        s.my_team[2].champion_id = 103;
        s.my_team[2].selected_skin_id = 103002;
        // Cell 0 picked last; give its action the champion as the client would.
        for a in s.actions.iter_mut().flatten() {
            if a.kind == "pick" && a.actor_cell_id == 0 {
                a.champion_id = 516;
            }
        }
        let d = compute(&s, &HashMap::new());
        assert_eq!(d.phase, DraftPhase::Finalization);
        assert_eq!(d.turn, None);
        assert!(d.revealed);
        assert_eq!(d.steps_done, 20);
        assert_eq!(d.blue.picks[2].champion_id, Some(103));
        assert_eq!(d.blue.picks[2].skin_num, 2);
        // Cell 0's member has no champion in the fixture: falls back to the action's.
        assert_eq!(d.blue.picks[0].champion_id, Some(516));
    }

    #[test]
    fn picks_in_role_order() {
        let mut s = mock_session();
        // Lobby order support, top, jungle, middle, bottom.
        let roles = ["UTILITY", "top", "jungle", "middle", "bottom"];
        for (m, role) in s.my_team.iter_mut().zip(roles) {
            m.assigned_position = role.to_string();
        }
        let d = compute(&s, &HashMap::new());
        let cells: Vec<_> = d.blue.picks.iter().map(|p| p.cell_id).collect();
        assert_eq!(cells, vec![1, 2, 3, 4, 0]);
        assert_eq!(d.blue.picks[4].position, "utility");
    }

    #[test]
    fn players_without_a_role_get_the_roles_left() {
        let mut s = mock_session();
        // Lobby order: support, (AI), jungle, (AI), middle.
        let roles = ["utility", "", "jungle", "", "middle"];
        for (m, role) in s.my_team.iter_mut().zip(roles) {
            m.assigned_position = role.to_string();
        }
        let d = compute(&s, &HashMap::new());
        let got: Vec<_> = d
            .blue
            .picks
            .iter()
            .map(|p| (p.cell_id, p.position.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (1, "top"),
                (2, "jungle"),
                (4, "middle"),
                (3, "bottom"),
                (0, "utility")
            ]
        );
    }

    #[test]
    fn custom_games_take_roles_from_lobby_order() {
        let mut s = mock_session();
        for m in s.their_team.iter_mut() {
            m.assigned_position.clear();
        }
        // Two players on one role: the second gets a role left.
        s.my_team[0].assigned_position = "jungle".to_string();
        s.my_team[1].assigned_position = "jungle".to_string();
        let d = compute(&s, &HashMap::new());
        let roles = |team: &DraftTeam| -> Vec<(i64, String)> {
            team.picks
                .iter()
                .map(|p| (p.cell_id % 5, p.position.clone()))
                .collect()
        };
        let lobby = |order: [i64; 5]| -> Vec<(i64, String)> {
            order
                .into_iter()
                .zip(ROLES)
                .map(|(c, r)| (c, r.to_string()))
                .collect()
        };
        assert_eq!(roles(&d.red), lobby([0, 1, 2, 3, 4]));
        assert_eq!(roles(&d.blue), lobby([1, 0, 2, 3, 4]));
    }

    #[test]
    fn hidden_names_come_from_lookup() {
        let mut s = mock_session();
        s.their_team[0].game_name.clear();
        assert_eq!(missing_names(&s), vec![1005]);
        let names = HashMap::from([(1005, "Looked Up".to_string())]);
        assert_eq!(compute(&s, &names).red.picks[0].player_name, "Looked Up");
    }

    #[test]
    fn infinite_timer_has_no_end() {
        let mut s = mock_session();
        s.timer.is_infinite = true;
        assert_eq!(compute(&s, &HashMap::new()).ends_at_ms, None);
    }

    fn mayhem_session() -> ChampSelectSession {
        serde_json::from_str(include_str!("../../../mock/lcu/mayhem-session.json")).unwrap()
    }

    /// mock/lcu/mayhem-session.json: ARAM: Mayhem, 16 s into finalization.
    #[test]
    fn mayhem_keeps_lobby_order_and_reads_the_bench() {
        let d = compute(&mayhem_session(), &HashMap::new());
        assert_eq!(d.phase, DraftPhase::Finalization);
        assert_eq!(d.turn, None);
        assert!(d.blue.bans.is_empty() && d.red.bans.is_empty());
        // No positions: both teams stay in lobby order.
        let cells =
            |team: &DraftTeam| -> Vec<i64> { team.picks.iter().map(|p| p.cell_id).collect() };
        assert_eq!(cells(&d.blue), vec![0, 1, 2, 3, 4]);
        assert_eq!(cells(&d.red), vec![5, 6, 7, 8, 9]);
        // Cell 0 took Yorick, then swapped for Aphelios on the bench.
        assert_eq!(d.blue.picks[0].champion_id, Some(523));
        assert_eq!(d.blue.picks[0].skin_num, 9);
        // The bench of one team: the cards left, then Yorick given up.
        assert_eq!(d.bench, vec![51, 22, 64, 412, 111, 27, 83]);
    }

    #[test]
    fn mayhem_players_pick_at_the_same_time() {
        let mut s = mayhem_session();
        s.timer.phase = "BAN_PICK".to_string();
        for a in s.actions.iter_mut().flatten() {
            a.completed = false;
            a.is_in_progress = true;
            a.champion_id = 0;
        }
        for m in s.my_team.iter_mut().chain(s.their_team.iter_mut()) {
            m.champion_id = 0;
        }
        // Cell 1 has taken a champion already: the card left is on the bench.
        s.actions[0][1].completed = true;
        s.actions[0][1].is_in_progress = false;
        s.actions[0][1].champion_id = 103;
        s.my_team[1].champion_id = 103;
        s.bench_champions.retain(|b| b.champion_id == 22);
        let d = compute(&s, &HashMap::new());
        let picking: Vec<_> = d
            .blue
            .picks
            .iter()
            .chain(&d.red.picks)
            .map(|p| (p.active, p.champion_id))
            .collect();
        let mut expected = vec![(true, None); 10];
        expected[1] = (false, Some(103));
        assert_eq!(picking, expected);
        // The bench shows while the others are still picking.
        assert_eq!(d.bench, vec![22]);
    }

    #[test]
    fn the_draft_stays_until_the_lobby() {
        for phase in ["Lobby", "None", "EndOfGame", "Matchmaking"] {
            assert!(is_idle_phase(phase), "{phase}");
        }
        for phase in [
            "ChampSelect",
            "GameStart",
            "InProgress",
            "Reconnect",
            "Something",
        ] {
            assert!(!is_idle_phase(phase), "{phase}");
        }
    }
}
