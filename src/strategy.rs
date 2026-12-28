//! Pure heuristic action picker. Returns `None` when there's nothing useful to
//! do (busy timer, or genuinely idle with no eligible action) — the main loop
//! treats that as a wait.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::actions::{Action, Attr};
use crate::expedition_policy::{self, DEFAULT_WEIGHTS};
use crate::game::StateSummary;

/// Runtime caps on features that the server has already told us are "not
/// available" (even though sf-api surfaces stub state). Main loop sets these
/// based on exec_error patterns and resets at session start.
#[derive(Default, Clone, Debug)]
pub struct RuntimeCaps {
    pub blacksmith_disabled: bool,
    pub toilet_disabled: bool,
    pub fortress_disabled: bool,
    pub underworld_disabled: bool,
    pub witch_disabled: bool,
    pub pets_disabled: bool,
    // Pets whose feed the server accepted without an error but without
    // consuming a fruit (daily cap reached, level cap, …). sf-api still
    // reports them as feedable, so skip them for the rest of the session.
    pub pets_feed_skipped: HashSet<u32>,
    pub portal_disabled: bool,
    pub guild_portal_disabled: bool,
    // Equipment slots ("hat", "ring", …) we already tried to socket a gem
    // into this session. One attempt per slot, so a rejected or silently
    // ignored socketing can't repeat every cycle.
    pub gem_sockets_tried: HashSet<String>,
    // Inbox msg_ids we already tried to open this session. sf-api only
    // refreshes the read flag when the server resends the inbox list, and a
    // rejected open ("messageid not found") would otherwise repeat forever.
    pub mail_open_tried: HashSet<i32>,
    // Server rejected a guild battle sign-up this session ("cannot do this
    // right now") while sf-api still shows the battle as joinable — e.g. a
    // member who joined the guild too recently. Don't retry every cycle.
    pub guild_join_attack_disabled: bool,
    pub guild_join_defense_disabled: bool,
    // Per-chest skip flags: server rejected a claim this session (sf-api
    // thinks it's claimable but the server disagrees — e.g. "cannot do this
    // right now"). Keyed by chest position 0..=2 per track.
    pub daily_chests_skipped: [bool; 3],
    pub event_chests_skipped: [bool; 3],
    // Fortress unit names ("soldier"/"archer"/"magician") whose training the
    // server has already rejected this session — e.g. the barracks is mid-
    // upgrade. Prevents the top-up heuristic from re-firing every cycle.
    pub fortress_units_skipped: HashSet<String>,
    // Hellevator actions the server rejected (e.g. "cannot do this right
    // now", "skip type not allowed") while sf-api still reports them doable.
    // Back off until this instant instead of retrying every cycle; the
    // condition is usually transient (key cards regenerate, event phases
    // change), so this is a cooldown rather than a session-wide disable.
    pub hellevator_backoff_until: Option<Instant>,
    // Arena fight failed (opponent unreadable, response not parseable).
    // Cooldown instead of retrying every cycle.
    pub arena_backoff_until: Option<Instant>,
    // Server rejected a calendar claim this session; don't retry.
    pub calendar_disabled: bool,
    pub advent_calendar_disabled: bool,
}

/// How long to stop picking arena fights after one fails.
pub const ARENA_BACKOFF: Duration = Duration::from_secs(15 * 60);

/// How long to stop picking hellevator actions after the server rejects one.
pub const HELLEVATOR_BACKOFF: Duration = Duration::from_secs(30 * 60);

/// Minimum free backpack slots required before starting an expedition.
/// Expeditions can drop up to ~4 items (encounter targets + boss drops);
/// 3 free slots leaves comfortable headroom.
const MIN_FREE_SLOTS_FOR_EXPEDITION: usize = 3;

pub struct HeuristicPick {
    pub action: Action,
    pub reason: &'static str,
}

// Character-level gates for features. sf-api can surface stub Option values
// from resource packets before the building is truly playable; gate every
// unlockable system by the real unlock level so no action fires too early.
const UNLOCK_BLACKSMITH: u16 = 10;
const UNLOCK_TOILET: u16 = 15;
const UNLOCK_FORTRESS: u16 = 25;
const UNLOCK_UNDERWORLD: u16 = 25;
const UNLOCK_PETS: u16 = 55;
const UNLOCK_WITCH: u16 = 66;
const UNLOCK_PORTAL: u16 = 99;

pub fn pick(state: &StateSummary, caps: &RuntimeCaps) -> Option<HeuristicPick> {
    let idle = state.tavern.current_action == "idle"
        || (state.tavern.current_action == "expedition"
            && state.tavern.active_expedition.is_none());

    // Mask each unlockable Option by (character level) AND (not disabled by
    // a prior server rejection). Use these shadows in place of
    // `state.X.as_ref()` throughout the function.
    let lvl = state.character.level;
    let blacksmith_enabled = lvl >= UNLOCK_BLACKSMITH && !caps.blacksmith_disabled;
    let witch_opt = state
        .witch
        .as_ref()
        .filter(|_| lvl >= UNLOCK_WITCH && !caps.witch_disabled);
    let toilet_opt = state
        .toilet
        .as_ref()
        .filter(|_| lvl >= UNLOCK_TOILET && !caps.toilet_disabled);
    let fortress_opt = state
        .fortress
        .as_ref()
        .filter(|_| lvl >= UNLOCK_FORTRESS && !caps.fortress_disabled);
    let underworld_opt = state
        .underworld
        .as_ref()
        .filter(|_| lvl >= UNLOCK_UNDERWORLD && !caps.underworld_disabled);
    let pets_opt = state
        .pets
        .as_ref()
        .filter(|_| lvl >= UNLOCK_PETS && !caps.pets_disabled);
    let portal_opt = state
        .dungeons
        .portal
        .as_ref()
        .filter(|_| lvl >= UNLOCK_PORTAL && !caps.portal_disabled);

    // 0. Equip clear upgrade — do this first so the stat boost applies to
    //    the very next fight. (Equipping is a swap, so it doesn't free a
    //    backpack slot — see sell/dismantle below for that.)
    if let Some(upgrade) = state
        .backpack
        .iter()
        .filter(|b| b.main_stat_delta_vs_equipped.unwrap_or(0) > 0)
        .max_by_key(|b| b.main_stat_delta_vs_equipped.unwrap_or(0))
    {
        return Some(HeuristicPick {
            action: Action::EquipItem { backpack_slot: upgrade.slot },
            reason: "heuristic: clear main-stat upgrade in backpack",
        });
    }

    // 0b. Blacksmith: upgrade cheapest affordable equipped item (prefers epics).
    //     Gated on Blacksmith unlock level + runtime cap.
    if blacksmith_enabled {
        if let Some(u) = state
            .upgradable_equipped
            .iter()
            .filter(|u| u.affordable && u.upgrade_count < 15)
            .min_by_key(|u| (u.metal_cost + u.arcane_cost * 10, !u.is_epic as u8))
        {
            return Some(HeuristicPick {
                action: Action::BlacksmithUpgradeEquipped { slot: u.slot.into() },
                reason: "heuristic: blacksmith upgrade affordable on equipped item",
            });
        }
    }

    // 1. Drink main-attr or Con potion if a slot is free.
    if state.character.active_potion_slot_free {
        let main = state.character.main_attribute;
        let active_kinds: Vec<&str> = state
            .character
            .active_potions
            .iter()
            .map(|p| p.kind)
            .collect();
        let size_rank = |s: &str| match s {
            "large" => 3,
            "medium" => 2,
            "small" => 1,
            _ => 0,
        };
        if let Some(b) = state
            .backpack
            .iter()
            .filter(|b| {
                b.potion
                    .as_ref()
                    .map(|p| {
                        (p.kind == main || p.kind == "constitution")
                            && !active_kinds.contains(&p.kind)
                    })
                    .unwrap_or(false)
            })
            .max_by_key(|b| size_rank(b.potion.as_ref().map(|p| p.size).unwrap_or("")))
        {
            return Some(HeuristicPick {
                action: Action::DrinkPotion { backpack_slot: b.slot },
                reason: "heuristic: drink main-attr or constitution potion while slot is free",
            });
        }
    }

    // 1a. Witch: drop a junk item matching required_slot (progresses enchant unlock).
    if let Some(w) = witch_opt {
        if let Some(required_slot) = w.required_slot {
            if !w.cauldron_bubbling {
                if let Some(b) = state.backpack.iter().find(|b| {
                    b.is_junk && b.target_equipment_slot == Some(required_slot)
                }) {
                    return Some(HeuristicPick {
                        action: Action::WitchDropItem { backpack_slot: b.slot },
                        reason: "heuristic: drop junk into witch cauldron (matches required slot)",
                    });
                }
            }
        }
    }

    // 1a. Gems: put the best useful loose gem into an empty socket on an
    //     equipped item. Only empty sockets — replacing destroys the old gem.
    //     Gems that don't help this class stay in the backpack.
    if let Some(eq) = state
        .equipment
        .iter()
        .find(|e| e.has_empty_gem_socket && !caps.gem_sockets_tried.contains(e.slot))
    {
        let main_attr = state.character.main_attribute;
        let score = |kind: &str, value: u32| -> u32 {
            let weight = match kind {
                "legendary" => 4,
                "all" => 3,
                "constitution" => 2,
                k if k == main_attr => 2,
                _ => 0,
            };
            value.saturating_mul(weight)
        };
        if let Some((b, _)) = state
            .backpack
            .iter()
            .filter_map(|b| b.gem.as_ref().map(|g| (b, score(g.kind, g.value))))
            .filter(|(_, s)| *s > 0)
            .max_by_key(|(_, s)| *s)
        {
            return Some(HeuristicPick {
                action: Action::SocketGem {
                    backpack_slot: b.slot,
                    equipment_slot: eq.slot.to_string(),
                },
                reason: "heuristic: socket useful gem into empty socket on equipped item",
            });
        }
    }

    // 1b. Toilet: flush when ready, feed junk when hungry.
    if let Some(t) = toilet_opt {
        if t.ready_to_flush {
            return Some(HeuristicPick {
                action: Action::ToiletFlush,
                reason: "heuristic: toilet mana full — flush for aura",
            });
        }
        // Feed a junk item (slow lane; dismantle/sell preferred first).
        if state.blacksmith.as_ref().map(|b| b.dismantle_left == 0).unwrap_or(true) {
            if let Some(b) = state.backpack.iter().find(|b| b.is_junk) {
                return Some(HeuristicPick {
                    action: Action::ToiletDropItem { backpack_slot: b.slot },
                    reason: "heuristic: feed junk to toilet (dismantle exhausted / blacksmith missing)",
                });
            }
        }
    }

    // 2. Dismantle junk at the blacksmith (preferred over selling when truly
    //    available). sf-api creates a Blacksmith object from the resources
    //    packet even before the building is unlocked, so Option alone is NOT a
    //    reliable gate. Require character level >= 10 (official unlock) AND
    //    dismantle_left > 0 AND some sign of blacksmith activity (metal or
    //    arcane > 0, or dismantle count > 0 — i.e. the server has told us
    //    something non-default about the building).
    if let Some(junk) = state
        .backpack
        .iter()
        .filter(|b| b.is_junk)
        .max_by_key(|b| b.sell_price_silver)
    {
        let blacksmith_usable = blacksmith_enabled
            && state
                .blacksmith
                .as_ref()
                .map(|b| b.dismantle_left > 0 && (b.metal > 0 || b.arcane > 0 || b.dismantle_left >= 2))
                .unwrap_or(false);
        if blacksmith_usable {
            return Some(HeuristicPick {
                action: Action::DismantleItem { backpack_slot: junk.slot },
                reason: "heuristic: dismantle junk at blacksmith (metal/arcane > silver)",
            });
        }
        return Some(HeuristicPick {
            action: Action::SellItem { backpack_slot: junk.slot },
            reason: "heuristic: sell junk item",
        });
    }

    // 3. Buy main attribute if affordable.
    let main = state.character.main_attribute;
    let (main_stat, main_attr_variant) = match main {
        "strength" => (&state.character.attributes.strength, Attr::Strength),
        "dexterity" => (&state.character.attributes.dexterity, Attr::Dexterity),
        "intelligence" => (&state.character.attributes.intelligence, Attr::Intelligence),
        _ => (&state.character.attributes.dexterity, Attr::Dexterity),
    };
    if state.character.silver >= main_stat.next_point_cost_silver.saturating_mul(2)
        && main_stat.next_point_cost_silver > 0
    {
        return Some(HeuristicPick {
            action: Action::BuyAttribute {
                attribute: main_attr_variant,
                points: 1,
            },
            reason: "heuristic: silver >= 2× main-attr next-point cost — buy 1 point",
        });
    }

    let con_stat = &state.character.attributes.constitution;
    if state.character.silver >= con_stat.next_point_cost_silver.saturating_mul(2)
        && con_stat.next_point_cost_silver > 0
    {
        return Some(HeuristicPick {
            action: Action::BuyAttribute {
                attribute: Attr::Constitution,
                points: 1,
            },
            reason: "heuristic: silver >= 2× constitution next-point cost — buy 1 point",
        });
    }

    // 3b2. Guild free daily actions. All silver-free, mushroom-safe:
    //      - Join scheduled defense/attack while sign-up window is open.
    //      - Portal fight once per day.
    //      - Hydra while remaining fights > 0 and off cooldown.
    if let Some(g) = state.guild.as_ref() {
        if g.defending_sec_until.map(|s| s > 0).unwrap_or(false) && !g.joined_defense
            && !caps.guild_join_defense_disabled
        {
            return Some(HeuristicPick {
                action: Action::GuildJoinDefense,
                reason: "heuristic: guild defense scheduled — sign up before it starts",
            });
        }
        if g.attacking_sec_until.map(|s| s > 0).unwrap_or(false) && !g.joined_attack
            && !caps.guild_join_attack_disabled
        {
            return Some(HeuristicPick {
                action: Action::GuildJoinAttack,
                reason: "heuristic: guild attack scheduled — sign up before it starts",
            });
        }
        if !g.portal_fought_today
            && g.portal_life_percentage > 0
            && !caps.guild_portal_disabled
        {
            return Some(HeuristicPick {
                action: Action::GuildPortalFight,
                reason: "heuristic: guild portal daily fight available",
            });
        }
        if g.hydra_remaining > 0
            && g.hydra_next_battle_sec_remaining.unwrap_or(0) <= 0
            && g.hydra_current_life > 0
        {
            return Some(HeuristicPick {
                action: Action::GuildHydraFight,
                reason: "heuristic: guild hydra fight available (remaining > 0, off cooldown)",
            });
        }
    }

    // 3b3. Daily login calendar + advent calendar (free, once a day).
    if state.tasks.calendar_claimable && !caps.calendar_disabled {
        return Some(HeuristicPick {
            action: Action::CollectCalendar,
            reason: "heuristic: daily login calendar reward available",
        });
    }
    if state.tasks.advent_calendar_claimable && !caps.advent_calendar_disabled {
        return Some(HeuristicPick {
            action: Action::CollectAdventCalendar,
            reason: "heuristic: advent calendar door available",
        });
    }

    // 3c. Claim task chests (free rewards: silver, mushrooms via chest, items).
    // Skip chests the server has already rejected this session — sf-api can
    // report them as claimable while the server returns "cannot do this
    // right now", which otherwise causes an infinite retry loop.
    for &pos in &state.tasks.daily_claimable_chests {
        if caps.daily_chests_skipped.get(pos as usize).copied().unwrap_or(false) {
            continue;
        }
        return Some(HeuristicPick {
            action: Action::ClaimTaskChest {
                track: "daily".into(),
                pos,
            },
            reason: "heuristic: unclaimed daily chest reward",
        });
    }
    for &pos in &state.tasks.event_claimable_chests {
        if caps.event_chests_skipped.get(pos as usize).copied().unwrap_or(false) {
            continue;
        }
        return Some(HeuristicPick {
            action: Action::ClaimTaskChest {
                track: "event".into(),
                pos,
            },
            reason: "heuristic: unclaimed event chest reward",
        });
    }

    // 3d. Claim pending mail attachments before they expire.
    if let Some(&msg_id) = state.mail.claimables_pending.first() {
        return Some(HeuristicPick {
            action: Action::ClaimPendingMail { msg_id },
            reason: "heuristic: pending mail attachment to claim",
        });
    }

    // 3e. Open unread mail (first unread; delete-all later as housekeeping).
    //     The server addresses messages by their msg_id, not inbox position.
    if let Some(&msg_id) = state
        .mail
        .unread_ids
        .iter()
        .find(|id| !caps.mail_open_tried.contains(*id))
    {
        return Some(HeuristicPick {
            action: Action::OpenMail { msg_id },
            reason: "heuristic: open unread mail",
        });
    }

    // 3e2. Guild skill upgrades (treasure / instructor). Silver-only on the
    //      member side; the mushroom cost comes from the guild pool, not our
    //      personal pile. Require 3× headroom so we don't starve attribute
    //      buys or quests. Pet skill is intentionally skipped: it tends to
    //      cost more pool mushrooms and burns a shared resource.
    if let Some(g) = state.guild.as_ref() {
        // Treasure first — gold-boost compounds daily.
        if g.own_treasure < 200
            && g.treasure_cost_silver > 0
            && state.character.silver >= g.treasure_cost_silver.saturating_mul(3)
        {
            return Some(HeuristicPick {
                action: Action::GuildUpgradeSkill {
                    skill: "treasure".into(),
                },
                reason: "heuristic: guild treasure upgrade affordable with 3× silver buffer",
            });
        }
        // Then instructor — XP from quests.
        if g.own_instructor < 200
            && g.instructor_cost_silver > 0
            && state.character.silver >= g.instructor_cost_silver.saturating_mul(3)
        {
            return Some(HeuristicPick {
                action: Action::GuildUpgradeSkill {
                    skill: "instructor".into(),
                },
                reason: "heuristic: guild instructor upgrade affordable with 3× silver buffer",
            });
        }
    }

    // 3f. Shop upgrade: buy clear upgrade with silver, enough headroom.
    if state.character.backpack_free_slots > 0 {
        if let Some((shop_name, pos)) = state
            .shops
            .iter()
            .flat_map(|s| s.items.iter().map(move |it| (s.shop, it)))
            .filter(|(_, it)| {
                it.can_equip
                    && it.main_stat_delta_vs_equipped.unwrap_or(0) > 0
                    && (it.price_silver as u64) * 4 <= state.character.silver
            })
            .max_by_key(|(_, it)| it.main_stat_delta_vs_equipped.unwrap_or(0))
            .map(|(s, it)| (s, it.pos))
        {
            return Some(HeuristicPick {
                action: Action::BuyShopItem {
                    shop: shop_name.into(),
                    pos,
                },
                reason: "heuristic: shop item is a main-stat upgrade and <= silver/4",
            });
        }
    }

    // 4. Fortress: collect from the production building (woodcutter / quarry
    // / academy) when its own buffer is ≥60% full. This is what stalls
    // workers when it hits 100% — not the warehouse. For wood/stone, also
    // require warehouse headroom (current < limit), since collect fails if
    // the warehouse is already capped. XP has no warehouse in sf-api
    // (experience_current / experience_limit are never populated — stay 0)
    // so the headroom check doesn't apply.
    if let Some(f) = fortress_opt {
        for (name, pending, prod_lim, warehouse_full) in [
            ("wood", f.wood_pending, f.wood_production_limit, f.wood_current >= f.wood_limit),
            ("stone", f.stone_pending, f.stone_production_limit, f.stone_current >= f.stone_limit),
            ("experience", f.experience_pending, f.experience_production_limit, false),
        ] {
            if prod_lim > 0 && pending * 10 >= prod_lim * 6 && !warehouse_full {
                return Some(HeuristicPick {
                    action: Action::FortressGatherResource {
                        resource: name.into(),
                    },
                    reason: "heuristic: fortress producer buffer ≥ 60% full — gather",
                });
            }
        }
    }

    // 5. Fortress: upgrade cheapest buildable if no upgrade in progress.
    if let Some(f) = fortress_opt {
        if f.upgrade_in_progress.is_none() {
            if let Some(b) = f
                .buildings
                .iter()
                .filter(|b| b.buildable_now)
                .min_by_key(|b| b.wood_cost + b.stone_cost)
            {
                return Some(HeuristicPick {
                    action: Action::FortressUpgradeBuilding {
                        building: b.name.into(),
                    },
                    reason: "heuristic: fortress idle — upgrade cheapest buildable",
                });
            }
        }
    }

    // 5a. Fortress: train missing units when the training building exists,
    //     slot is free, and we can afford at least a small batch.
    if let Some(f) = fortress_opt {
        for u in f.units.iter() {
            if !u.has_training_building {
                continue;
            }
            if caps.fortress_units_skipped.contains(u.name) {
                continue;
            }
            if u.training_finishes_in_sec.map(|s| s > 0).unwrap_or(false) {
                continue;
            }
            // Respect the server's unit cap (`count + in_training <= limit`).
            // Limit is 0 when the training building hasn't been raised far
            // enough yet to host this unit; skip in that case.
            if u.limit == 0 || u.count.saturating_add(u.in_training) >= u.limit {
                continue;
            }
            // Target a modest standing army, clamped to the current cap, and
            // retrain in batches of 5.
            let target = match u.name {
                "soldier" => 25u16,
                _ => 10u16,
            }
            .min(u.limit);
            if u.count >= target {
                continue;
            }
            let headroom = u.limit.saturating_sub(u.count).saturating_sub(u.in_training);
            let wanted = (target - u.count).min(headroom).min(5) as u64;
            if wanted == 0 {
                continue;
            }
            let wood_need = u.training_cost_wood.saturating_mul(wanted);
            let stone_need = u.training_cost_stone.saturating_mul(wanted);
            let silver_need = u.training_cost_silver.saturating_mul(wanted);
            if f.wood_current < wood_need
                || f.stone_current < stone_need
                || state.character.silver < silver_need
            {
                continue;
            }
            return Some(HeuristicPick {
                action: Action::FortressTrainUnit {
                    unit: u.name.into(),
                    count: wanted as u32,
                },
                reason: "heuristic: top up fortress unit roster",
            });
        }
    }

    // 5b. Fortress: attack when we have a target and are strong enough.
    if let Some(f) = fortress_opt {
        if f.attack_target_present
            && f.attack_target_soldier_advice.is_some()
            && !matches!(
                (
                    f.units.iter().find(|u| u.name == "soldier").map(|u| u.count),
                    f.attack_target_soldier_advice,
                ),
                (Some(count), Some(advice)) if (count as u16) < advice.saturating_add(2)
            )
        {
            let archers_ok = f
                .units
                .iter()
                .find(|u| u.name == "archer")
                .map(|u| u.count > 0)
                .unwrap_or(false);
            let magicians_ok = f
                .units
                .iter()
                .find(|u| u.name == "magician")
                .map(|u| u.count > 0)
                .unwrap_or(false);
            if archers_ok && magicians_ok {
                return Some(HeuristicPick {
                    action: Action::FortressAttack,
                    reason: "heuristic: fortress target winnable (soldiers ≥ advice+2 + support)",
                });
            }
        }
    }

    // 5b2. Underworld: gather any resource near its cap.
    if let Some(uw) = underworld_opt {
        for r in uw.resources.iter() {
            if r.limit > 0 && r.current * 10 >= r.limit * 9 {
                return Some(HeuristicPick {
                    action: Action::UnderworldGatherResource {
                        resource: r.name.into(),
                    },
                    reason: "heuristic: underworld resource ≥ 90% full — gather",
                });
            }
        }
    }

    // 5b3. Underworld: upgrade cheapest buildable when idle.
    if let Some(uw) = underworld_opt {
        if uw.upgrade_in_progress.is_none() {
            if let Some(b) = uw
                .buildings
                .iter()
                .filter(|b| b.buildable_now)
                .min_by_key(|b| b.upgrade_cost_silver + b.upgrade_cost_souls * 10)
            {
                return Some(HeuristicPick {
                    action: Action::UnderworldUpgradeBuilding {
                        building: b.name.into(),
                    },
                    reason: "heuristic: underworld idle — upgrade cheapest buildable",
                });
            }
        }
    }

    // 5c. Fortress: reroll a too-strong target when the reroll is free.
    if let Some(f) = fortress_opt {
        if f.attack_target_present && f.attack_reroll_free {
            if let (Some(advice), Some(count)) = (
                f.attack_target_soldier_advice,
                f.units.iter().find(|u| u.name == "soldier").map(|u| u.count),
            ) {
                if (count as u16) < advice.saturating_add(2) {
                    return Some(HeuristicPick {
                        action: Action::FortressRerollEnemy,
                        reason: "heuristic: current fortress target too strong, free reroll",
                    });
                }
            }
        }
    }

    // 5d. Pets: feed any hungry pet of a habitat with fruit in the wallet.
    if let Some(pets) = pets_opt {
        for h in pets.habitats.iter() {
            if h.fruits_wallet == 0 {
                continue;
            }
            if let Some(&pet_id) = h
                .hungry_pet_ids
                .iter()
                .find(|id| !caps.pets_feed_skipped.contains(id))
            {
                return Some(HeuristicPick {
                    action: Action::FeedPet {
                        pet_id,
                        habitat: h.name.into(),
                    },
                    reason: "heuristic: feed hungry pet (fruit wallet > 0, below max level)",
                });
            }
        }
    }

    // 5e. Pets: habitat PvE on free timer, pick a habitat we can still progress.
    if let Some(pets) = pets_opt {
        if pets.next_free_exploration_sec_remaining.unwrap_or(0) <= 0 {
            if let Some(h) = pets
                .habitats
                .iter()
                .find(|h| !h.is_finished && h.strongest_pet_id.is_some())
            {
                return Some(HeuristicPick {
                    action: Action::FightPetHabitat {
                        habitat: h.name.into(),
                    },
                    reason: "heuristic: pet habitat exploration free + has pet to send",
                });
            }
        }
    }

    // 5f. Pets: daily PvP if we have a clear advantage (my-habitat total level
    //     > opponent's level_total × 1.2).
    if let Some(pets) = pets_opt {
        if let Some(o) = pets.opponent.as_ref() {
            if o.next_free_battle_sec_remaining.unwrap_or(0) <= 0 {
                if let Some(habitat) = o.habitat {
                    if let Some(h) = pets.habitats.iter().find(|h| h.name == habitat) {
                        if !h.battled_opponent_today {
                            let my_strength =
                                (h.strongest_pet_level as u32) * 20u32; // rough proxy
                            if my_strength > (o.level_total as f32 * 1.2) as u32 {
                                return Some(HeuristicPick {
                                    action: Action::FightPetOpponent {
                                        habitat: habitat.into(),
                                    },
                                    reason: "heuristic: pet PvP opponent set, clear advantage",
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // 6. Dungeons: free fight on a winnable target (regular dungeons).
    if state.dungeons.off_cooldown && state.dungeons.best_winnable_name.is_some() {
        return Some(HeuristicPick {
            action: Action::FightDungeon,
            reason: "heuristic: free dungeon fight on winnable target",
        });
    }

    // 6a. Tower (separate command, shares the dungeon cooldown).
    if state.dungeons.off_cooldown {
        if let Some(t) = state.dungeons.tower.as_ref() {
            if t.winnable {
                return Some(HeuristicPick {
                    action: Action::FightTower,
                    reason: "heuristic: tower floor winnable + dungeon cooldown free",
                });
            }
        }
    }

    // 6a2. Hellevator event handling (gated on status()). Skipped while a
    //      server-rejection backoff is active.
    let hellevator_backed_off = caps
        .hellevator_backoff_until
        .map(|t| Instant::now() < t)
        .unwrap_or(false);
    let hellevator_status = if hellevator_backed_off {
        "backoff"
    } else {
        state.hellevator.status
    };
    match hellevator_status {
        "reward_claimable" => {
            return Some(HeuristicPick {
                action: Action::HellevatorClaimFinal,
                reason: "heuristic: hellevator event ended — claim final reward",
            });
        }
        "not_entered" => {
            return Some(HeuristicPick {
                action: Action::HellevatorEnter,
                reason: "heuristic: hellevator event live — enter",
            });
        }
        "active" => {
            if state.hellevator.daily_claimable {
                return Some(HeuristicPick {
                    action: Action::HellevatorClaimDaily,
                    reason: "heuristic: hellevator daily reward claimable",
                });
            }
            if state.hellevator.daily_yesterday_claimable {
                return Some(HeuristicPick {
                    action: Action::HellevatorClaimDailyYesterday,
                    reason: "heuristic: hellevator yesterday reward claimable",
                });
            }
            if state.hellevator.key_cards > 0 {
                return Some(HeuristicPick {
                    action: Action::HellevatorFight,
                    reason: "heuristic: hellevator key card available — fight",
                });
            }
        }
        _ => {}
    }

    // 6b. Personal demon portal (daily, unlocks at char lvl 99).
    if let Some(p) = portal_opt {
        if p.can_fight && p.enemy_hp_percentage > 0 {
            return Some(HeuristicPick {
                action: Action::FightPortal,
                reason: "heuristic: daily portal fight available",
            });
        }
    }

    // 7. Tavern thirst — spend it before arena. Expeditions/quests consume
    //    thirst_for_adventure, which is capped (overflow is lost). Arena is a
    //    daily fight pool that doesn't compete with thirst, so let it wait.
    if idle {
        // Start expedition — pre-flight: require >=3 free backpack slots so
        // the ~4 items an expedition can drop don't overflow. Rule 2
        // (sell/dismantle junk) will fire first if we're low on slots.
        // The pick is routed through expedition_policy — DailyTask > Egg >
        // shorter-duration tiebreak. All deterministic, no Claude call.
        if state.tavern.mode == "expeditions" && state.tavern.active_expedition.is_none() {
            if state.character.backpack_free_slots < MIN_FREE_SLOTS_FOR_EXPEDITION {
                tracing::debug!(
                    free = state.character.backpack_free_slots,
                    need = MIN_FREE_SLOTS_FOR_EXPEDITION,
                    "backpack too full for expedition — waiting for a clear cycle"
                );
            } else if let Some(idx) =
                expedition_policy::should_start_expedition(state, &DEFAULT_WEIGHTS)
            {
                return Some(HeuristicPick {
                    action: Action::StartExpedition { expedition_index: idx },
                    reason: "heuristic: idle, expeditions mode, backpack has headroom (policy pick)",
                });
            }
        }

        // Start quest — best XP/min, with a short-quest tiebreak: among quests
        // whose XP/min is within 10% of the top, pick the shortest. Keeps the
        // bot nimble when two quests are effectively equivalent.
        if state.tavern.mode == "quests" && !state.tavern.quests.is_empty() {
            let xp_per_min = |exp: u32, dur: u32| (exp as u64 * 60_000) / (dur.max(1) as u64);
            if let Some(best_rate) = state
                .tavern
                .quests
                .iter()
                .filter(|q| state.tavern.thirst_for_adventure_sec >= q.duration_sec)
                .map(|q| xp_per_min(q.experience, q.duration_sec))
                .max()
            {
                let cutoff = best_rate * 9 / 10;
                if let Some(q) = state
                    .tavern
                    .quests
                    .iter()
                    .filter(|q| state.tavern.thirst_for_adventure_sec >= q.duration_sec)
                    .filter(|q| xp_per_min(q.experience, q.duration_sec) >= cutoff)
                    .min_by_key(|q| q.duration_sec)
                {
                    return Some(HeuristicPick {
                        action: Action::StartQuest { quest_index: q.index },
                        reason: "heuristic: best XP/min quest (short-quest tiebreak within 10%)",
                    });
                }
            }
        }

        // Guard work if thirst drained — passive silver until thirst refills.
        if state.tavern.thirst_for_adventure_sec == 0 {
            return Some(HeuristicPick {
                action: Action::StartGuardWork { hours: 10 },
                reason: "heuristic: thirst drained — long guard shift for passive silver",
            });
        }
    }

    // 8. Arena fight.
    let arena_backed_off = caps
        .arena_backoff_until
        .is_some_and(|until| Instant::now() < until);
    if state.arena.off_cooldown && !state.arena.enemy_ids.is_empty() && !arena_backed_off {
        return Some(HeuristicPick {
            action: Action::FightArena,
            reason: "heuristic: arena off cooldown + opponents visible",
        });
    }

    // 9. Housekeeping: trim inbox once it crosses 80% of capacity.
    if state.mail.inbox_capacity > 0
        && state.mail.inbox_total * 10 >= state.mail.inbox_capacity as usize * 8
    {
        return Some(HeuristicPick {
            action: Action::DeleteAllMail,
            reason: "heuristic: inbox ≥ 80% full — delete all",
        });
    }

    // Nothing matched — log the knobs that most often explain it so the next
    // "wait" cycle in the log is self-diagnosing.
    tracing::warn!(
        idle,
        tavern_action = state.tavern.current_action,
        tavern_mode = state.tavern.mode,
        thirst_sec = state.tavern.thirst_for_adventure_sec,
        backpack_free = state.character.backpack_free_slots,
        arena_cd = state.arena.off_cooldown,
        fortress_present = state.fortress.is_some(),
        underworld_present = state.underworld.is_some(),
        "no heuristic matched — wait"
    );
    None
}
