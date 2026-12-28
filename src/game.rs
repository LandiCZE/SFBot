use chrono::Local;
use serde::Serialize;
use sf_api::command::{AttributeType, ExpeditionSetting, ShopType};
use sf_api::gamestate::GameState;
use sf_api::gamestate::character::Character;
use sf_api::gamestate::dungeons::{Dungeon, DungeonProgress, LightDungeon, ShadowDungeon};
use sf_api::gamestate::fortress::{FortressBuildingType, FortressResourceType, FortressUnitType};
use sf_api::gamestate::guild::{BattlesJoined, Guild, GuildRank, GuildSkill};
use sf_api::gamestate::items::{EquipmentSlot, GemSlot, GemType, Item, ItemType, PotionSize, PotionType};
use sf_api::gamestate::rewards::Reward;
use sf_api::gamestate::social::ClaimableStatus;
use sf_api::gamestate::tavern::{AvailableTasks, CurrentAction, ExpeditionStage};
use sf_api::gamestate::underworld::{UnderworldBuildingType, UnderworldResourceType, UnderworldUnitType};
use sf_api::gamestate::unlockables::{HabitatExploration, HabitatType, HellevatorStatus};
use sf_api::gamestate::legendary_dungeon::LegendaryDungeonStatus;
use sf_api::misc::EnumMapGet;

/// Daily per-pet fruit-feed cap. The server allows 3 fruits per pet per day
/// and silently ignores further `PlayerPetFeed` commands (no error), so a
/// higher value here makes the bot re-feed the same pet forever.
pub const PET_DAILY_FEED_CAP: u16 = 3;

#[derive(Serialize)]
pub struct StateSummary {
    pub character: CharacterSummary,
    pub tavern: TavernSummary,
    pub arena: ArenaSummary,
    pub dungeons: DungeonsSummary,
    pub blacksmith: Option<BlacksmithSummary>,
    pub fortress: Option<FortressSummary>,
    pub shops: Vec<ShopSummary>,
    pub tasks: TasksSummary,
    pub mail: MailSummary,
    pub pets: Option<PetsSummary>,
    pub underworld: Option<UnderworldSummary>,
    pub hellevator: HellevatorSummary,
    pub legendary_dungeon: LegendaryDungeonSummary,
    pub witch: Option<WitchSummary>,
    pub toilet: Option<ToiletSummary>,
    pub upgradable_equipped: Vec<UpgradableItemBrief>,
    pub equipment: Vec<EquippedSummary>,
    pub backpack: Vec<BackpackItemSummary>,
    pub guild: Option<GuildSummary>,
}

#[derive(Serialize)]
pub struct GuildSummary {
    pub name: String,
    pub my_rank: &'static str,
    pub own_treasure: u16,
    pub own_instructor: u16,
    pub own_pet: u16,
    pub guild_pet_max_lvl: u16,
    pub treasure_cost_silver: u64,
    pub treasure_cost_pool_mushrooms: u16,
    pub instructor_cost_silver: u64,
    pub instructor_cost_pool_mushrooms: u16,
    pub pet_cost_silver: u64,
    pub pet_cost_pool_mushrooms: u16,
    pub hydra_remaining: u16,
    pub hydra_next_battle_sec_remaining: Option<i64>,
    pub hydra_current_life: u64,
    pub hydra_max_life: u64,
    pub portal_life_percentage: u8,
    pub portal_fought_today: bool,
    pub defending_sec_until: Option<i64>,
    pub attacking_sec_until: Option<i64>,
    pub joined_attack: bool,
    pub joined_defense: bool,
}

#[derive(Serialize)]
pub struct WitchSummary {
    pub required_slot: Option<&'static str>,
    pub cauldron_bubbling: bool,
    pub progress: u32,
    pub enchantment_price_silver: u64,
}

#[derive(Serialize)]
pub struct ToiletSummary {
    pub aura: u32,
    pub mana_currently: u32,
    pub mana_total: u32,
    pub ready_to_flush: bool,
}

#[derive(Serialize)]
pub struct UpgradableItemBrief {
    pub slot: &'static str,
    pub upgrade_count: u8,
    pub metal_cost: u64,
    pub arcane_cost: u64,
    pub is_epic: bool,
    pub affordable: bool,
}

#[derive(Serialize)]
pub struct HellevatorSummary {
    pub status: &'static str, // "not_available" | "not_entered" | "active" | "reward_claimable"
    pub key_cards: u32,
    pub current_floor: u32,
    pub points: u32,
    pub daily_claimable: bool,
    pub daily_yesterday_claimable: bool,
}

#[derive(Serialize)]
pub struct LegendaryDungeonSummary {
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct UnderworldSummary {
    pub souls_current: u64,
    pub souls_limit: u64,
    pub resources: Vec<UnderworldResourceBrief>,
    pub buildings: Vec<UnderworldBuildingBrief>,
    pub units: Vec<UnderworldUnitBrief>,
    pub upgrade_in_progress: Option<UnderworldUpgradeInfo>,
    pub lure_level: u16,
    pub lured_today: u16,
}

#[derive(Serialize)]
pub struct UnderworldResourceBrief {
    pub name: &'static str,
    pub current: u64,
    pub limit: u64,
    pub per_hour: u64,
}

#[derive(Serialize)]
pub struct UnderworldBuildingBrief {
    pub name: &'static str,
    pub level: u8,
    pub upgrade_cost_silver: u64,
    pub upgrade_cost_souls: u64,
    pub upgrade_time_sec: u64,
    pub buildable_now: bool,
}

#[derive(Serialize)]
pub struct UnderworldUnitBrief {
    pub name: &'static str,
    pub level: u16,
    pub count: u16,
    pub upgrade_cost_silver: u64,
    pub upgrade_cost_souls: u64,
    pub upgrade_next_level: u16,
}

#[derive(Serialize)]
pub struct UnderworldUpgradeInfo {
    pub target: String,
    pub finishes_in_sec: i64,
}

#[derive(Serialize)]
pub struct PetsSummary {
    pub rank: u32,
    pub honor: u32,
    pub total_collected: u16,
    pub max_pet_level: u16,
    pub next_free_exploration_sec_remaining: Option<i64>,
    pub habitats: Vec<PetHabitatSummary>,
    pub opponent: Option<PetOpponentSummary>,
}

#[derive(Serialize)]
pub struct PetHabitatSummary {
    pub name: &'static str,
    pub fruits_wallet: u16,
    pub fights_won: u32,
    pub is_finished: bool,
    pub next_fight_lvl: Option<u16>,
    pub battled_opponent_today: bool,
    pub hungry_pet_ids: Vec<u32>,
    pub strongest_pet_id: Option<u32>,
    pub strongest_pet_level: u16,
}

#[derive(Serialize)]
pub struct PetOpponentSummary {
    pub pid: u32,
    pub habitat: Option<&'static str>,
    pub next_free_battle_sec_remaining: Option<i64>,
    pub pet_count: u32,
    pub level_total: u32,
}

#[derive(Serialize)]
pub struct CharacterSummary {
    pub name: String,
    pub level: u16,
    pub class: String,
    pub main_attribute: &'static str,
    pub experience: u64,
    pub next_level_xp: u64,
    pub gold: f64,
    pub silver: u64,
    pub mushrooms: u32,
    pub attributes: AttributesSummary,
    pub active_potions: Vec<ActivePotionSummary>,
    pub active_potion_slot_free: bool,
    pub backpack_free_slots: usize,
    pub backpack_total_slots: usize,
}

#[derive(Serialize)]
pub struct AttributesSummary {
    pub strength: AttributeStat,
    pub dexterity: AttributeStat,
    pub intelligence: AttributeStat,
    pub constitution: AttributeStat,
    pub luck: AttributeStat,
}

#[derive(Serialize)]
pub struct AttributeStat {
    pub base: u32,
    pub additions: u32,
    pub times_bought: u32,
    pub next_point_cost_silver: u64,
}

#[derive(Serialize)]
pub struct ActivePotionSummary {
    pub kind: &'static str,
    pub size: &'static str,
    pub expires_in_sec: Option<i64>,
}

#[derive(Serialize)]
pub struct TavernSummary {
    pub thirst_for_adventure_sec: u32,
    pub beer_available: u8,
    pub beer_drunk: u8,
    pub beer_max: u8,
    pub quicksand_glasses: u32,
    pub current_action: String,
    pub busy_until_sec_remaining: Option<i64>,
    pub mode: &'static str,
    pub questing_preference: &'static str,
    pub can_change_questing_preference: bool,
    pub quests: Vec<QuestSummary>,
    pub expeditions: Vec<ExpeditionSummary>,
    pub active_expedition: Option<ActiveExpeditionSummary>,
}

#[derive(Serialize)]
pub struct QuestSummary {
    pub index: u8,
    pub duration_sec: u32,
    pub silver: u32,
    pub experience: u32,
    pub item_reward: Option<ItemBrief>,
}

#[derive(Serialize)]
pub struct ExpeditionSummary {
    pub index: u8,
    pub target: String,
    pub thirst_for_adventure_sec: u32,
    pub special: Option<String>,
}

#[derive(Serialize)]
pub struct ActiveExpeditionSummary {
    pub target: String,
    pub target_current: u8,
    pub target_amount: u8,
    pub current_floor: u8,
    pub heroism: i32,
    pub stage: &'static str,
    pub stage_remaining_sec: Option<i64>,
    pub encounters: Vec<ExpeditionEncounterBrief>,
    pub rewards: Vec<ExpeditionRewardBrief>,
}

#[derive(Serialize)]
pub struct ExpeditionEncounterBrief {
    pub pos: u8,
    pub typ: String,
    pub heroism: i32,
    /// True if `typ` matches the expedition's `target_thing` and we still
    /// need more (target_current < target_amount).
    pub closes_target: bool,
    /// True if `typ` is itself a bounty token (DummyBounty, DragonBounty, …);
    /// picking the bounty item is what unlocks the +10 for the matching
    /// collectibles later in the run.
    pub is_bounty: bool,
}

#[derive(Serialize)]
pub struct ExpeditionRewardBrief {
    pub pos: u8,
    pub kind: &'static str, // "silver" | "experience" | "mushroom" | "resource" | "item" | "other"
    pub silver: u64,
    pub experience: u64,
    pub mushrooms: u32,
    pub item_name: Option<String>,
}

#[derive(Serialize)]
pub struct ArenaSummary {
    pub off_cooldown: bool,
    pub next_free_fight_sec_remaining: Option<i64>,
    pub fights_for_xp_today: u8,
    pub enemy_ids: Vec<u32>,
}

#[derive(Serialize)]
pub struct DungeonsSummary {
    pub off_cooldown: bool,
    pub next_free_fight_sec_remaining: Option<i64>,
    pub available: Vec<DungeonBrief>,
    /// Best winnable target with (enemy_level + SAFE_MARGIN) <= my_level.
    pub best_winnable_name: Option<String>,
    /// Tower is tracked separately — uses Command::FightTower, not FightDungeon.
    pub tower: Option<TowerBrief>,
    /// Personal demon portal (unlocks at char level 99).
    pub portal: Option<PortalBrief>,
}

#[derive(Serialize)]
pub struct TowerBrief {
    pub current_floor: u16,
    pub enemy_level: Option<u16>,
    pub enemy_class: Option<String>,
    pub winnable: bool,
}

#[derive(Serialize)]
pub struct PortalBrief {
    pub can_fight: bool,
    pub finished: u16,
    pub enemy_hp_percentage: u8,
}

#[derive(Serialize)]
pub struct DungeonBrief {
    pub name: String,
    pub kind: &'static str, // "light" or "shadow"
    pub current_floor: u16,
    pub enemy_level: Option<u16>,
    pub enemy_class: Option<String>,
}

#[derive(Serialize)]
pub struct BlacksmithSummary {
    pub metal: u64,
    pub arcane: u64,
    pub dismantle_left: u8,
}

#[derive(Serialize)]
pub struct ShopSummary {
    pub shop: &'static str, // "weapon" | "magic"
    pub items: Vec<ShopItemBrief>,
}

#[derive(Serialize)]
pub struct ShopItemBrief {
    pub pos: u8,
    pub item: ItemBrief,
    pub price_silver: u32,
    pub target_equipment_slot: Option<&'static str>,
    pub main_stat_delta_vs_equipped: Option<i32>,
    pub can_equip: bool,
}

#[derive(Serialize)]
pub struct TasksSummary {
    pub daily_earned_points: u32,
    pub daily_total_points: u32,
    pub daily_claimable_chests: Vec<u8>, // 0-based indices of chests that can be opened
    pub event_earned_points: u32,
    pub event_total_points: u32,
    pub event_claimable_chests: Vec<u8>,
    /// Daily login calendar door is open (next_possible is in the past).
    pub calendar_claimable: bool,
    /// Advent calendar (December) has a door waiting.
    pub advent_calendar_claimable: bool,
}

#[derive(Serialize)]
pub struct MailSummary {
    pub inbox_total: usize,
    pub inbox_unread: usize,
    pub unread_ids: Vec<i32>, // msg_id of unread inbox entries, inbox order
    pub inbox_capacity: u16,
    pub claimables_pending: Vec<i64>, // msg_id of claimable mail not yet claimed and not expired
}

#[derive(Serialize)]
pub struct FortressSummary {
    pub honor: u32,
    // Warehouse (main storage) — `current`/`limit`.
    pub wood_current: u64,
    pub wood_limit: u64,
    pub stone_current: u64,
    pub stone_limit: u64,
    pub experience_current: u64,
    pub experience_limit: u64,
    // Production building buffer (woodcutter/quarry/academy). When
    // `pending == production_limit`, that producer stalls — the real
    // trigger for a gather action, not the warehouse fill.
    pub wood_pending: u64,
    pub wood_production_limit: u64,
    pub stone_pending: u64,
    pub stone_production_limit: u64,
    pub experience_pending: u64,
    pub experience_production_limit: u64,
    pub buildings: Vec<FortressBuildingBrief>,
    pub units: Vec<FortressUnitBrief>,
    pub upgrade_in_progress: Option<FortressUpgradeInfo>,
    pub attack_target_pid: Option<u32>,
    pub attack_target_present: bool,
    pub attack_target_soldier_advice: Option<u16>,
    pub attack_reroll_free: bool,
    pub attack_reroll_silver_cost: u64,
}

#[derive(Serialize)]
pub struct FortressUnitBrief {
    pub name: &'static str, // "soldier" | "archer" | "magician"
    pub level: u16,
    pub count: u16,
    pub in_training: u16,
    /// Server cap on `count + in_training`. Zero means the fortress can't host
    /// this unit yet (training building missing or too low).
    pub limit: u16,
    pub training_finishes_in_sec: Option<i64>,
    pub training_cost_wood: u64,
    pub training_cost_stone: u64,
    pub training_cost_silver: u64,
    pub training_time_sec: u64,
    pub upgrade_cost_wood: u64,
    pub upgrade_cost_stone: u64,
    pub upgrade_next_level: u64,
    pub has_training_building: bool,
}

#[derive(Serialize)]
pub struct FortressBuildingBrief {
    pub name: &'static str,
    pub level: u16,
    pub wood_cost: u64,
    pub stone_cost: u64,
    pub silver_cost: u64,
    pub buildable_now: bool,
}

#[derive(Serialize)]
pub struct FortressUpgradeInfo {
    pub target: String,
    pub finishes_in_sec: i64,
}

#[derive(Serialize)]
pub struct EquippedSummary {
    pub slot: &'static str,
    pub item: ItemBrief,
    /// The item has a gem socket with nothing in it.
    pub has_empty_gem_socket: bool,
    pub main_stat_score: u32,
}

#[derive(Serialize)]
pub struct BackpackItemSummary {
    pub slot: usize,
    pub item: ItemBrief,
    pub sell_price_silver: u32,
    pub target_equipment_slot: Option<&'static str>,
    pub main_stat_delta_vs_equipped: Option<i32>,
    pub is_junk: bool,
    pub potion: Option<PotionBrief>,
    pub gem: Option<GemBrief>,
}

/// A loose gem in the backpack.
#[derive(Serialize)]
pub struct GemBrief {
    /// "strength" | "dexterity" | "intelligence" | "constitution" | "luck" |
    /// "all" | "legendary"
    pub kind: &'static str,
    pub value: u32,
}

#[derive(Serialize)]
pub struct PotionBrief {
    pub kind: &'static str,
    pub size: &'static str,
}

#[derive(Serialize)]
pub struct ItemBrief {
    pub kind: String,
    pub strength: u32,
    pub dexterity: u32,
    pub intelligence: u32,
    pub constitution: u32,
    pub luck: u32,
    pub armor_or_weapon_val: u32,
}

/// How many levels below us a dungeon enemy must be before we attempt it.
pub const DUNGEON_SAFE_MARGIN: u16 = 5;

impl StateSummary {
    pub fn from_game_state(gs: &GameState) -> Self {
        let ch = &gs.character;
        let main = ch.class.main_attribute();

        let active_potions: Vec<ActivePotionSummary> = ch
            .active_potions
            .iter()
            .filter_map(|slot| slot.as_ref())
            .map(|p| ActivePotionSummary {
                kind: potion_kind_name(p.typ),
                size: potion_size_name(p.size),
                expires_in_sec: p.expires.map(|t| (t - Local::now()).num_seconds()),
            })
            .collect();
        let active_potion_slot_free = ch.active_potions.iter().any(|s| s.is_none());

        let backpack_total_slots = ch.inventory.backpack.len();
        let backpack_filled = ch.inventory.backpack.iter().filter(|s| s.is_some()).count();
        let backpack_free_slots = backpack_total_slots.saturating_sub(backpack_filled);

        let character = CharacterSummary {
            name: ch.name.clone(),
            level: ch.level,
            class: format!("{:?}", ch.class),
            main_attribute: attr_name(main),
            experience: ch.experience,
            next_level_xp: ch.next_level_xp,
            gold: (ch.silver as f64) / 100.0,
            silver: ch.silver,
            mushrooms: ch.mushrooms,
            attributes: AttributesSummary {
                strength: attr_stat(ch, AttributeType::Strength),
                dexterity: attr_stat(ch, AttributeType::Dexterity),
                intelligence: attr_stat(ch, AttributeType::Intelligence),
                constitution: attr_stat(ch, AttributeType::Constitution),
                luck: attr_stat(ch, AttributeType::Luck),
            },
            active_potions,
            active_potion_slot_free,
            backpack_free_slots,
            backpack_total_slots,
        };

        let (current_action, busy_until_sec_remaining) = match &gs.tavern.current_action {
            CurrentAction::Idle => ("idle".to_string(), None),
            CurrentAction::Quest {
                quest_idx,
                busy_until,
            } => (
                format!("quest #{quest_idx}"),
                Some((*busy_until - Local::now()).num_seconds()),
            ),
            CurrentAction::CityGuard { hours, busy_until } => (
                format!("city_guard ({hours}h)"),
                Some((*busy_until - Local::now()).num_seconds()),
            ),
            CurrentAction::Expedition => ("expedition".to_string(), None),
            CurrentAction::Unknown(t) => (
                "unknown".to_string(),
                t.map(|ts| (ts - Local::now()).num_seconds()),
            ),
        };

        let (mode, quests, expeditions) = match gs.tavern.available_tasks() {
            AvailableTasks::Quests(qs) => (
                "quests",
                qs.iter()
                    .enumerate()
                    .map(|(i, q)| QuestSummary {
                        index: i as u8,
                        duration_sec: q.base_length,
                        silver: q.base_silver,
                        experience: q.base_experience,
                        item_reward: q.item.as_ref().map(item_brief),
                    })
                    .collect(),
                Vec::new(),
            ),
            AvailableTasks::Expeditions(es) => (
                "expeditions",
                Vec::new(),
                es.iter()
                    .enumerate()
                    .map(|(i, e)| ExpeditionSummary {
                        index: i as u8,
                        target: format!("{:?}", e.target),
                        thirst_for_adventure_sec: e.thirst_for_adventure_sec,
                        special: e.special.map(|s| format!("{:?}", s)),
                    })
                    .collect(),
            ),
        };

        let active_expedition = gs.tavern.expeditions.active().map(|e| {
            let stage_val = e.current_stage();
            let (stage, remaining, encounters, rewards) = match &stage_val {
                ExpeditionStage::Encounters(encs) => {
                    let briefs = encs
                        .iter()
                        .enumerate()
                        .map(|(i, enc)| ExpeditionEncounterBrief {
                            pos: i as u8,
                            typ: format!("{:?}", enc.typ),
                            heroism: enc.heroism,
                            closes_target: enc.typ == e.target_thing
                                && e.target_current < e.target_amount,
                            is_bounty: enc.typ.is_bounty_for().is_some(),
                        })
                        .collect();
                    ("encounters", None, briefs, Vec::new())
                }
                ExpeditionStage::Boss(_) => ("boss", None, Vec::new(), Vec::new()),
                ExpeditionStage::Rewards(rs) => {
                    let briefs = rs
                        .iter()
                        .enumerate()
                        .map(|(i, r)| expedition_reward_brief(i as u8, r))
                        .collect();
                    ("rewards", None, Vec::new(), briefs)
                }
                ExpeditionStage::Waiting { busy_until, .. } => {
                    let secs = (*busy_until - Local::now()).num_seconds();
                    ("waiting", Some(secs), Vec::new(), Vec::new())
                }
                ExpeditionStage::Finished => ("finished", None, Vec::new(), Vec::new()),
                ExpeditionStage::Unknown => ("unknown", None, Vec::new(), Vec::new()),
            };
            ActiveExpeditionSummary {
                target: format!("{:?}", e.target_thing),
                target_current: e.target_current,
                target_amount: e.target_amount,
                current_floor: e.current_floor,
                heroism: e.heroism,
                stage,
                stage_remaining_sec: remaining,
                encounters,
                rewards,
            }
        });

        let questing_preference = match gs.tavern.questing_preference {
            ExpeditionSetting::PreferQuests => "prefer_quests",
            ExpeditionSetting::PreferExpeditions => "prefer_expeditions",
        };

        let tavern = TavernSummary {
            thirst_for_adventure_sec: gs.tavern.thirst_for_adventure_sec,
            beer_available: gs.tavern.beer_max.saturating_sub(gs.tavern.beer_drunk),
            beer_drunk: gs.tavern.beer_drunk,
            beer_max: gs.tavern.beer_max,
            quicksand_glasses: gs.tavern.quicksand_glasses,
            current_action,
            busy_until_sec_remaining,
            mode,
            questing_preference,
            can_change_questing_preference: gs.tavern.can_change_questing_preference(),
            quests,
            expeditions,
            active_expedition,
        };

        let arena = match gs.arena.next_free_fight {
            None => ArenaSummary {
                off_cooldown: true,
                next_free_fight_sec_remaining: None,
                fights_for_xp_today: gs.arena.fights_for_xp,
                enemy_ids: gs.arena.enemy_ids.iter().copied().filter(|&id| id != 0).collect(),
            },
            Some(ts) => {
                let secs = (ts - Local::now()).num_seconds();
                ArenaSummary {
                    off_cooldown: secs <= 0,
                    next_free_fight_sec_remaining: Some(secs),
                    fights_for_xp_today: gs.arena.fights_for_xp,
                    enemy_ids: gs.arena.enemy_ids.iter().copied().filter(|&id| id != 0).collect(),
                }
            }
        };

        let dungeons = dungeons_summary(gs, ch.level);
        let blacksmith = gs.blacksmith.as_ref().map(|b| BlacksmithSummary {
            metal: b.metal,
            arcane: b.arcane,
            dismantle_left: b.dismantle_left,
        });
        let fortress = gs.fortress.as_ref().map(|f| fortress_summary(f, ch.silver, gs));
        let shops = shops_summary(gs, main);
        let tasks = tasks_summary(gs);
        let mail = mail_summary(gs);
        let pets = gs.pets.as_ref().map(pets_summary);
        let underworld = gs
            .underworld
            .as_ref()
            .map(|uw| underworld_summary(uw, ch.silver));
        let hellevator = hellevator_summary(gs);
        let legendary_dungeon = legendary_summary(gs);
        let witch = gs.witch.as_ref().map(witch_summary);
        let toilet = gs.tavern.toilet.as_ref().map(toilet_summary);
        let upgradable_equipped = upgradable_equipped_items(gs);
        let guild = gs.guild.as_ref().map(|g| guild_summary(g, &ch.name));

        let equipment: Vec<EquippedSummary> = ch
            .equipment
            .0
            .iter()
            .filter_map(|(slot, item_opt)| {
                item_opt.as_ref().map(|item| EquippedSummary {
                    slot: slot_name(slot),
                    item: item_brief(item),
                    has_empty_gem_socket: matches!(item.gem_slot, Some(GemSlot::Empty)),
                    main_stat_score: item_main_stat_score(item, main),
                })
            })
            .collect();

        let backpack: Vec<BackpackItemSummary> = ch
            .inventory
            .backpack
            .iter()
            .enumerate()
            .filter_map(|(i, item_opt)| {
                item_opt.as_ref().map(|item| {
                    let target_slot = item.typ.equipment_slot();
                    let delta = target_slot.map(|ts| {
                        let equipped_score = ch
                            .equipment
                            .0
                            .iter()
                            .find(|(slot, _)| *slot == ts)
                            .and_then(|(_, item_opt)| item_opt.as_ref())
                            .map(|it| item_main_stat_score(it, main))
                            .unwrap_or(0);
                        let new_score = item_main_stat_score(item, main);
                        new_score as i32 - equipped_score as i32
                    });
                    let potion = match &item.typ {
                        ItemType::Potion(p) => Some(PotionBrief {
                            kind: potion_kind_name(p.typ),
                            size: potion_size_name(p.size),
                        }),
                        _ => None,
                    };
                    let is_special = matches!(
                        item.typ,
                        ItemType::Potion(_)
                            | ItemType::Scrapbook
                            | ItemType::DungeonKey { .. }
                            | ItemType::HeartOfDarkness
                            | ItemType::WheelOfFortune
                            | ItemType::Mannequin
                            | ItemType::ToiletKey
                            | ItemType::QuickSandGlass
                            // Gems (mined in the fortress) are kept for
                            // socketing — never sold, dismantled or flushed.
                            | ItemType::Gem(_)
                    );
                    // Treat equals as junk too — otherwise swap-outs after
                    // equipping an upgrade can sit in the backpack forever.
                    let is_junk = !is_special
                        && (target_slot.is_none() || delta.map(|d| d <= 0).unwrap_or(true));
                    BackpackItemSummary {
                        slot: i + 1,
                        item: item_brief(item),
                        sell_price_silver: item.price,
                        target_equipment_slot: target_slot.map(slot_name),
                        main_stat_delta_vs_equipped: delta,
                        is_junk,
                        potion,
                        gem: match &item.typ {
                            ItemType::Gem(gem) => Some(GemBrief {
                                kind: gem_kind_name(gem.typ),
                                value: gem.value,
                            }),
                            _ => None,
                        },
                    }
                })
            })
            .collect();

        Self {
            character,
            tavern,
            arena,
            dungeons,
            blacksmith,
            fortress,
            shops,
            tasks,
            mail,
            pets,
            underworld,
            hellevator,
            legendary_dungeon,
            witch,
            toilet,
            upgradable_equipped,
            equipment,
            backpack,
            guild,
        }
    }
}

fn guild_summary(g: &Guild, my_name: &str) -> GuildSummary {
    use sf_api::misc::EnumMapGet;
    let my_rank = g
        .members
        .iter()
        .find(|m| m.name == my_name)
        .map(|m| guild_rank_name(m.guild_rank))
        .unwrap_or("member");
    let me = g.members.iter().find(|m| m.name == my_name);
    let (joined_defense, joined_attack) = match me.and_then(|m| m.battles_joined) {
        None => (false, false),
        Some(BattlesJoined::Defense) => (true, false),
        Some(BattlesJoined::Attack) => (false, true),
        Some(BattlesJoined::Both) => (true, true),
    };
    let today = Local::now().date_naive();
    let portal_fought_today = me
        .and_then(|m| m.portal_fought)
        .map(|t| t.date_naive() == today)
        .unwrap_or(false);
    let treasure_cost = g.upgrade_price.get(GuildSkill::Treasure);
    let instructor_cost = g.upgrade_price.get(GuildSkill::Instructor);
    let pet_cost = g.upgrade_price.get(GuildSkill::Pet);
    let hydra_next = g
        .hydra
        .next_battle
        .map(|t| (t - Local::now()).num_seconds());
    let defending_sec_until = g
        .defending
        .as_ref()
        .map(|b| (b.date - Local::now()).num_seconds());
    let attacking_sec_until = g
        .attacking
        .as_ref()
        .map(|b| (b.date - Local::now()).num_seconds());
    GuildSummary {
        name: g.name.clone(),
        my_rank,
        own_treasure: g.own_treasure_skill,
        own_instructor: g.own_instructor_skill,
        own_pet: g.own_pet_lvl,
        guild_pet_max_lvl: g.pet_max_lvl,
        treasure_cost_silver: treasure_cost.silver,
        treasure_cost_pool_mushrooms: treasure_cost.mushrooms,
        instructor_cost_silver: instructor_cost.silver,
        instructor_cost_pool_mushrooms: instructor_cost.mushrooms,
        pet_cost_silver: pet_cost.silver,
        pet_cost_pool_mushrooms: pet_cost.mushrooms,
        hydra_remaining: g.hydra.remaining_fights,
        hydra_next_battle_sec_remaining: hydra_next,
        hydra_current_life: g.hydra.current_life,
        hydra_max_life: g.hydra.max_life,
        portal_life_percentage: g.portal.life_percentage,
        portal_fought_today,
        defending_sec_until,
        attacking_sec_until,
        joined_attack,
        joined_defense,
    }
}

fn guild_rank_name(r: GuildRank) -> &'static str {
    match r {
        GuildRank::Leader => "leader",
        GuildRank::Officer => "officer",
        GuildRank::Member => "member",
        GuildRank::Invited => "invited",
    }
}

pub fn guild_skill_from_name(n: &str) -> Option<GuildSkill> {
    Some(match n {
        "treasure" => GuildSkill::Treasure,
        "instructor" => GuildSkill::Instructor,
        "pet" => GuildSkill::Pet,
        _ => return None,
    })
}

fn expedition_reward_brief(pos: u8, r: &Reward) -> ExpeditionRewardBrief {
    use sf_api::gamestate::rewards::RewardType::*;
    let (kind, silver, experience, mushrooms, item_name) = match r.typ {
        Silver => ("silver", r.amount, 0u64, 0u32, None),
        XP => ("experience", 0, r.amount, 0, None),
        Mushrooms => ("mushroom", 0, 0, r.amount as u32, None),
        Wood | Stone | Arcane | Metal | Souls => ("resource", 0, 0, 0, Some(format!("{:?}", r.typ))),
        Fruit(_) | FruitBasket => ("fruit", 0, 0, 0, Some(format!("{:?}", r.typ))),
        Honor => ("honor", r.amount, 0, 0, None), // treat honor as a weak silver proxy
        _ => ("other", 0, 0, 0, Some(format!("{:?}", r.typ))),
    };
    ExpeditionRewardBrief {
        pos,
        kind,
        silver,
        experience,
        mushrooms,
        item_name,
    }
}


fn witch_summary(w: &sf_api::gamestate::unlockables::Witch) -> WitchSummary {
    WitchSummary {
        required_slot: w.required_item.map(slot_name),
        cauldron_bubbling: w.cauldron_bubbling,
        progress: w.progress,
        enchantment_price_silver: w.enchantment_price,
    }
}

fn toilet_summary(t: &sf_api::gamestate::tavern::Toilet) -> ToiletSummary {
    ToiletSummary {
        aura: t.aura,
        mana_currently: t.mana_currently,
        mana_total: t.mana_total,
        ready_to_flush: t.mana_currently >= t.mana_total && t.mana_total > 0,
    }
}

fn upgradable_equipped_items(gs: &GameState) -> Vec<UpgradableItemBrief> {
    let bs = match gs.blacksmith.as_ref() {
        Some(b) => b,
        None => return Vec::new(),
    };
    gs.character
        .equipment
        .0
        .iter()
        .filter_map(|(slot, item_opt)| {
            let item = item_opt.as_ref()?;
            let cost = item.upgrade_costs()?;
            let is_epic =
                item.attributes.as_slice().iter().filter(|&&a| a > 0).count() >= 4;
            Some(UpgradableItemBrief {
                slot: slot_name(slot),
                upgrade_count: item.upgrade_count,
                metal_cost: cost.metal,
                arcane_cost: cost.arcane,
                is_epic,
                affordable: bs.metal >= cost.metal && bs.arcane >= cost.arcane,
            })
        })
        .collect()
}

fn hellevator_summary(gs: &GameState) -> HellevatorSummary {
    if let HellevatorStatus::Active(h) = gs.hellevator.status() {
        tracing::debug!(
            key_cards = h.key_cards,
            current_floor = h.current_floor,
            own_best_floor = h.own_best_floor,
            points = h.points,
            next_card = ?h.next_card_generated,
            next_reset = ?h.next_reset,
            monster = ?h.current_monster,
            start = ?gs.hellevator.start,
            end = ?gs.hellevator.end,
            "hellevator state"
        );
    }
    let status = match gs.hellevator.status() {
        HellevatorStatus::NotAvailable => "not_available",
        HellevatorStatus::NotEntered => "not_entered",
        HellevatorStatus::RewardClaimable => "reward_claimable",
        HellevatorStatus::Active(_) => "active",
    };
    let (key_cards, current_floor, points, daily_claimable, daily_yesterday_claimable) =
        if let HellevatorStatus::Active(h) = gs.hellevator.status() {
            let dc = h.rewards_today.as_ref().map(|r| r.claimable()).unwrap_or(false);
            let dyc = h
                .rewards_yesterday
                .as_ref()
                .map(|r| r.claimable())
                .unwrap_or(false);
            (h.key_cards, h.current_floor, h.points, dc, dyc)
        } else {
            (0, 0, 0, false, false)
        };
    HellevatorSummary {
        status,
        key_cards,
        current_floor,
        points,
        daily_claimable,
        daily_yesterday_claimable,
    }
}

fn legendary_summary(gs: &GameState) -> LegendaryDungeonSummary {
    let status = match gs.legendary_dungeon.status() {
        LegendaryDungeonStatus::Unavailable => "unavailable",
        LegendaryDungeonStatus::NotEntered(_) => "not_entered",
        LegendaryDungeonStatus::Ended(_) => "ended",
        LegendaryDungeonStatus::DoorSelect { .. } => "door_select",
        LegendaryDungeonStatus::PickGem { .. } => "pick_gem",
        LegendaryDungeonStatus::Healing { .. } => "healing",
        LegendaryDungeonStatus::Room { .. } => "room",
        LegendaryDungeonStatus::TakeItem { .. } => "take_item",
        LegendaryDungeonStatus::Unknown => "unknown",
    };
    LegendaryDungeonSummary { status }
}

fn underworld_summary(
    uw: &sf_api::gamestate::underworld::Underworld,
    silver: u64,
) -> UnderworldSummary {
    let buildings_order = [
        UnderworldBuildingType::HeartOfDarkness,
        UnderworldBuildingType::Gate,
        UnderworldBuildingType::GoldPit,
        UnderworldBuildingType::SoulExtractor,
        UnderworldBuildingType::GoblinPit,
        UnderworldBuildingType::TortureChamber,
        UnderworldBuildingType::GladiatorTrainer,
        UnderworldBuildingType::TrollBlock,
        UnderworldBuildingType::Adventuromatic,
        UnderworldBuildingType::Keeper,
    ];
    let no_upgrade_in_progress = uw.upgrade_building.is_none();
    let buildings: Vec<UnderworldBuildingBrief> = buildings_order
        .iter()
        .map(|&bt| {
            let b = uw.buildings.get(bt);
            let affordable =
                b.upgrade_cost.silver <= silver && b.upgrade_cost.souls <= uw.souls_current;
            UnderworldBuildingBrief {
                name: underworld_building_name(bt),
                level: b.level,
                upgrade_cost_silver: b.upgrade_cost.silver,
                upgrade_cost_souls: b.upgrade_cost.souls,
                upgrade_time_sec: b.upgrade_cost.time.as_secs(),
                buildable_now: no_upgrade_in_progress && affordable,
            }
        })
        .collect();

    let units: Vec<UnderworldUnitBrief> = [
        UnderworldUnitType::Goblin,
        UnderworldUnitType::Troll,
        UnderworldUnitType::Keeper,
    ]
    .iter()
    .map(|&ut| {
        let u = uw.units.get(ut);
        UnderworldUnitBrief {
            name: underworld_unit_name(ut),
            level: u.level,
            count: u.count,
            upgrade_cost_silver: u.upgrade_cost.silver,
            upgrade_cost_souls: u.upgrade_cost.souls,
            upgrade_next_level: u.upgrade_next_lvl,
        }
    })
    .collect();

    let resources_order = [
        UnderworldResourceType::Souls,
        UnderworldResourceType::Silver,
        UnderworldResourceType::ThirstForAdventure,
    ];
    let resources: Vec<UnderworldResourceBrief> = resources_order
        .iter()
        .map(|&rt| {
            let p = uw.production.get(rt);
            UnderworldResourceBrief {
                name: underworld_resource_name(rt),
                current: p.last_collectable,
                limit: p.limit,
                per_hour: p.per_hour,
            }
        })
        .collect();

    let upgrade_in_progress = uw.upgrade_building.map(|target| UnderworldUpgradeInfo {
        target: underworld_building_name(target).to_string(),
        finishes_in_sec: uw
            .upgrade_finish
            .map(|t| (t - Local::now()).num_seconds())
            .unwrap_or(0),
    });

    UnderworldSummary {
        souls_current: uw.souls_current,
        souls_limit: uw.souls_limit,
        resources,
        buildings,
        units,
        upgrade_in_progress,
        lure_level: uw.lure_level,
        lured_today: uw.lured_today,
    }
}

pub fn underworld_building_name(bt: UnderworldBuildingType) -> &'static str {
    match bt {
        UnderworldBuildingType::HeartOfDarkness => "heart_of_darkness",
        UnderworldBuildingType::Gate => "gate",
        UnderworldBuildingType::GoldPit => "gold_pit",
        UnderworldBuildingType::SoulExtractor => "soul_extractor",
        UnderworldBuildingType::GoblinPit => "goblin_pit",
        UnderworldBuildingType::TortureChamber => "torture_chamber",
        UnderworldBuildingType::GladiatorTrainer => "gladiator_trainer",
        UnderworldBuildingType::TrollBlock => "troll_block",
        UnderworldBuildingType::Adventuromatic => "adventuromatic",
        UnderworldBuildingType::Keeper => "keeper",
    }
}

pub fn underworld_building_from_name(n: &str) -> Option<UnderworldBuildingType> {
    Some(match n {
        "heart_of_darkness" => UnderworldBuildingType::HeartOfDarkness,
        "gate" => UnderworldBuildingType::Gate,
        "gold_pit" => UnderworldBuildingType::GoldPit,
        "soul_extractor" => UnderworldBuildingType::SoulExtractor,
        "goblin_pit" => UnderworldBuildingType::GoblinPit,
        "torture_chamber" => UnderworldBuildingType::TortureChamber,
        "gladiator_trainer" => UnderworldBuildingType::GladiatorTrainer,
        "troll_block" => UnderworldBuildingType::TrollBlock,
        "adventuromatic" => UnderworldBuildingType::Adventuromatic,
        "keeper" => UnderworldBuildingType::Keeper,
        _ => return None,
    })
}

pub fn underworld_unit_name(ut: UnderworldUnitType) -> &'static str {
    match ut {
        UnderworldUnitType::Goblin => "goblin",
        UnderworldUnitType::Troll => "troll",
        UnderworldUnitType::Keeper => "keeper",
    }
}

pub fn underworld_unit_from_name(n: &str) -> Option<UnderworldUnitType> {
    Some(match n {
        "goblin" => UnderworldUnitType::Goblin,
        "troll" => UnderworldUnitType::Troll,
        "keeper" => UnderworldUnitType::Keeper,
        _ => return None,
    })
}

pub fn underworld_resource_name(rt: UnderworldResourceType) -> &'static str {
    match rt {
        UnderworldResourceType::Souls => "souls",
        UnderworldResourceType::Silver => "silver",
        UnderworldResourceType::ThirstForAdventure => "thirst_for_adventure",
    }
}

pub fn underworld_resource_from_name(n: &str) -> Option<UnderworldResourceType> {
    Some(match n {
        "souls" => UnderworldResourceType::Souls,
        "silver" => UnderworldResourceType::Silver,
        "thirst_for_adventure" => UnderworldResourceType::ThirstForAdventure,
        _ => return None,
    })
}

fn pets_summary(p: &sf_api::gamestate::unlockables::Pets) -> PetsSummary {
    let next_free_exploration_sec_remaining = p
        .next_free_exploration
        .map(|t| (t - Local::now()).num_seconds());

    let habitats: Vec<PetHabitatSummary> = [
        HabitatType::Shadow,
        HabitatType::Light,
        HabitatType::Earth,
        HabitatType::Fire,
        HabitatType::Water,
    ]
    .iter()
    .map(|&h| {
        let hab = p.habitats.get(h);
        let (is_finished, next_fight_lvl, fights_won) = match hab.exploration {
            HabitatExploration::Finished => (true, None, 20),
            HabitatExploration::Exploring { fights_won, next_fight_lvl } => {
                (false, Some(next_fight_lvl), fights_won)
            }
        };
        let hungry_pet_ids: Vec<u32> = hab
            .pets
            .iter()
            .filter(|pet| pet.level > 0 && pet.level < p.max_pet_level && pet.fruits_today < PET_DAILY_FEED_CAP)
            .map(|pet| pet.id)
            .collect();
        let strongest = hab
            .pets
            .iter()
            .filter(|pet| pet.level > 0)
            .max_by_key(|pet| pet.level);
        PetHabitatSummary {
            name: habitat_name(h),
            fruits_wallet: hab.fruits,
            fights_won,
            is_finished,
            next_fight_lvl,
            battled_opponent_today: hab.battled_opponent,
            hungry_pet_ids,
            strongest_pet_id: strongest.map(|pet| pet.id),
            strongest_pet_level: strongest.map(|pet| pet.level).unwrap_or(0),
        }
    })
    .collect();

    let opponent = {
        let o = &p.opponent;
        if o.id == 0 {
            None
        } else {
            Some(PetOpponentSummary {
                pid: o.id,
                habitat: o.habitat.map(habitat_name),
                next_free_battle_sec_remaining: o
                    .next_free_battle
                    .map(|t| (t - Local::now()).num_seconds()),
                pet_count: o.pet_count,
                level_total: o.level_total,
            })
        }
    };

    PetsSummary {
        rank: p.rank,
        honor: p.honor,
        total_collected: p.total_collected,
        max_pet_level: p.max_pet_level,
        next_free_exploration_sec_remaining,
        habitats,
        opponent,
    }
}

pub fn habitat_name(h: HabitatType) -> &'static str {
    match h {
        HabitatType::Shadow => "shadow",
        HabitatType::Light => "light",
        HabitatType::Earth => "earth",
        HabitatType::Fire => "fire",
        HabitatType::Water => "water",
    }
}

pub fn habitat_from_name(n: &str) -> Option<HabitatType> {
    Some(match n {
        "shadow" => HabitatType::Shadow,
        "light" => HabitatType::Light,
        "earth" => HabitatType::Earth,
        "fire" => HabitatType::Fire,
        "water" => HabitatType::Water,
        _ => return None,
    })
}

fn shops_summary(gs: &GameState, main: AttributeType) -> Vec<ShopSummary> {
    let class = gs.character.class;
    let equipment = &gs.character.equipment;
    [ShopType::Weapon, ShopType::Magic]
        .iter()
        .map(|&st| {
            let shop = gs.shops.get(st);
            let shop_name = match st {
                ShopType::Weapon => "weapon",
                ShopType::Magic => "magic",
            };
            let items: Vec<ShopItemBrief> = shop
                .items
                .iter()
                .enumerate()
                .filter_map(|(i, item)| {
                    // Skip placeholder items the game uses for empty slots.
                    if item.price == 0 || item.price == u32::MAX {
                        return None;
                    }
                    let target_slot = item.typ.equipment_slot();
                    let delta = target_slot.map(|ts| {
                        let equipped_score = equipment
                            .0
                            .iter()
                            .find(|(slot, _)| *slot == ts)
                            .and_then(|(_, it)| it.as_ref())
                            .map(|it| item_main_stat_score(it, main))
                            .unwrap_or(0);
                        let new_score = item_main_stat_score(item, main);
                        new_score as i32 - equipped_score as i32
                    });
                    Some(ShopItemBrief {
                        pos: i as u8,
                        item: item_brief(item),
                        price_silver: item.price,
                        target_equipment_slot: target_slot.map(slot_name),
                        main_stat_delta_vs_equipped: delta,
                        can_equip: item.can_be_equipped_by(class),
                    })
                })
                .collect();
            ShopSummary {
                shop: shop_name,
                items,
            }
        })
        .collect()
}

fn tasks_summary(gs: &GameState) -> TasksSummary {
    let tasks = &gs.specials.tasks;
    tracing::debug!(
        collected = gs.specials.calendar.collected,
        next_possible = ?gs.specials.calendar.next_possible,
        advent = gs.specials.advent_calendar.is_some(),
        "calendar state"
    );
    let daily_earned = tasks.daily.earned_points();
    let daily_total = tasks.daily.total_points();
    let event_earned = tasks.event.earned_points();
    let event_total = tasks.event.total_points();
    let daily_claimable: Vec<u8> = (0..3u8)
        .filter(|&pos| tasks.daily.can_open_chest(pos as usize))
        .collect();
    let event_claimable: Vec<u8> = (0..3u8)
        .filter(|&pos| tasks.event.can_open_chest(pos as usize))
        .collect();
    TasksSummary {
        daily_earned_points: daily_earned,
        daily_total_points: daily_total,
        daily_claimable_chests: daily_claimable,
        event_earned_points: event_earned,
        event_total_points: event_total,
        event_claimable_chests: event_claimable,
        calendar_claimable: gs
            .specials
            .calendar
            .next_possible
            .map(|t| t <= Local::now())
            .unwrap_or(false),
        advent_calendar_claimable: gs.specials.advent_calendar.is_some(),
    }
}

fn mail_summary(gs: &GameState) -> MailSummary {
    let m = &gs.mail;
    let now = Local::now();
    let claimables_pending: Vec<i64> = m
        .claimables
        .iter()
        .filter(|c| {
            c.status != ClaimableStatus::Claimed
                && c.claimable_until.map(|t| t > now).unwrap_or(true)
        })
        .map(|c| c.msg_id)
        .collect();
    let unread_ids: Vec<i32> = m
        .inbox
        .iter()
        .filter(|e| !e.read)
        .map(|e| e.msg_id)
        .collect();
    MailSummary {
        inbox_total: m.inbox.len(),
        inbox_unread: unread_ids.len(),
        unread_ids,
        inbox_capacity: m.inbox_capacity,
        claimables_pending,
    }
}

fn dungeons_summary(gs: &GameState, my_level: u16) -> DungeonsSummary {
    let (off_cooldown, remaining) = match gs.dungeons.next_free_fight {
        None => (true, None),
        Some(t) => {
            let secs = (t - Local::now()).num_seconds();
            (secs <= 0, Some(secs))
        }
    };

    let mut available: Vec<DungeonBrief> = Vec::new();
    let tower = {
        let prog = gs.dungeons.light.get(LightDungeon::Tower);
        match prog {
            DungeonProgress::Open { finished } => {
                let d = Dungeon::Light(LightDungeon::Tower);
                let enemy = gs.dungeons.current_enemy(d);
                let winnable = enemy
                    .map(|m| m.level.saturating_add(DUNGEON_SAFE_MARGIN) <= my_level)
                    .unwrap_or(false);
                Some(TowerBrief {
                    current_floor: *finished,
                    enemy_level: enemy.map(|m| m.level),
                    enemy_class: enemy.map(|m| format!("{:?}", m.class)),
                    winnable,
                })
            }
            _ => None,
        }
    };

    let portal = gs.dungeons.portal.as_ref().map(|p| PortalBrief {
        can_fight: p.can_fight,
        finished: p.finished,
        enemy_hp_percentage: p.enemy_hp_percentage,
    });

    for (dkey, prog) in gs.dungeons.light.iter() {
        if let DungeonProgress::Open { finished } = prog {
            if dkey == LightDungeon::Tower {
                // Tower is reported separately — see `tower` above.
                continue;
            }
            let d = Dungeon::Light(dkey);
            let enemy = gs.dungeons.current_enemy(d);
            available.push(DungeonBrief {
                name: format!("{:?}", dkey),
                kind: "light",
                current_floor: *finished,
                enemy_level: enemy.map(|m| m.level),
                enemy_class: enemy.map(|m| format!("{:?}", m.class)),
            });
        }
    }
    for (dkey, prog) in gs.dungeons.shadow.iter() {
        if let DungeonProgress::Open { finished } = prog {
            let d = Dungeon::Shadow(dkey);
            let enemy = gs.dungeons.current_enemy(d);
            available.push(DungeonBrief {
                name: format!("{:?}", dkey),
                kind: "shadow",
                current_floor: *finished,
                enemy_level: enemy.map(|m| m.level),
                enemy_class: enemy.map(|m| format!("{:?}", m.class)),
            });
        }
    }

    let best_winnable_name = available
        .iter()
        .filter(|d| {
            d.enemy_level
                .map(|lv| lv.saturating_add(DUNGEON_SAFE_MARGIN) <= my_level)
                .unwrap_or(false)
        })
        .min_by_key(|d| d.enemy_level.unwrap_or(u16::MAX))
        .map(|d| d.name.clone());

    DungeonsSummary {
        off_cooldown,
        next_free_fight_sec_remaining: remaining,
        available,
        best_winnable_name,
        tower,
        portal,
    }
}

fn fortress_summary(
    f: &sf_api::gamestate::fortress::Fortress,
    silver: u64,
    gs: &GameState,
) -> FortressSummary {
    let wood = f.resources.get(FortressResourceType::Wood);
    let stone = f.resources.get(FortressResourceType::Stone);
    let exp = f.resources.get(FortressResourceType::Experience);

    let buildings: Vec<FortressBuildingBrief> = [
        FortressBuildingType::Fortress,
        FortressBuildingType::LaborersQuarters,
        FortressBuildingType::WoodcuttersHut,
        FortressBuildingType::Quarry,
        FortressBuildingType::GemMine,
        FortressBuildingType::Academy,
        FortressBuildingType::ArcheryGuild,
        FortressBuildingType::Barracks,
        FortressBuildingType::MagesTower,
        FortressBuildingType::Treasury,
        FortressBuildingType::Smithy,
        FortressBuildingType::Wall,
    ]
    .iter()
    .map(|bt| {
        let b = f.buildings.get(*bt);
        FortressBuildingBrief {
            name: fortress_building_name(*bt),
            level: b.level,
            wood_cost: b.upgrade_cost.wood,
            stone_cost: b.upgrade_cost.stone,
            silver_cost: b.upgrade_cost.silver,
            buildable_now: f.can_build(*bt, silver),
        }
    })
    .collect();

    let upgrade_in_progress = f.building_upgrade.target.map(|target| {
        let finishes_in = f
            .building_upgrade
            .finish
            .map(|t| (t - Local::now()).num_seconds())
            .unwrap_or(0);
        FortressUpgradeInfo {
            target: fortress_building_name(target).to_string(),
            finishes_in_sec: finishes_in,
        }
    });

    let reroll_free = f
        .attack_free_reroll
        .map(|t| t <= Local::now())
        .unwrap_or(true);

    let units: Vec<FortressUnitBrief> = [
        FortressUnitType::Soldier,
        FortressUnitType::Magician,
        FortressUnitType::Archer,
    ]
    .iter()
    .map(|&ut| {
        let u = f.units.get(ut);
        let training_building = fortress_unit_training_building(ut);
        let has_building = f.buildings.get(training_building).level > 0;
        let training_finishes_in_sec = u
            .training
            .finish
            .map(|t| (t - Local::now()).num_seconds());
        FortressUnitBrief {
            name: fortress_unit_name(ut),
            level: u.level,
            count: u.count,
            in_training: u.in_training,
            limit: u.limit,
            training_finishes_in_sec,
            training_cost_wood: u.training.cost.wood,
            training_cost_stone: u.training.cost.stone,
            training_cost_silver: u.training.cost.silver,
            training_time_sec: u.training.cost.time.as_secs(),
            upgrade_cost_wood: u.upgrade_cost.wood,
            upgrade_cost_stone: u.upgrade_cost.stone,
            upgrade_next_level: u.upgrade_next_lvl,
            has_training_building: has_building,
        }
    })
    .collect();

    let attack_target_pid = f.attack_target;
    let attack_target_soldier_advice = attack_target_pid.and_then(|pid| {
        gs.lookup
            .lookup_pid(pid)
            .and_then(|op| op.fortress.as_ref())
            .map(|of| of.soldier_advice)
    });

    FortressSummary {
        honor: f.honor,
        wood_current: wood.current,
        wood_limit: wood.limit,
        stone_current: stone.current,
        stone_limit: stone.limit,
        experience_current: exp.current,
        experience_limit: exp.limit,
        wood_pending: wood.production.last_collectable,
        wood_production_limit: wood.production.limit,
        stone_pending: stone.production.last_collectable,
        stone_production_limit: stone.production.limit,
        experience_pending: exp.production.last_collectable,
        experience_production_limit: exp.production.limit,
        buildings,
        units,
        upgrade_in_progress,
        attack_target_pid,
        attack_target_present: f.attack_target.is_some(),
        attack_target_soldier_advice,
        attack_reroll_free: reroll_free,
        attack_reroll_silver_cost: f.opponent_reroll_price,
    }
}

pub fn fortress_unit_name(ut: FortressUnitType) -> &'static str {
    match ut {
        FortressUnitType::Soldier => "soldier",
        FortressUnitType::Magician => "magician",
        FortressUnitType::Archer => "archer",
    }
}

pub fn fortress_unit_from_name(n: &str) -> Option<FortressUnitType> {
    Some(match n {
        "soldier" => FortressUnitType::Soldier,
        "magician" => FortressUnitType::Magician,
        "archer" => FortressUnitType::Archer,
        _ => return None,
    })
}

fn fortress_unit_training_building(ut: FortressUnitType) -> FortressBuildingType {
    match ut {
        FortressUnitType::Soldier => FortressBuildingType::Barracks,
        FortressUnitType::Magician => FortressBuildingType::MagesTower,
        FortressUnitType::Archer => FortressBuildingType::ArcheryGuild,
    }
}

pub fn fortress_building_name(bt: FortressBuildingType) -> &'static str {
    match bt {
        FortressBuildingType::Fortress => "fortress",
        FortressBuildingType::LaborersQuarters => "laborers_quarters",
        FortressBuildingType::WoodcuttersHut => "woodcutters_hut",
        FortressBuildingType::Quarry => "quarry",
        FortressBuildingType::GemMine => "gem_mine",
        FortressBuildingType::Academy => "academy",
        FortressBuildingType::ArcheryGuild => "archery_guild",
        FortressBuildingType::Barracks => "barracks",
        FortressBuildingType::MagesTower => "mages_tower",
        FortressBuildingType::Treasury => "treasury",
        FortressBuildingType::Smithy => "smithy",
        FortressBuildingType::Wall => "wall",
    }
}

pub fn fortress_building_from_name(n: &str) -> Option<FortressBuildingType> {
    Some(match n {
        "fortress" => FortressBuildingType::Fortress,
        "laborers_quarters" => FortressBuildingType::LaborersQuarters,
        "woodcutters_hut" => FortressBuildingType::WoodcuttersHut,
        "quarry" => FortressBuildingType::Quarry,
        "gem_mine" => FortressBuildingType::GemMine,
        "academy" => FortressBuildingType::Academy,
        "archery_guild" => FortressBuildingType::ArcheryGuild,
        "barracks" => FortressBuildingType::Barracks,
        "mages_tower" => FortressBuildingType::MagesTower,
        "treasury" => FortressBuildingType::Treasury,
        "smithy" => FortressBuildingType::Smithy,
        "wall" => FortressBuildingType::Wall,
        _ => return None,
    })
}

pub fn fortress_resource_from_name(n: &str) -> Option<FortressResourceType> {
    Some(match n {
        "wood" => FortressResourceType::Wood,
        "stone" => FortressResourceType::Stone,
        "experience" => FortressResourceType::Experience,
        _ => return None,
    })
}

pub fn find_light_dungeon(name: &str) -> Option<LightDungeon> {
    use strum::IntoEnumIterator;
    LightDungeon::iter().find(|d| format!("{:?}", d) == name)
}

pub fn find_shadow_dungeon(name: &str) -> Option<ShadowDungeon> {
    use strum::IntoEnumIterator;
    ShadowDungeon::iter().find(|d| format!("{:?}", d) == name)
}

fn item_main_stat_score(item: &Item, main: AttributeType) -> u32 {
    let m = *item.attributes.get(main);
    let c = *item.attributes.get(AttributeType::Constitution);
    let base = m * 2 + c;
    let weapon_bonus = match &item.typ {
        sf_api::gamestate::items::ItemType::Weapon { min_dmg, max_dmg } => min_dmg + max_dmg,
        _ => 0,
    };
    base + weapon_bonus
}

/// Silver cost of buying the next attribute point, given how many have
/// already been bought for that attribute. Ported from HafisCZ sf-tools
/// `Calculations.goldAttributeCost` — the canonical community implementation.
/// Does NOT depend on character level, class, or attribute kind.
///
/// Reference: https://github.com/HafisCZ/sf-tools (js/playa/calculations.js).
pub fn next_point_cost(times_bought: u32) -> u64 {
    let curve = gold_curve();
    let mut sum: u64 = 0;
    for i in 0..5u32 {
        let num = (1 + (times_bought + i) / 5) as usize;
        if num >= 800 {
            // sf-tools caps individual terms at 5e9 gold; cap total at 10M gold = 1B silver.
            return 1_000_000_000;
        }
        sum += curve[num];
    }
    // sf-tools: gold_cost = 5 * floor(floor(sum/5)/5) / 100, capped at 10M gold.
    // In silver (= gold × 100): silver_cost = 5 * floor(floor(sum/5)/5), cap 1E9.
    let silver = 5 * ((sum / 5) / 5);
    silver.min(1_000_000_000)
}

/// Precomputed gold curve indexed by "level number" used inside the
/// attribute-cost loop. Matches sf-tools' `GOLD_CURVE` exactly.
fn gold_curve() -> &'static [u64; 650] {
    use std::sync::OnceLock;
    static CURVE: OnceLock<[u64; 650]> = OnceLock::new();
    CURVE.get_or_init(|| {
        let mut a = [0u64; 650];
        a[1] = 25;
        a[2] = 50;
        a[3] = 75;
        for i in 4..650 {
            let prev = a[i - 1];
            let half = a[i / 2] / 3;
            let third = a[i / 3] / 4;
            let v = ((prev + half + third) / 5) * 5;
            a[i] = v.min(1_000_000_000);
        }
        a
    })
}

fn attr_name(a: AttributeType) -> &'static str {
    match a {
        AttributeType::Strength => "strength",
        AttributeType::Dexterity => "dexterity",
        AttributeType::Intelligence => "intelligence",
        AttributeType::Constitution => "constitution",
        AttributeType::Luck => "luck",
    }
}

fn attr_stat(ch: &Character, a: AttributeType) -> AttributeStat {
    let times_bought = *ch.attribute_times_bought.get(a);
    AttributeStat {
        base: *ch.attribute_basis.get(a),
        additions: *ch.attribute_additions.get(a),
        times_bought,
        next_point_cost_silver: next_point_cost(times_bought),
    }
}

fn item_brief(item: &Item) -> ItemBrief {
    use sf_api::command::AttributeType::*;
    let a = &item.attributes;
    ItemBrief {
        kind: format!("{:?}", item.typ),
        strength: *a.get(Strength),
        dexterity: *a.get(Dexterity),
        intelligence: *a.get(Intelligence),
        constitution: *a.get(Constitution),
        luck: *a.get(Luck),
        armor_or_weapon_val: item.type_specific_val,
    }
}

fn gem_kind_name(t: GemType) -> &'static str {
    match t {
        GemType::Strength => "strength",
        GemType::Dexterity => "dexterity",
        GemType::Intelligence => "intelligence",
        GemType::Constitution => "constitution",
        GemType::Luck => "luck",
        GemType::All => "all",
        GemType::Legendary => "legendary",
    }
}

pub fn equipment_slot_from_name(n: &str) -> Option<EquipmentSlot> {
    Some(match n {
        "hat" => EquipmentSlot::Hat,
        "chest" => EquipmentSlot::BreastPlate,
        "gloves" => EquipmentSlot::Gloves,
        "boots" => EquipmentSlot::FootWear,
        "amulet" => EquipmentSlot::Amulet,
        "belt" => EquipmentSlot::Belt,
        "ring" => EquipmentSlot::Ring,
        "talisman" => EquipmentSlot::Talisman,
        "weapon" => EquipmentSlot::Weapon,
        "offhand" => EquipmentSlot::Shield,
        _ => return None,
    })
}

fn slot_name(s: EquipmentSlot) -> &'static str {
    match s {
        EquipmentSlot::Hat => "hat",
        EquipmentSlot::BreastPlate => "chest",
        EquipmentSlot::Gloves => "gloves",
        EquipmentSlot::FootWear => "boots",
        EquipmentSlot::Amulet => "amulet",
        EquipmentSlot::Belt => "belt",
        EquipmentSlot::Ring => "ring",
        EquipmentSlot::Talisman => "talisman",
        EquipmentSlot::Weapon => "weapon",
        EquipmentSlot::Shield => "offhand",
    }
}

pub fn potion_kind_name(t: PotionType) -> &'static str {
    match t {
        PotionType::Strength => "strength",
        PotionType::Dexterity => "dexterity",
        PotionType::Intelligence => "intelligence",
        PotionType::Constitution => "constitution",
        PotionType::Luck => "luck",
        PotionType::EternalLife => "eternal_life",
    }
}

pub fn potion_size_name(s: PotionSize) -> &'static str {
    match s {
        PotionSize::Small => "small",
        PotionSize::Medium => "medium",
        PotionSize::Large => "large",
    }
}
