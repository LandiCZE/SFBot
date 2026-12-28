//! Legendary dungeon ("IADungeon") event autopilot.
//!
//! Walks the dungeon state machine a few steps per bot cycle: enter the run,
//! pick doors, fight, loot, collect keys, pick gems. Mushrooms are never
//! spent: while the character is healing after a death we just wait.
//!
//! The server protocol for some rooms is only partly documented by sf-api,
//! so each state yields an ordered list of candidate commands. A rejected
//! command costs nothing, so we fall through to the next one.

use sf_api::command::Command;
use sf_api::gamestate::GameState;
use sf_api::gamestate::items::PlayerItemPosition;
use sf_api::gamestate::legendary_dungeon::{
    Door, DoorType, LegendaryDungeonStatus, RPSChoice, RoomEncounter, RoomStatus, RoomType,
};
use sf_api::session::SimpleSession;
use std::time::{Duration, Instant};
use tokio::time::sleep;

/// Dungeon steps taken per bot cycle at most.
const MAX_STEPS_PER_CYCLE: usize = 8;
/// Pause between two dungeon steps.
const STEP_DELAY: Duration = Duration::from_millis(700);
/// How long to leave the dungeon alone after getting stuck.
const STUCK_BACKOFF: Duration = Duration::from_secs(5 * 60);
/// Accepted commands in a row that did not change the dungeon state before
/// we consider ourselves stuck.
const MAX_NO_CHANGE: u8 = 2;

#[derive(Default)]
pub struct Autopilot {
    backoff_until: Option<Instant>,
    waiting_logged: bool,
}

/// What to do in the current dungeon state.
struct Plan {
    /// Short description of the state, for the log.
    label: &'static str,
    /// Commands to try, in order, until the server accepts one.
    candidates: Vec<Command>,
    /// Why there is nothing to do, if `candidates` is empty and the state is
    /// worth mentioning in the log.
    waiting: Option<&'static str>,
}

impl Plan {
    fn go(label: &'static str, candidates: Vec<Command>) -> Self {
        Plan {
            label,
            candidates,
            waiting: None,
        }
    }

    fn wait(label: &'static str, why: &'static str) -> Self {
        Plan {
            label,
            candidates: Vec::new(),
            waiting: Some(why),
        }
    }

    fn idle(label: &'static str) -> Self {
        Plan {
            label,
            candidates: Vec::new(),
            waiting: None,
        }
    }
}

/// Keys needed to open a door of this type.
fn keys_needed(typ: DoorType) -> u32 {
    match typ {
        DoorType::LockedDoor | DoorType::EpicDoor => 1,
        DoorType::DoubleLockedDoor => 2,
        _ => 0,
    }
}

/// How much we want to walk through a door. `None` = cannot be opened.
fn door_score(door: &Door, keys: u32) -> Option<i32> {
    if keys_needed(door.typ) > keys {
        return None;
    }
    let base = match door.typ {
        DoorType::Blocked => return None,
        DoorType::EpicDoor => 100,
        DoorType::BlessingDoor => 90,
        DoorType::GoldenDoor => 80,
        DoorType::KeyMasterShop => 70,
        DoorType::Boss1 | DoorType::Boss2 => 60,
        DoorType::OpenDoor => 55,
        DoorType::LockedDoor => 50,
        DoorType::DoubleLockedDoor => 45,
        DoorType::MysteryDoor => 40,
        DoorType::Wheel => 35,
        DoorType::Monster1 | DoorType::Monster2 | DoorType::Monster3 => 30,
        DoorType::TrialRoom1
        | DoorType::TrialRoom2
        | DoorType::TrialRoom3
        | DoorType::TrialRoom4
        | DoorType::TrialRoom5 => 30,
        DoorType::TrialRoomExit => 25,
        // Hungry doors eat fortress resources / hourglasses.
        DoorType::Wood
        | DoorType::Stone
        | DoorType::Souls
        | DoorType::Metal
        | DoorType::Arcane
        | DoorType::QuicksandGlasses => 20,
        DoorType::CursedDoor => 10,
        DoorType::SacrificialDoor => 5,
        DoorType::Unknown => 1,
    };
    let trap_penalty = if door.trap.is_some() { 15 } else { 0 };
    Some(base - trap_penalty)
}

fn plan(gs: &GameState) -> Plan {
    use LegendaryDungeonStatus as Status;

    match gs.legendary_dungeon.status() {
        Status::Unavailable => Plan::idle("unavailable"),
        Status::Ended(_) => Plan::idle("ended"),
        Status::NotEntered(theme) => Plan::go(
            "not entered",
            vec![Command::LegendaryDungeonEnter { theme }],
        ),
        Status::Healing { .. } => {
            // Anything we could send here risks paying mushrooms for a heal.
            Plan::wait("healing", "character is healing after a death")
        }
        Status::TakeItem { items, .. } => {
            let Some(item) = items.first() else {
                return Plan::idle("take item");
            };
            match gs.character.inventory.free_slot() {
                Some(bag_pos) => Plan::go(
                    "take item",
                    vec![Command::LegendaryDungeonTakeItem {
                        item_idx: 0,
                        inventory_to: PlayerItemPosition::from(bag_pos),
                        item_ident: item.command_ident(),
                    }],
                ),
                None => Plan::wait("take item", "backpack is full, cannot take the dungeon item"),
            }
        }
        Status::DoorSelect { dungeon, doors } => {
            let mut scored: Vec<(usize, DoorType, i32)> = doors
                .iter()
                .enumerate()
                .filter_map(|(pos, d)| door_score(d, dungeon.keys).map(|s| (pos, d.typ, s)))
                .collect();
            // Best door first; the other one stays as a fallback.
            scored.sort_by(|a, b| b.2.cmp(&a.2));
            Plan::go(
                "door select",
                scored
                    .into_iter()
                    .map(|(pos, typ, _)| Command::LegendaryDungeonPickDoor { pos, typ })
                    .collect(),
            )
        }
        Status::PickGem { available_gems, .. } => {
            // Prefer a gem without a special disadvantage.
            let pick = available_gems
                .iter()
                .find(|g| g.disadvantage_effect.is_none())
                .or_else(|| available_gems.first());
            match pick {
                Some(g) => Plan::go(
                    "pick gem",
                    vec![Command::LegendaryDungeonPickGem { gem_type: g.typ }],
                ),
                // Boss room without a gem offer: try to move on.
                None => Plan::go(
                    "boss room",
                    vec![
                        Command::LegendaryDungeonForcedContinue,
                        Command::LegendaryDungeonMonsterCollectKey,
                    ],
                ),
            }
        }
        Status::Room {
            status,
            encounter,
            typ,
            ..
        } => room_plan(status, encounter, typ),
        Status::Unknown => Plan::go(
            "unknown state",
            vec![
                Command::LegendaryDungeonForcedContinue,
                Command::LegendaryDungeonMonsterCollectKey,
            ],
        ),
    }
}

/// Rooms where interacting is a gamble (curse / hp loss / key loss) or a
/// shop, and where walking out has no consequences.
fn is_skip_room(typ: RoomType) -> bool {
    matches!(
        typ,
        RoomType::KeyMasterShop
            | RoomType::KeyToFailureShop
            | RoomType::RockPaperScissors
            | RoomType::WheelOfFortune
            | RoomType::SpiderWeb
            | RoomType::RainbowRoom
    )
}

fn room_plan(status: RoomStatus, encounter: RoomEncounter, typ: RoomType) -> Plan {
    let is_monster = matches!(encounter, RoomEncounter::Monster(_));
    match status {
        RoomStatus::Entered => {
            if is_monster {
                return Plan::go(
                    "monster room",
                    vec![
                        Command::LegendaryDungeonMonsterFight,
                        Command::LegendaryDungeonRoomInteract,
                    ],
                );
            }
            if is_skip_room(typ) {
                return Plan::go(
                    "optional room (skipping)",
                    vec![
                        Command::LegendaryDungeonRoomLeave,
                        Command::LegendaryDungeonForcedContinue,
                    ],
                );
            }
            match typ {
                // Chests, crates, corpses, barrels.
                RoomType::Generic
                | RoomType::Encounter
                | RoomType::BossRoom
                | RoomType::FinalBossRoom => Plan::go(
                    "encounter room",
                    vec![
                        Command::LegendaryDungeonEncounterInteract,
                        Command::LegendaryDungeonForcedContinue,
                        Command::LegendaryDungeonEncounterLeave,
                    ],
                ),
                RoomType::Empty => Plan::go(
                    "empty room",
                    vec![
                        Command::LegendaryDungeonForcedContinue,
                        Command::LegendaryDungeonRoomLeave,
                    ],
                ),
                // Never send RoomLeave here: in the flooded room it means
                // drowning, and for unknown rooms we cannot tell.
                _ => Plan::go(
                    "special room",
                    vec![
                        Command::LegendaryDungeonRoomInteract,
                        Command::LegendaryDungeonMonsterFight,
                        Command::LegendaryDungeonForcedContinue,
                    ],
                ),
            }
        }
        RoomStatus::Interacted => {
            if is_monster {
                Plan::go(
                    "monster defeated",
                    vec![
                        Command::LegendaryDungeonMonsterCollectKey,
                        Command::LegendaryDungeonForcedContinue,
                    ],
                )
            } else {
                Plan::go(
                    "room interacted",
                    vec![
                        Command::LegendaryDungeonForcedContinue,
                        Command::LegendaryDungeonMonsterCollectKey,
                    ],
                )
            }
        }
        RoomStatus::Special => match typ {
            RoomType::RockPaperScissors => Plan::go(
                "rock paper scissors",
                vec![
                    Command::LegendaryDungeonPlayRPC {
                        choice: RPSChoice::Rock,
                    },
                    Command::LegendaryDungeonForcedContinue,
                ],
            ),
            t if is_skip_room(t) => Plan::go(
                "optional room (leaving)",
                vec![
                    Command::LegendaryDungeonRoomLeave,
                    Command::LegendaryDungeonForcedContinue,
                ],
            ),
            _ => Plan::go(
                "special room event",
                vec![
                    Command::LegendaryDungeonForcedContinue,
                    Command::LegendaryDungeonRoomInteract,
                    Command::LegendaryDungeonMonsterCollectKey,
                ],
            ),
        },
        RoomStatus::Finished => Plan::go(
            "room finished",
            vec![
                Command::LegendaryDungeonForcedContinue,
                Command::LegendaryDungeonMonsterCollectKey,
            ],
        ),
    }
}

fn fingerprint(gs: &GameState) -> String {
    format!("{:?}", gs.legendary_dungeon.status())
}

impl Autopilot {
    /// Advances the legendary dungeon by up to `MAX_STEPS_PER_CYCLE` steps.
    pub async fn run(&mut self, session: &mut SimpleSession, dry_run: bool) {
        if self.backoff_until.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.backoff_until = None;

        let mut no_change: u8 = 0;
        for step in 0..MAX_STEPS_PER_CYCLE {
            let (plan, before): (Plan, String) = match session.game_state() {
                Some(gs) => (self::plan(gs), fingerprint(gs)),
                None => return,
            };

            if plan.candidates.is_empty() {
                if let Some(why) = plan.waiting {
                    if !self.waiting_logged {
                        tracing::info!(state = plan.label, "legendary dungeon: waiting — {why}");
                        self.waiting_logged = true;
                    }
                }
                return;
            }
            self.waiting_logged = false;

            if dry_run {
                tracing::info!(
                    state = plan.label,
                    cmd = ?plan.candidates[0],
                    "legendary dungeon: dry run, would send"
                );
                return;
            }

            if step > 0 {
                sleep(STEP_DELAY).await;
            }

            let mut accepted = false;
            for cmd in plan.candidates {
                let res = session.send_command(&cmd).await.map(|_| ());
                match res {
                    Ok(()) => {
                        tracing::info!(state = plan.label, ?cmd, "legendary dungeon: step");
                        accepted = true;
                        break;
                    }
                    Err(e) => {
                        tracing::debug!(state = plan.label, ?cmd, "legendary dungeon: rejected: {e:#}");
                        // A failed command wipes sf-api's gamestate.
                        if session.game_state().is_none() {
                            if let Err(e) = session.send_command(Command::Update).await {
                                tracing::warn!("Update after legendary dungeon step failed: {e:#}");
                                return;
                            }
                        }
                    }
                }
            }

            if !accepted {
                self.backoff(plan.label, "server rejected every option");
                return;
            }

            let after = session.game_state().map(fingerprint);
            if after.as_deref() == Some(before.as_str()) {
                no_change += 1;
                if no_change >= MAX_NO_CHANGE {
                    self.backoff(plan.label, "commands accepted but nothing changes");
                    return;
                }
            } else {
                no_change = 0;
            }
        }
    }

    fn backoff(&mut self, state: &'static str, why: &'static str) {
        self.backoff_until = Some(Instant::now() + STUCK_BACKOFF);
        tracing::warn!(
            state,
            mins = STUCK_BACKOFF.as_secs() / 60,
            "legendary dungeon: stuck ({why}) — backing off"
        );
    }
}
