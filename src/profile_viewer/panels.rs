// SPDX-License-Identifier: GPL-3.0-only
//! NEU layouts for the specialized SkyBlockPv screens.
use super::{
    Action, MUTED, Rows, TEXT, add, button, catacombs_level, centered, compact_number, contains,
    elide, human, item_text, neu_reference, number, reference_icon, slice, sprite,
};
use crate::economy::coins;
use mod_api::{ClientHost, DrawContext, ItemStack, Text};
use serde_json::Value;
use std::collections::HashMap;

pub(super) struct Panels {
    pub(super) trees: [super::trees::Tree; 2],
    dungeon_info: Rows,
    dungeon_levels: Vec<(String, u64, bool)>,
    runs: [[Floor; 8]; 2],
    mining: [Rows; 4],
    glacite: Option<Glacite>,
    fishing: [Rows; 3],
    trophies: [Vec<Trophy>; 2],
    foraging: [Rows; 2],
    farming: [Rows; 2],
    chips: Vec<(String, u64)>,
    chocolate: [Rows; 2],
    employees: Vec<(String, String, u64)>,
    rabbits: Rows,
    factions: Vec<Faction>,
    rift: Rows,
    timecharms: Vec<(String, String, Option<String>)>,
    loadouts: [Option<Loadout>; 27],
}

struct Loadout {
    name: String,
    armor: Option<usize>,
    equipment: Option<usize>,
    details: Rows,
}

#[derive(Default)]
struct Floor {
    runs: Option<u64>,
    fastest: Option<u64>,
    fastest_s: Option<u64>,
    score: Option<u64>,
}

#[cfg(test)]
#[test]
fn public_dungeon_counters_accept_both_number_encodings() {
    let member = serde_json::json!({"dungeons":{"dungeon_types":{
        "catacombs":{"tier_completions":{"0":1.0,"7":42.0},"fastest_time_s_plus":{"7":125000.0}},
        "master_catacombs":{"tier_completions":{"7":18}}
    }}});
    let panels = Panels::from_member(&member, &Vec::new());
    assert_eq!(panels.runs[0][0].runs, Some(1));
    assert_eq!(panels.runs[0][7].runs, Some(42));
    assert_eq!(panels.runs[0][7].fastest_s, Some(125000));
    assert_eq!(panels.runs[1][7].runs, Some(18));
    assert!(panels.runs[1][0].runs.is_none());
}

struct Trophy {
    name: String,
    total: Option<u64>,
    rarity: [Option<u64>; 4],
    tasks: bool,
}

struct Faction {
    name: String,
    level: Option<u64>,
    rabbits: [Vec<Rabbit>; 5],
}

struct Rabbit {
    name: String,
    count: Option<u64>,
    texture: Option<&'static str>,
}
struct Glacite {
    info: Rows,
    corpses: Rows,
    fossils: Vec<String>,
}

impl Glacite {
    fn read(data: &Value) -> Option<Self> {
        data.as_object()?;
        let mut info = Rows::new();
        add(
            &mut info,
            "Mineshafts Entered",
            &data["mineshafts_entered"],
            "",
        );
        add(&mut info, "Fossil Dust", &data["fossil_dust"], "");
        let mut corpses = Rows::new();
        let looted = &data["corpses_looted"];
        for kind in ["lapis", "tungsten", "umber", "vanguard"] {
            add(
                &mut corpses,
                &format!("{} Corpses", human(kind)),
                &looted[kind],
                "",
            );
        }
        let milestones = &neu_reference()["mining"]["corpse_milestones"];
        if let Some((thresholds, known)) =
            milestones["milestones"].as_array().zip(looted.as_object())
        {
            let level = thresholds
                .iter()
                .rposition(|threshold| {
                    threshold.as_object().is_some_and(|requirements| {
                        requirements.iter().all(|(corpse, required)| {
                            number(required).is_some_and(|required| {
                                known.get(corpse).and_then(number).unwrap_or(0.0) >= required
                            })
                        })
                    })
                })
                .map_or(0, |idx| idx + 1);
            if let Some(max) = milestones["max_milestone"].as_u64() {
                corpses.push(("Corpse Milestone".into(), format!("{level}/{max}")));
            }
        }
        let fossils = data["fossils_donated"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        Some(Self {
            info,
            corpses,
            fossils,
        })
    }
}

fn compact(value: &Value) -> Option<String> {
    number(value).map(compact_number)
}

fn duration(ms: u64) -> String {
    format!("{}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

fn trophies(data: &Value) -> Vec<Trophy> {
    let Some(data) = data.as_object() else {
        return Vec::new();
    };
    let tiers = ["bronze", "silver", "gold", "diamond"];
    let mut names = std::collections::BTreeSet::new();
    for (name, value) in data {
        if !value.is_number() || name == "total_caught" {
            continue;
        }
        let name = name
            .rsplit_once('_')
            .filter(|(_, suffix)| tiers.contains(suffix))
            .map_or(name.as_str(), |(name, _)| name);
        names.insert(name);
    }
    names
        .into_iter()
        .filter_map(|name| {
            let rarity =
                tiers.map(|tier| data.get(&format!("{name}_{tier}")).and_then(Value::as_u64));
            rarity.iter().any(Option::is_some).then(|| Trophy {
                name: human(name),
                total: data.get(name).and_then(Value::as_u64),
                rarity,
                tasks: false,
            })
        })
        .collect()
}

fn frogs(tasks: &Value) -> Vec<Trophy> {
    let Some(tasks) = tasks.as_array() else {
        return Vec::new();
    };
    let completed: std::collections::HashSet<_> = tasks.iter().filter_map(Value::as_str).collect();
    [
        "COMMON_FROG",
        "LEAP_FROG",
        "WETLANDS_FROG",
        "REALITY_HOPPER",
        "EXPLODING_FROG",
        "BLESSED_FROG",
        "SEA_FROG",
        "BULLFROG",
        "TREE_FROG",
        "CAVE_FROG",
        "HIGHLANDS_FROG",
        "PUDDLE_JUMPER",
    ]
    .into_iter()
    .map(|id| Trophy {
        name: human(id),
        total: None,
        rarity: ["BRONZE", "SILVER", "GOLD", "DIAMOND"].map(|rarity| {
            Some(u64::from(
                completed.contains(format!("TROPHY_{id}_{rarity}").as_str()),
            ))
        }),
        tasks: true,
    })
    .collect()
}

impl Panels {
    pub(super) fn from_member(member: &Value, dungeon: &Rows) -> Self {
        let dungeons = &member["dungeons"];
        let dungeon_info = dungeon
            .iter()
            .filter(|(label, _)| {
                matches!(label.as_str(), "Class Average" | "Secrets" | "Secrets/Run")
            })
            .cloned()
            .collect();
        let mut dungeon_levels = Vec::new();
        let types = &dungeons["dungeon_types"];
        if let Some(xp) = number(&types["catacombs"]["experience"]) {
            dungeon_levels.push(("Catacombs".into(), xp as u64, false));
        }
        for class in ["healer", "mage", "berserk", "archer", "tank"] {
            if let Some(xp) = number(&dungeons["player_classes"][class]["experience"]) {
                dungeon_levels.push((
                    human(class),
                    xp as u64,
                    dungeons["selected_dungeon_class"].as_str() == Some(class),
                ));
            }
        }
        let runs = ["catacombs", "master_catacombs"].map(|kind| {
            let data = &types[kind];
            let counter =
                |field: &str, id: &str| number(&data[field][id]).map(|value| value as u64);
            std::array::from_fn(|i| {
                let id = i.to_string();
                Floor {
                    runs: counter("tier_completions", &id),
                    fastest: counter("fastest_time", &id).filter(|ms| *ms != 0),
                    fastest_s: counter("fastest_time_s_plus", &id).filter(|ms| *ms != 0),
                    score: counter("best_score", &id).filter(|score| *score != 0),
                }
            })
        });
        let stats = &member["player_stats"];
        let trees = ["mining", "foraging"]
            .map(|kind| super::trees::Tree::read(&member["skill_tree"], kind));
        let core = &member["mining_core"];
        let mut mining = [Rows::new(), Rows::new(), Rows::new(), Rows::new()];
        if let Some(level) = trees[0].level(true) {
            mining[0].push(("HotM".into(), level.to_string()));
        }
        if let Some(runs) = ["jade", "amethyst", "topaz", "sapphire", "amber"]
            .into_iter()
            .map(|id| number(&core["crystals"][format!("{id}_crystal")]["total_placed"]))
            .collect::<Option<Vec<_>>>()
            .and_then(|runs| runs.into_iter().reduce(f64::min))
        {
            mining[0].push(("Total Runs".into(), coins(runs)));
        }
        add(
            &mut mining[0],
            "Ores Mined",
            &stats["pets"]["milestone"]["ores_mined"],
            "",
        );
        add(&mut mining[0], "HotM Tokens", &core["tokens"], "");
        for name in ["Mithril", "Gemstone", "Glacite"] {
            let lower = name.to_ascii_lowercase();
            let current = compact(&core[format!("powder_{lower}")]);
            let total = compact(&core[format!("powder_{lower}_total")]);
            if let Some((current, total)) = current.zip(total) {
                mining[1].push((name.into(), format!("{current} / {total}")));
            }
        }
        for (name, crystal) in core["crystals"].as_object().into_iter().flatten() {
            if let Some(state) = crystal["state"].as_str() {
                mining[2].push((human(name.trim_end_matches("_crystal")), human(state)));
            }
        }
        let active_forge = &member["forge"]["forge_processes"]["forge_1"];
        for (slot, job) in active_forge.as_object().into_iter().flatten() {
            if let Some(name) = job["id"].as_str() {
                mining[3].push((format!("Slot {slot}"), human(name)));
            }
        }
        let mut fishing = [Rows::new(), Rows::new(), Rows::new()];
        let fish = &member["trophy_fish"];
        if let Some(last) = fish["last_caught"].as_str() {
            fishing[0].push(("Last Catch".into(), human(last)));
        }
        if let Some(rank) = fish["rewards"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .filter(|n| (1..=4).contains(n))
            .max()
        {
            fishing[0].push((
                "Trophy Rank".into(),
                ["Bronze", "Silver", "Gold", "Diamond"][rank as usize - 1].into(),
            ));
        }
        add(
            &mut fishing[0],
            "Sea Creatures Killed",
            &stats["pets"]["milestone"]["sea_creatures_killed"],
            "",
        );
        add(
            &mut fishing[0],
            "Festival Sharks Killed",
            &member["leveling"]["fishing_festival_sharks_killed"],
            "",
        );
        add(
            &mut fishing[0],
            "Treasures Caught",
            &member["player_data"]["fishing_treasure_caught"],
            "",
        );
        add(
            &mut fishing[1],
            "Items Fished",
            &stats["items_fished"]["total"],
            "",
        );
        add(&mut fishing[1], "Trophy Fish", &fish["total_caught"], "");
        add(
            &mut fishing[1],
            "Trophy Frogs",
            &stats["items_fished"]["trophy_frog"],
            "",
        );
        if let Some(sacks) = stats["items_fished"].as_object() {
            for (name, count) in sacks.iter().filter(|(name, _)| name.as_str() != "total") {
                add(&mut fishing[2], &human(name), count, "");
            }
        }
        let mut foraging = [Rows::new(), Rows::new()];
        if let Some(level) = trees[1].level(false) {
            foraging[0].push(("HotF".into(), level.to_string()));
        }
        let gifts = &member["foraging"]["tree_gifts"];
        for id in ["MANGROVE", "FIG", "HELIX"] {
            let name = human(id);
            if let Some((tier, milestones)) = number(&gifts["milestone_tier_claimed"][id])
                .zip(neu_reference()["foraging"][id.to_ascii_lowercase()].as_array())
            {
                foraging[0].push((
                    format!("{name} Gifts"),
                    format!("{tier}/{}", milestones.len()),
                ));
            }
            add(
                &mut foraging[0],
                &format!("Total {name} Gifts"),
                &gifts[id],
                "",
            );
        }
        let slot = member["skill_tree"]["selected_skill_tree_slot"]["foraging"]
            .as_u64()
            .unwrap_or(1)
            .clamp(1, 5)
            .to_string();
        for name in ["forest", "desert"] {
            let data = &member["foraging_core"]["whispers"][name];
            if let Some(total) = number(&data["total"]) {
                let spent = number(&data[&slot]["spent"]);
                let value = spent.map_or_else(
                    || format!("— / {}", coins(total)),
                    |spent| format!("{} / {}", coins((total - spent).max(0.0)), coins(total)),
                );
                foraging[0].push((format!("{} Whispers", human(name)), value));
            }
        }
        let bests = &member["foraging"]["starlyn"]["personal_bests"];
        for name in ["MANGROVE_LOG", "FIG_LOG", "HELIX_LOG", "agatha", "miria"] {
            add(
                &mut foraging[1],
                &human(name.trim_end_matches("_LOG")),
                &bests[name],
                "",
            );
        }
        let mut farming = [Rows::new(), Rows::new()];
        let garden = &member["garden_player_data"];
        let jacob = &member["jacobs_contest"];
        add(&mut farming[0], "Copper", &garden["copper"], "");
        if let Some(contests) = jacob["contests"].as_object() {
            farming[0].push(("Jacob's Contests".into(), contests.len().to_string()));
        }
        add(
            &mut farming[0],
            "Larva Consumed",
            &garden["larva_consumed"],
            "",
        );
        add(
            &mut farming[0],
            "Farming Level Cap",
            &jacob["perks"]["farming_level_cap"],
            "",
        );
        add(
            &mut farming[0],
            "Double Drops",
            &jacob["perks"]["double_drops"],
            "",
        );
        for (name, count) in member["jacobs_contest"]["medals_inv"]
            .as_object()
            .into_iter()
            .flatten()
        {
            add(
                &mut farming[1],
                &format!("{} Medals", human(name)),
                count,
                "",
            );
        }
        for (name, value) in member["jacobs_contest"]["personal_bests"]
            .as_object()
            .into_iter()
            .flatten()
        {
            add(
                &mut farming[1],
                &human(name.trim_start_matches("minecraft:")),
                value,
                "",
            );
        }
        let chips = [
            "cropshot",
            "evergreen",
            "hypercharge",
            "mechamind",
            "overdrive",
            "quickdraw",
            "rarefinder",
            "sowledge",
            "synthesis",
            "vermin_vaporizer",
        ]
        .into_iter()
        .filter_map(|name| {
            Some((
                name.to_owned(),
                member["player_data"]["garden_chips"][name].as_u64()?,
            ))
        })
        .collect();
        let cf = &member["events"]["easter"];
        let data = &neu_reference()["chocolate"];
        let mut chocolate = [Rows::new(), Rows::new()];
        for (label, key) in [
            ("Chocolate", "chocolate"),
            ("Total Chocolate", "total_chocolate"),
            ("Chocolate since Prestige", "chocolate_since_prestige"),
            ("Prestige Level", "chocolate_level"),
        ] {
            if let Some(value) = compact(&cf[key]) {
                chocolate[0].push((label.into(), value));
            }
        }
        if let Some(level) = cf["rabbit_barn_capacity_level"].as_u64() {
            chocolate[0].push((
                "Barn Capacity".into(),
                level.saturating_mul(2).saturating_add(18).to_string(),
            ));
        }
        if let Some((prestige, earned)) = cf["chocolate_level"]
            .as_u64()
            .zip(number(&cf["chocolate_since_prestige"]))
            && let Some(next) =
                number(&data["misc"]["chocolate_prestige"][prestige.saturating_add(1).to_string()])
        {
            chocolate[0].push((
                "Chocolate for next Prestige".into(),
                if earned >= next {
                    "Ready!".into()
                } else {
                    compact_number(next - earned)
                },
            ));
        }
        add(
            &mut chocolate[0],
            "Hitman Slots",
            &cf["rabbit_hitmen"]["rabbit_hitmen_slots"],
            "",
        );
        add(
            &mut chocolate[0],
            "Eggs Ready",
            &cf["rabbit_hitmen"]["missed_uncollected_eggs"],
            "",
        );
        add(
            &mut chocolate[0],
            "Chocobits Found",
            &cf["chocobits"]["total_found"],
            "",
        );
        add(
            &mut chocolate[1],
            "Time Tower Level",
            &cf["time_tower"]["level"],
            "",
        );
        add(
            &mut chocolate[1],
            "Time Tower Charges",
            &cf["time_tower"]["charges"],
            "",
        );
        add(
            &mut chocolate[1],
            "Rabbit Rarity",
            &cf["rabbit_rarity_upgrades"],
            "",
        );
        for (label, key) in [
            ("Multiplier", "chocolate_multiplier_upgrades"),
            ("Click Upgrade", "click_upgrades"),
            ("Refined Dark Cacao Truffles", "refined_dark_cacao_truffles"),
        ] {
            add(&mut chocolate[1], label, &cf[key], "");
        }
        let employees = data["employees"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|employee| {
                let id = employee["id"].as_str()?;
                let level = cf["employees"][id].as_u64()?;
                Some((id.into(), employee["name"].as_str()?.into(), level))
            })
            .collect();
        let mut rabbits = Vec::new();
        for rarity in [
            "COMMON",
            "UNCOMMON",
            "RARE",
            "EPIC",
            "LEGENDARY",
            "MYTHIC",
            "DIVINE",
        ] {
            let Some(ids) = data["rabbits"][rarity].as_array() else {
                continue;
            };
            let Some(found) = cf["rabbits"].as_object() else {
                break;
            };
            let counts: Vec<_> = ids
                .iter()
                .filter_map(|id| {
                    let id = id.as_str().or_else(|| id["id"].as_str())?;
                    found.get(id)?.as_u64().filter(|&count| count > 0)
                })
                .collect();
            rabbits.push((
                human(rarity),
                format!(
                    "{}/{} · {} total",
                    counts.len(),
                    ids.len(),
                    counts.iter().sum::<u64>()
                ),
            ));
        }
        let factions = ["city", "mountain", "country", "beach"]
            .into_iter()
            .filter_map(|id| {
                let entries = data["factions"].get(id)?;
                let owned = cf["rabbits"].as_object()?;
                let level = (cf["rabbits"]["selected_faction"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(id)))
                .then(|| cf["rabbits"]["faction_level"].as_u64())
                .flatten();
                let rabbits = ["LEGENDARY", "EPIC", "RARE", "UNCOMMON", "COMMON"].map(|rarity| {
                    entries[rarity]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|id| {
                            let id = id.as_str()?;
                            let count = owned
                                .get(id)
                                .and_then(Value::as_u64)
                                .filter(|&count| count > 0);
                            let texture = count.and_then(|_| data["faction_textures"][id].as_str());
                            Some(Rabbit {
                                name: human(id),
                                count,
                                texture,
                            })
                        })
                        .collect()
                });
                Some(Faction {
                    name: human(id),
                    level,
                    rabbits,
                })
            })
            .collect();
        let mut rift = Rows::new();
        let rift_data = &member["rift"];
        add(&mut rift, "Motes", &member["currencies"]["motes_purse"], "");
        add(
            &mut rift,
            "Lifetime Motes",
            &stats["rift"]["lifetime_motes_earned"],
            "",
        );
        add(&mut rift, "Visits", &stats["rift"]["visits"], "");
        if let Some(seconds) = rift_data["village_plaza"]["lonely"]["seconds_sitting"].as_u64() {
            rift.push((
                "Time sitting with Ävaeìkx".into(),
                format!("{}m {}s", seconds / 60, seconds % 60),
            ));
        }
        if let Some(souls) = rift_data["enigma"]["found_souls"].as_array() {
            rift.push(("Enigma Souls".into(), format!("{}/52", souls.len())));
        }
        for (name, found, entries) in [
            (
                "Found Cats",
                &rift_data["dead_cats"]["found_cats"],
                &neu_reference()["rift"]["montezuma"],
            ),
            (
                "Unlocked Eyes",
                &rift_data["wither_cage"]["killed_eyes"],
                &neu_reference()["rift"]["eyes"],
            ),
        ] {
            if let Some((found, all)) = found.as_array().zip(entries.as_array()) {
                rift.push((name.into(), format!("{}/{}", found.len(), all.len())));
            }
        }
        add(
            &mut rift,
            "Grubber Stacks",
            &rift_data["castle"]["grubber_stacks"],
            "/5",
        );
        let earned = rift_data["gallery"]["secured_trophies"].as_array();
        let timecharms = neu_reference()["rift"]["trophies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|trophy| {
                let id = trophy["id"].as_str()?;
                let name = trophy["name"].as_str()?.to_owned();
                let earned = earned?
                    .iter()
                    .find(|trophy| trophy["type"].as_str() == Some(id));
                let detail = earned.map(|entry| {
                    let date = entry["timestamp"]
                        .as_u64()
                        .and_then(crate::chat_timestamp::profile_date)
                        .unwrap_or_default();
                    entry["visits"]
                        .as_u64()
                        .map_or(date.clone(), |visits| format!("{date} · {visits} visits"))
                });
                Some((id.to_owned(), name, detail))
            })
            .collect();
        let loadouts = std::array::from_fn(|i| {
            let id = (i + 1).to_string();
            let value = member["loadout"]["loadouts"]
                .get(&id)
                .filter(|value| value.is_object())?;
            let mut details = Vec::new();
            for (name, key) in [
                ("Armor Set", "armor_set_id"),
                ("Equipment Set", "equipment_set_id"),
                ("HotM Preset", "mining_core_selected_slot"),
                ("HotF Preset", "foraging_core_selected_slot"),
                ("Tuning Points", "tuning_points_slot"),
            ] {
                add(&mut details, name, &value[key], "");
            }
            for (label, key) in [("Power", "power_stone"), ("Favored Bait", "favoredBait")] {
                if let Some(value) = value[key].as_str() {
                    details.push((label.into(), human(value)));
                }
            }
            Some(Loadout {
                name: value["name"]
                    .as_str()
                    .map(|name| super::clean(name, 70))
                    .unwrap_or_else(|| format!("Loadout {id}")),
                armor: value["armor_set_id"]
                    .as_u64()
                    .and_then(|id| usize::try_from(id).ok()),
                equipment: value["equipment_set_id"]
                    .as_u64()
                    .and_then(|id| usize::try_from(id).ok()),
                details,
            })
        });
        Self {
            trees,
            dungeon_info,
            dungeon_levels,
            runs,
            mining,
            glacite: Glacite::read(&member["glacite_player_data"]),
            fishing,
            trophies: [
                trophies(fish),
                frogs(&member["leveling"]["completed_tasks"]),
            ],
            foraging,
            farming,
            chips,
            chocolate,
            employees,
            rabbits,
            factions,
            rift,
            timecharms,
            loadouts,
        }
    }

    pub(super) fn pages(&self, tab: usize) -> usize {
        match tab {
            6 | 11 => 2,
            _ => 1,
        }
    }

    pub(super) fn has_glacite(&self) -> bool {
        self.glacite.is_some()
    }
}

pub(super) fn draw_glacite(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    profile: &super::Profile,
    mouse: [f32; 2],
    tooltip: &mut Vec<Text>,
) {
    let Some(data) = &profile.panels.glacite else {
        return;
    };
    let height = rows(
        draw,
        [58.0, 44.0, 227.0],
        "Info",
        &data.info,
        mouse,
        tooltip,
    );
    rows(
        draw,
        [292.0, 44.0, 232.0],
        "Corpses Looted",
        &data.corpses,
        mouse,
        tooltip,
    );
    let y = 50.0 + height;
    title(draw, [58.0, y, 227.0, 79.0], "Fossils", None);
    for (i, (id, fossil)) in neu_reference()["mining"]["fossils"]
        .as_object()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let rect = [
            124.0 + (i % 4) as f32 * 24.0,
            y + 24.0 + (i / 4) as f32 * 24.0,
            24.0,
            24.0,
        ];
        let donated = data
            .fossils
            .iter()
            .any(|name| name == id.trim_end_matches("_FOSSIL"));
        let model = if donated {
            crate::detexturify::catalog_model(id).unwrap_or("minecraft:bone")
        } else {
            "minecraft:gray_dye"
        };
        sprite(draw, "inventory/singular", rect, None, 24);
        super::icon(host, draw, model, [rect[0] + 4.0, rect[1] + 4.0], 16.0);
        if contains(rect, mouse) {
            *tooltip = vec![
                Text::literal(fossil["name"].as_str().unwrap_or(id)),
                Text::literal(if donated {
                    "Donated: Yes"
                } else {
                    "Donated: No"
                }),
            ];
            if let Some(pet) = fossil["pet"].as_str() {
                tooltip.push(Text::literal(format!("Pet: {}", human(pet))));
            }
        }
    }
}

pub(super) fn mining_gear(inventories: &[super::Inventory]) -> [Vec<(usize, usize)>; 3] {
    let groups = [
        &["armor"][..],
        &["necklaces", "cloaks", "belts", "gloves"][..],
        &["pickaxes", "chisels", "suspicious_scrap"][..],
    ];
    let gear = &neu_reference()["mining"]["gear"];
    groups.map(|categories| {
        let ids: std::collections::HashSet<_> = categories
            .iter()
            .flat_map(|&kind| {
                gear[kind]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
            })
            .collect();
        let mut shown = std::collections::HashSet::new();
        inventories
            .iter()
            .enumerate()
            .flat_map(|(page, inventory)| {
                inventory
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(move |(slot, item)| Some((page, slot, item.as_ref()?)))
            })
            .filter_map(|(page, slot, item)| {
                (ids.contains(item.id.as_str()) && shown.insert(item.id.as_str()))
                    .then_some((page, slot))
            })
            .take(24)
            .collect()
    })
}

pub(super) fn draw_mining_gear(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    profile: &super::Profile,
    mouse: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
    tooltip: &mut Vec<Text>,
    enchant_colors: bool,
) {
    for (i, (label, items)) in ["Armor", "Equipment", "Tools"]
        .into_iter()
        .zip(&profile.mining_gear)
        .enumerate()
    {
        let x = 25.0 + i as f32 * 177.0;
        title(
            draw,
            [
                x,
                44.0,
                171.0,
                31.0 + items.len().div_ceil(6).max(1) as f32 * 24.0,
            ],
            label,
            None,
        );
        if items.is_empty() {
            centered(draw, "No public items", x + 85.0, 71.0, MUTED);
        }
        for (i, &(page, slot)) in items.iter().enumerate() {
            let Some(item) = &profile.inventories[page].items[slot] else {
                continue;
            };
            let rect = [
                x + 13.0 + (i % 6) as f32 * 24.0,
                68.0 + (i / 6) as f32 * 24.0,
                24.0,
                24.0,
            ];
            sprite(draw, "inventory/singular", rect, None, 24);
            super::draw_inventory_item(host, draw, item, [rect[0] + 3.0, rect[1] + 3.0], heads);
            if contains(rect, mouse) {
                *tooltip = super::public_item_tooltip(host, draw, item, enchant_colors);
            }
        }
    }
}

pub(super) fn draw_loadouts(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    profile: &super::Profile,
    selected: usize,
    mouse: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
    buttons: &mut Vec<([f32; 4], Action)>,
    tooltip: &mut Vec<Text>,
    enchant_colors: bool,
) {
    let data = &profile.panels;
    title(draw, [14.0, 40.0, 92.0, 256.0], "Loadouts", None);
    for (i, loadout) in data.loadouts.iter().enumerate() {
        let x = 25.0 + (i % 3) as f32 * 24.0;
        let y = 66.0 + (i / 3) as f32 * 24.0;
        let rect = [x, y, 22.0, 22.0];
        super::sprite_tinted(
            draw,
            "inventory/singular",
            rect,
            None,
            if i == selected { 0xff55ff55 } else { u32::MAX },
        );
        let gear = loadout.as_ref().and_then(|loadout| {
            loadout
                .armor
                .and_then(|id| gear_piece(profile, "Wardrobe", id, 0))
                .or_else(|| {
                    loadout
                        .equipment
                        .and_then(|id| gear_piece(profile, "Equipment Sets", id, 0))
                })
        });
        if let Some(item) = gear {
            super::draw_inventory_item(host, draw, item, [x + 3.0, y + 3.0], heads);
        } else {
            let id = match loadout {
                None => "minecraft:red_dye",
                Some(loadout) if loadout.details.is_empty() => "minecraft:gray_dye",
                Some(_) => "minecraft:green_dye",
            };
            super::icon(host, draw, id, [x + 3.0, y + 3.0], 16.0);
        }
        if contains(rect, mouse) {
            *tooltip = vec![Text::literal(loadout.as_ref().map_or_else(
                || format!("Template {} (Locked)", i + 1),
                |loadout| loadout.name.clone(),
            ))];
            if let Some(loadout) = loadout {
                tooltip.extend(
                    loadout
                        .details
                        .iter()
                        .map(|(name, value)| Text::literal(format!("{name}: {value}"))),
                );
            }
        }
        buttons.push((rect, Action::Loadout(i)));
    }
    let Some(loadout) = data.loadouts.get(selected).and_then(Option::as_ref) else {
        return;
    };
    title(draw, [123.0, 40.0, 150.0, 136.0], "Equipment", None);
    for (i, (category, id)) in [
        ("Wardrobe", loadout.armor),
        ("Equipment Sets", loadout.equipment),
    ]
    .into_iter()
    .enumerate()
    {
        for row in 0..4 {
            let rect = [
                173.0 + i as f32 * 24.0,
                65.0 + row as f32 * 24.0,
                24.0,
                24.0,
            ];
            sprite(draw, "inventory/singular", rect, None, 24);
            if let Some(item) = id.and_then(|id| gear_piece(profile, category, id, row)) {
                super::draw_inventory_item(host, draw, item, [rect[0] + 3.0, rect[1] + 3.0], heads);
                if contains(rect, mouse) {
                    *tooltip = super::public_item_tooltip(host, draw, item, enchant_colors);
                }
            }
        }
    }
    rows(
        draw,
        [280.0, 40.0, 273.0],
        &loadout.name,
        &loadout.details,
        mouse,
        tooltip,
    );
}

fn gear_piece<'a>(
    profile: &'a super::Profile,
    category: &str,
    id: usize,
    row: usize,
) -> Option<&'a crate::public_item_data::Item> {
    let page = profile.inventories.iter().find(|page| {
        page.category == category
            && page
                .first_set
                .is_some_and(|first| (first..first + 9).contains(&id))
    })?;
    page.items.get(row * 9 + id - page.first_set?)?.as_ref()
}

pub(super) fn draw_collections(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    entries: &[(String, String)],
    section: &str,
    mouse: [f32; 2],
    tooltip: &mut Vec<Text>,
) {
    centered(draw, section, 291.0, 40.0, TEXT);
    for (i, (name, value)) in entries.iter().enumerate() {
        let x = if i % 2 == 0 { 53.0 } else { 295.0 };
        let y = 58.0 + (i / 2) as f32 * 25.0;
        let key = name.to_ascii_uppercase().replace(' ', "_");
        let id = crate::detexturify::catalog_model(&key).unwrap_or("minecraft:paper");
        super::icon(host, draw, id, [x, y + 2.0], 16.0);
        let (amount, progress) = value.split_once(" · ").unwrap_or((value, ""));
        let label = if section == "Minions" {
            name.clone()
        } else {
            format!("{name}: {amount}")
        };
        draw.text(&elide(draw, &label, 203.0), [x + 22.0, y], MUTED, false);
        if progress.is_empty() && section == "Minions" {
            draw.text(amount, [x + 22.0, y + 11.0], MUTED, false);
        } else if !progress.is_empty() {
            let maxed = progress == "Maxed";
            let fraction = if maxed {
                1.0
            } else {
                progress
                    .split_once('%')
                    .and_then(|(num, _)| num.parse::<f32>().ok())
                    .unwrap_or_default()
                    / 100.0
            };
            progress_bar(draw, [x + 22.0, y + 13.0], 91.0, fraction, maxed);
            draw.text(
                progress,
                [x + 118.0, y + 11.0],
                if maxed { 0xff00aa00 } else { MUTED },
                false,
            );
        }
        if contains([x, y, 228.0, 21.0], mouse) {
            *tooltip = vec![item_text(host, &format!("§l{name}")), Text::literal(amount)];
            if !progress.is_empty() {
                tooltip.push(Text::literal(progress));
            }
        }
    }
}

pub(super) fn progress_bar(
    draw: &mut dyn DrawContext,
    [x, y]: [f32; 2],
    width: f32,
    fraction: f32,
    maxed: bool,
) {
    let rect = [x, y, width, 5.0];
    sprite(draw, "progressbar/background", rect, None, 5);
    let filled = (width * fraction.clamp(0.0, 1.0)).round();
    if filled >= 1.0 && draw.push_clip([x, y, filled, 5.0]).is_ok() {
        sprite(
            draw,
            if maxed {
                "progressbar/foreground_maxed"
            } else {
                "progressbar/foreground"
            },
            rect,
            None,
            5,
        );
        let _ = draw.pop_clip();
    }
}

fn title(draw: &mut dyn DrawContext, rect: [f32; 4], title: &str, icon: Option<&str>) {
    let [x, y, w, _] = rect;
    slice(draw, "box/rounded_box_thin", rect);
    slice(draw, "box/title", [x, y, w, 20.0]);
    centered(draw, title, x + w / 2.0, y + 6.0, TEXT);
    if let Some(icon) = icon {
        sprite(draw, icon, [x + 6.0, y + 5.0, 10.0, 10.0], None, 10);
    }
}

fn rows(
    draw: &mut dyn DrawContext,
    [x, y, w]: [f32; 3],
    name: &str,
    rows: &Rows,
    mouse: [f32; 2],
    tooltip: &mut Vec<Text>,
) -> f32 {
    let visible = rows.len().min(20);
    let height = 28.0 + visible.max(1) as f32 * 12.0;
    title(
        draw,
        [x, y, w, height],
        name,
        (name == "Information").then_some("icon/item/clipboard"),
    );
    if rows.is_empty() {
        centered(draw, "No public data", x + w / 2.0, y + 25.0, MUTED);
    }
    for (i, (name, value)) in rows.iter().take(visible).enumerate() {
        let line = format!("{name}: {value}");
        let row_y = y + 25.0 + i as f32 * 12.0;
        draw.text(
            &elide(draw, &line, w - 20.0),
            [x + 10.0, row_y],
            MUTED,
            false,
        );
        if contains([x + 7.0, row_y - 1.0, w - 14.0, 11.0], mouse) {
            *tooltip = vec![Text::literal(line)];
        }
    }
    height
}

fn dungeon(draw: &mut dyn DrawContext, data: &Panels, mouse: [f32; 2], tooltip: &mut Vec<Text>) {
    rows(
        draw,
        [48.0, 44.0, 136.0],
        "Dungeon Info",
        &data.dungeon_info,
        mouse,
        tooltip,
    );
    title(draw, [190.0, 44.0, 130.0, 174.0], "Dungeon Levels", None);
    for (i, (class, xp, selected)) in data.dungeon_levels.iter().enumerate() {
        let (level, progress) = catacombs_level(*xp);
        let at = [201.0, 69.0 + i as f32 * 23.0];
        draw.text(
            &format!("{class}: {level}"),
            at,
            if *selected { 0xff00aa00 } else { MUTED },
            false,
        );
        progress_bar(
            draw,
            [at[0], at[1] + 11.0],
            108.0,
            progress as f32,
            level >= 50,
        );
        if contains([at[0], at[1], 108.0, 18.0], mouse) {
            *tooltip = vec![
                Text::literal(class),
                Text::literal(format!("Total XP: {}", coins(*xp as f64))),
                Text::literal(format!("Progress: {:.2}%", progress * 100.0)),
            ];
        }
    }
    title(draw, [326.0, 44.0, 208.0, 171.0], "Dungeon Runs", None);
    let columns = [443.0, 500.0];
    for (x, label) in columns.into_iter().zip(["Cata", "Master"]) {
        centered(draw, label, x, 70.0, MUTED);
    }
    for (i, boss) in [
        "Entrance", "Bonzo", "Scarf", "Prof.", "Thorn", "Livid", "Sadan", "Necron", "Total",
    ]
    .into_iter()
    .enumerate()
    {
        let y = 85.0 + i as f32 * 14.0;
        draw.text(boss, [341.0, y], MUTED, false);
        for (mode, x) in columns.into_iter().enumerate() {
            let floor = data.runs[mode].get(i).filter(|_| mode == 0 || i > 0);
            let count = floor.and_then(|floor| floor.runs).or_else(|| {
                (i == 8)
                    .then(|| {
                        data.runs[mode]
                            .iter()
                            .filter_map(|floor| floor.runs)
                            .reduce(|a, b| a + b)
                    })
                    .flatten()
            });
            centered(
                draw,
                &count.map_or_else(|| "—".into(), |count| coins(count as f64)),
                x,
                y,
                MUTED,
            );
            if let Some(floor) = floor
                && contains([x - 24.0, y - 2.0, 48.0, 14.0], mouse)
            {
                *tooltip = vec![
                    Text::literal(format!(
                        "Completions: {}",
                        count.map_or_else(|| "N/A".into(), |count| count.to_string())
                    )),
                    Text::literal(format!(
                        "Fastest Time: {}",
                        floor.fastest.map_or_else(|| "N/A".into(), duration)
                    )),
                    Text::literal(format!(
                        "Fastest S+: {}",
                        floor.fastest_s.map_or_else(|| "N/A".into(), duration)
                    )),
                    Text::literal(format!(
                        "Best Score: {}",
                        floor
                            .score
                            .map_or_else(|| "N/A".into(), |score| score.to_string())
                    )),
                ];
            }
        }
    }
}

pub(super) fn draw(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    data: &Panels,
    tab: usize,
    page: usize,
    mouse: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
    buttons: &mut Vec<([f32; 4], Action)>,
    tooltip: &mut Vec<Text>,
) {
    match tab {
        1 => dungeon(draw, data, mouse, tooltip),
        5 => {
            let left = rows(
                draw,
                [48.0, 44.0, 237.0],
                "Information",
                &data.mining[0],
                mouse,
                tooltip,
            );
            rows(
                draw,
                [48.0, 50.0 + left, 237.0],
                "Powder",
                &data.mining[1],
                mouse,
                tooltip,
            );
            let right = rows(
                draw,
                [291.0, 44.0, 240.0],
                "Crystals",
                &data.mining[2],
                mouse,
                tooltip,
            );
            rows(
                draw,
                [291.0, 50.0 + right, 240.0],
                "Forge",
                &data.mining[3],
                mouse,
                tooltip,
            );
        }
        6 => {
            let info = rows(
                draw,
                [22.0, 38.0, 215.0],
                "Information",
                &data.fishing[0],
                mouse,
                tooltip,
            );
            let stats = rows(
                draw,
                [22.0, 43.0 + info, 215.0],
                "Stats",
                &data.fishing[1],
                mouse,
                tooltip,
            );
            rows(
                draw,
                [22.0, 48.0 + info + stats, 215.0],
                "Catch Breakdown",
                &data.fishing[2],
                mouse,
                tooltip,
            );
            title(draw, [245.0, 38.0, 315.0, 288.0], "Trophies", None);
            for (i, label) in ["Trophy Fish", "Trophy Frog"].into_iter().enumerate() {
                let rect = [258.0 + i as f32 * 145.0, 63.0, 140.0, 16.0];
                button(draw, rect, label, mouse);
                if i == page {
                    draw.fill(
                        [rect[0] + 4.0, rect[1] + 14.0, rect[2] - 8.0, 1.0],
                        0xffcba5ee,
                    );
                }
                buttons.push((rect, Action::SelectPage(i)));
            }
            let trophies = &data.trophies[page.min(1)];
            if trophies.is_empty() {
                centered(draw, "No public trophies", 402.0, 100.0, MUTED);
            }
            for (i, trophy) in trophies.iter().take(18).enumerate() {
                let y = 86.0 + i as f32 * 12.0;
                draw.text(&elide(draw, &trophy.name, 137.0), [257.0, y], MUTED, false);
                for (j, (amount, color)) in trophy
                    .rarity
                    .into_iter()
                    .zip([0xffc68642, 0xffaaaaaa, 0xffffaa00, 0xff55ffff])
                    .enumerate()
                {
                    let label = match amount {
                        Some(1) if trophy.tasks => "✓".into(),
                        Some(0) if trophy.tasks => "—".into(),
                        Some(n) => n.to_string(),
                        None => "—".into(),
                    };
                    centered(draw, &label, 414.0 + j as f32 * 36.0, y, color);
                }
                if contains([255.0, y - 1.0, 295.0, 11.0], mouse) {
                    *tooltip = vec![Text::literal(&trophy.name)];
                    if let Some(total) = trophy.total {
                        tooltip.push(Text::literal(format!("Total: {total}")));
                    }
                    for (rarity, amount) in ["Bronze", "Silver", "Gold", "Diamond"]
                        .into_iter()
                        .zip(trophy.rarity)
                    {
                        if let Some(amount) = amount {
                            let status = if trophy.tasks {
                                if amount == 1 {
                                    "Caught".into()
                                } else {
                                    "Not caught".into()
                                }
                            } else {
                                amount.to_string()
                            };
                            tooltip.push(Text::literal(format!("{rarity}: {status}")));
                        }
                    }
                }
            }
        }
        7 => {
            rows(
                draw,
                [54.0, 44.0, 228.0],
                "Information",
                &data.foraging[0],
                mouse,
                tooltip,
            );
            rows(
                draw,
                [289.0, 44.0, 239.0],
                "Personal Bests",
                &data.foraging[1],
                mouse,
                tooltip,
            );
        }
        9 => {
            let info = rows(
                draw,
                [28.0, 44.0, 245.0],
                "Information",
                &data.farming[0],
                mouse,
                tooltip,
            );
            let top = 50.0 + info;
            title(draw, [28.0, top, 245.0, 151.0], "Chips", None);
            if data.chips.is_empty() {
                centered(draw, "No public chip data", 150.0, top + 32.0, MUTED);
            }
            for (i, (name, level)) in data.chips.iter().enumerate() {
                let rect = [
                    126.0 + (i / 5) as f32 * 24.0,
                    top + 24.0 + (i % 5) as f32 * 24.0,
                    24.0,
                    24.0,
                ];
                sprite(draw, "inventory/singular", rect, None, 24);
                let key = format!("{}_GARDEN_CHIP", name.to_ascii_uppercase());
                let model =
                    crate::detexturify::catalog_model(&key).unwrap_or("minecraft:iron_nugget");
                super::icon(host, draw, model, [rect[0] + 4.0, rect[1] + 4.0], 16.0);
                let label = level.to_string();
                draw.text(
                    &label,
                    [rect[0] + 22.0 - draw.text_width(&label), rect[1] + 14.0],
                    TEXT,
                    true,
                );
                if contains(rect, mouse) {
                    *tooltip = vec![
                        Text::literal(human(name)),
                        Text::literal(format!("Level: {level}")),
                    ];
                }
            }
            rows(
                draw,
                [280.0, 44.0, 275.0],
                "Contests",
                &data.farming[1],
                mouse,
                tooltip,
            );
        }
        11 if page == 1 => {
            if data.factions.is_empty() {
                centered(draw, "No public faction data", 291.0, 110.0, MUTED);
            }
            for (i, faction) in data.factions.iter().enumerate() {
                let x = 56.0 + (i % 2) as f32 * 240.0;
                let y = 33.0 + (i / 2) as f32 * 153.0;
                let label = faction.level.map_or_else(
                    || faction.name.clone(),
                    |level| format!("{} ({level})", faction.name),
                );
                title(draw, [x, y, 229.0, 145.0], &label, None);
                for (j, rabbits) in faction.rabbits.iter().enumerate() {
                    let color = [0xffffaa00, 0xffaa00aa, 0xff5555ff, 0xff55ff55, TEXT][j];
                    let left = x + (229.0 - rabbits.len() as f32 * 22.0) / 2.0;
                    for (k, rabbit) in rabbits.iter().enumerate() {
                        let rect = [
                            left + k as f32 * 22.0,
                            y + 23.0 + j as f32 * 23.0,
                            22.0,
                            22.0,
                        ];
                        super::sprite_tinted(draw, "inventory/singular", rect, None, color);
                        reference_icon(
                            host,
                            draw,
                            heads,
                            rabbit.texture,
                            if rabbit.count.is_some() {
                                "minecraft:player_head"
                            } else {
                                "minecraft:gray_dye"
                            },
                            [rect[0] + 3.0, rect[1] + 3.0],
                            16.0,
                        );
                        if contains(rect, mouse) {
                            *tooltip = vec![
                                Text::literal(&rabbit.name),
                                Text::literal(rabbit.count.map_or_else(
                                    || "Not found".into(),
                                    |count| format!("Total Found: {count}"),
                                )),
                            ];
                        }
                    }
                }
            }
        }
        11 => {
            title(draw, [18.0, 44.0, 170.0, 104.0], "Employees", None);
            for (i, (id, name, level)) in data.employees.iter().enumerate() {
                let x = 26.0 + (i % 4) as f32 * 39.0;
                let y = 70.0 + (i / 4) as f32 * 23.0;
                reference_icon(
                    host,
                    draw,
                    heads,
                    neu_reference()["chocolate"]["textures"][id].as_str(),
                    "minecraft:gray_dye",
                    [x, y],
                    16.0,
                );
                draw.text(&level.to_string(), [x + 16.0, y + 5.0], MUTED, false);
                if contains([x, y, 35.0, 19.0], mouse) {
                    *tooltip = vec![
                        item_text(host, &format!("§6{name}")),
                        Text::literal(format!("Level: {level}")),
                    ];
                }
            }
            rows(
                draw,
                [18.0, 154.0, 170.0],
                "Upgrades",
                &data.chocolate[1],
                mouse,
                tooltip,
            );
            rows(
                draw,
                [194.0, 44.0, 209.0],
                "Information",
                &data.chocolate[0],
                mouse,
                tooltip,
            );
            rows(
                draw,
                [409.0, 44.0, 155.0],
                "Rarities",
                &data.rabbits,
                mouse,
                tooltip,
            );
        }
        12 => {
            rows(
                draw,
                [48.0, 44.0, 232.0],
                "Information",
                &data.rift,
                mouse,
                tooltip,
            );
            title(draw, [286.0, 44.0, 246.0, 83.0], "Timecharms", None);
            for (i, (id, name, detail)) in data.timecharms.iter().enumerate() {
                let rect = [312.0 + i as f32 * 24.0, 79.0, 24.0, 24.0];
                sprite(draw, "inventory/singular", rect, None, 24);
                let key = format!("RIFT_TROPHY_{}", id.to_ascii_uppercase());
                let model =
                    crate::detexturify::catalog_model(&key).unwrap_or("minecraft:nether_star");
                let texture = crate::detexturify::head_texture(&key)
                    .and_then(crate::public_item_data::texture_hash);
                reference_icon(
                    host,
                    draw,
                    heads,
                    texture.as_deref().filter(|_| detail.is_some()),
                    if detail.is_some() {
                        model
                    } else {
                        "minecraft:gray_dye"
                    },
                    [rect[0] + 4.0, rect[1] + 4.0],
                    16.0,
                );
                if contains(rect, mouse) {
                    *tooltip = vec![Text::literal(name)];
                    tooltip.push(Text::literal(detail.as_deref().unwrap_or("Not secured")));
                }
            }
        }
        _ => {}
    }
}
