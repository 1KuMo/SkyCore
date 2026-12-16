//! Skyblocker networth-calculator 1.0.5 application values, not raw upgrade costs.
use crate::economy::{Market, api_id_json};
use serde_json::Value;

#[derive(Default, Debug)]
pub struct Estimate {
    pub total: f64,
    pub parts: Vec<(String, f64)>,
    pub missing: Vec<String>,
}
impl Estimate {
    fn add(&mut self, m: &Market, id: &str, count: f64, weight: f64) {
        if count <= 0.0 {
            return;
        }
        if let Some(price) = m.replacement(id) {
            let value = price * count * weight;
            self.total += value;
            self.parts.push((id.into(), value));
            if m.replacement_stale(id) {
                self.missing.push(format!("{id}: stale"));
            }
        } else {
            self.missing.push(id.into());
        }
    }
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64()
        .filter(|n| n.is_finite() && *n > 0.0)
        .unwrap_or(0.0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

pub fn estimate(m: &Market, data: &Value, count: u32) -> Estimate {
    let raw = s(data, "id");
    if raw == "PET" {
        return pet(m, data);
    }
    let Some(mut id) = api_id_json(data) else {
        return Estimate::default();
    };
    if raw == "NEW_YEAR_CAKE" && data["new_years_cake"].is_number() {
        id = format!("{raw}_{}", data["new_years_cake"]);
    }
    if matches!(
        raw,
        "PARTY_HAT_CRAB" | "PARTY_HAT_CRAB_ANIMATED" | "BALLOON_HAT_2024"
    ) && !s(data, "party_hat_color").is_empty()
    {
        id = format!("{raw}_{}", s(data, "party_hat_color").to_uppercase());
    }
    if data["is_shiny"].as_bool().unwrap_or(false) || data["is_shiny"].as_i64() == Some(1) {
        id = format!("SHINY_{id}");
    }
    let mut e = Estimate::default();
    e.add(m, &id, f64::from(count.max(1)), 1.0);
    if e.total == 0.0 && n(data, "price") > 0.0 {
        e.total = n(data, "price") * 0.85;
        e.missing.clear();
    }
    if raw == "PICKONIMBUS" && data["pickonimbus_durability"].is_number() {
        e.total *= n(data, "pickonimbus_durability") / 2000.0;
    }
    if matches!(raw, "MIDAS_STAFF" | "MIDAS_SWORD") && data.get("winning_bid").is_some() {
        let maximum = if raw == "MIDAS_SWORD" {
            50_000_000.0
        } else {
            100_000_000.0
        };
        if n(data, "winning_bid") >= maximum {
            e = Estimate::default();
            e.add(
                m,
                if raw == "MIDAS_SWORD" {
                    "MIDAS_SWORD_50M"
                } else {
                    "MIDAS_STAFF_100M"
                },
                1.0,
                1.0,
            );
        } else {
            e.total = n(data, "winning_bid");
        }
    }
    let enchantments = data["enchantments"].as_object();
    if raw == "ENCHANTED_BOOK" {
        e = Estimate::default();
        if let Some(enchantments) = enchantments {
            for (name, level) in enchantments {
                if let Some(level) = level.as_u64() {
                    e.add(
                        m,
                        &format!("ENCHANTMENT_{}_{}", name.to_uppercase(), level),
                        1.0,
                        if enchantments.len() > 1 { 0.85 } else { 1.0 },
                    );
                }
            }
        }
        return e;
    }
    if let Some(enchantments) = enchantments {
        for (name, level) in enchantments {
            let name = name.to_uppercase();
            let mut level = level.as_u64().unwrap_or(0).min(255);
            if (matches!(raw, "BONE_BOOMERANG" | "DEATH_BOW")
                && matches!(name.as_str(), "OVERLOAD" | "POWER" | "ULTIMATE_SOUL_EATER"))
                || (raw.contains("GARDENING") && name == "REPLENISH")
                || (name == "SCAVENGER" && level == 5)
            {
                continue;
            }
            if matches!(
                name.as_str(),
                "EXPERTISE" | "COMPACT" | "CULTIVATING" | "CHAMPION" | "HECATOMB" | "TOXOPHILITE"
            ) {
                level = 1;
            }
            if name == "EFFICIENCY"
                && level > 5
                && !matches!(raw, "PROMISING_SPADE" | "STONK_PICKAXE")
            {
                e.add(m, "SIL_EX", (level - 5) as f64, 0.75);
            }
            if name == "SCAVENGER" && level == 6 {
                e.add(m, "GOLDEN_BOUNTY", 1.0, 0.75);
            }
            let weight = match name.as_str() {
                "COUNTER_STRIKE" => 0.2,
                "BIG_BRAIN" | "ULTIMATE_INFERNO" | "OVERLOAD" | "ULTIMATE_SOUL_EATER" => 0.35,
                "ULTIMATE_FATAL_TEMPO" => 0.65,
                _ => 0.85,
            };
            let id = format!("ENCHANTMENT_{name}_{level}");
            if name.starts_with("ULTIMATE") {
                let direct = m.replacement(&id);
                let combined = m
                    .replacement(&format!("ENCHANTMENT_{name}_1"))
                    .map(|p| p * 2.0_f64.powi(level.saturating_sub(1).min(31) as i32));
                if combined.is_some_and(|p| p > direct.unwrap_or(0.0)) {
                    let value = combined.unwrap() * weight;
                    e.total += value;
                    e.parts.push((id, value));
                    continue;
                }
            }
            e.add(m, &id, 1.0, weight);
        }
    }
    for (field, id, weight) in [
        ("sack_pss", "POCKET_SACK_IN_A_SACK", 0.7),
        ("wood_singularity_count", "WOOD_SINGULARITY", 0.5),
        ("jalapeno_count", "JALAPENO_BOOK", 0.8),
        ("tuned_transmission", "TRANSMISSION_TUNER", 0.7),
        ("mana_disintegrator_count", "MANA_DISINTEGRATOR", 0.8),
        ("art_of_war_count", "THE_ART_OF_WAR", 0.6),
        ("artOfPeaceApplied", "THE_ART_OF_PEACE", 0.8),
        ("farming_for_dummies_count", "FARMING_FOR_DUMMIES", 0.5),
        ("polarvoid", "POLARVOID_BOOK", 1.0),
        ("divan_powder_coating", "DIVAN_POWDER_COATING", 0.8),
    ] {
        e.add(m, id, n(data, field), weight);
    }
    let potatoes = n(data, "hot_potato_count");
    e.add(m, "HOT_POTATO_BOOK", potatoes.min(10.0), 1.0);
    e.add(m, "FUMING_POTATO_BOOK", (potatoes - 10.0).max(0.0), 0.6);
    if data.get("item_tier").is_none() {
        e.add(m, "RECOMBOBULATOR_3000", n(data, "rarity_upgrades"), 0.8);
    }
    if raw == "PULSE_RING" {
        e.add(
            m,
            "THUNDER_IN_A_BOTTLE",
            (n(data, "thunder_charge") / 50000.0).floor(),
            0.8,
        );
    }
    if data.get("ethermerge").is_some() {
        e.add(m, "ETHERWARP_CONDUIT", 1.0, 1.0);
    }
    if !raw.contains("RUNE") {
        if let Some((kind, level)) = data["runes"].as_object().and_then(|o| o.iter().next()) {
            let id = format!(
                "{}_RUNE_{}",
                kind.to_uppercase(),
                level.as_u64().unwrap_or(0)
            );
            let valid = matches!(
                id.as_str(),
                "MUSIC_RUNE_1"
                    | "MUSIC_RUNE_2"
                    | "MUSIC_RUNE_3"
                    | "MEOW_MUSIC_RUNE_3"
                    | "ENCHANT_RUNE_1"
                    | "ENCHANT_RUNE_2"
                    | "ENCHANT_RUNE_3"
                    | "GRAND_SEARING_RUNE_3"
                    | "SPELLBOUND_RUNE_3"
                    | "GRAND_FREEZING_RUNE_3"
                    | "PRIMAL_FEAR_RUNE_3"
                    | "GOLDEN_CARPET_RUNE_3"
                    | "ICE_SKATES_RUNE_3"
                    | "BARK_TUNES_RUNE_3"
                    | "SMITTEN_RUNE_3"
                    | "RAINY_DAY_RUNE_3"
            );
            if valid {
                e.add(m, &id, 1.0, 0.6);
            }
        }
    }
    if !s(data, "talisman_enrichment").is_empty() {
        let enrichments = [
            "ATTACK_SPEED",
            "CRITICAL_CHANCE",
            "CRITICAL_DAMAGE",
            "DEFENSE",
            "FEROCITY",
            "HEALTH",
            "INTELLIGENCE",
            "MAGIC_FIND",
            "SEA_CREATURE_CHANCE",
            "STRENGTH",
            "WALK_SPEED",
        ];
        let price = enrichments
            .iter()
            .filter_map(|suffix| m.replacement(&format!("TALISMAN_ENRICHMENT_{suffix}")))
            .min_by(f64::total_cmp);
        if let Some(price) = price {
            e.total += price * 0.5;
            e.parts.push(("Talisman enrichment".into(), price * 0.5));
        } else {
            e.missing.push("Talisman enrichment".into());
        }
    }
    for (field, weight) in [
        ("skin", 0.67),
        ("dye_item", 0.9),
        ("power_ability_scroll", 0.5),
        ("drill_part_fuel_tank", 1.0),
        ("drill_part_engine", 1.0),
        ("drill_part_upgrade_module", 1.0),
    ] {
        if !s(data, field).is_empty() {
            e.add(m, &s(data, field).to_uppercase(), 1.0, weight);
        }
    }
    for scroll in data["ability_scroll"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        e.add(m, scroll, 1.0, 1.0);
    }
    let item = m.item_data.get(raw);
    if item.is_none() {
        e.missing.push("Item upgrade metadata".into());
    }
    let accessory = item.is_some_and(|i| i["category"] == "ACCESSORY");
    if !accessory && !s(data, "modifier").is_empty() {
        let modifier = s(data, "modifier");
        // API resources declare reforges on stones, avoiding an outdated name table.
        if let Some(stone) = reforge_stone(modifier) {
            e.add(m, stone, 1.0, 1.0);
        }
    }
    let stars = n(data, "upgrade_level").max(n(data, "dungeon_item_level")) as usize;
    if let Some(costs) = item.and_then(|i| i["upgrade_costs"].as_array()) {
        for upgrade in costs
            .iter()
            .take((stars + 1).min(costs.len()))
            .filter(|_| stars > 0)
        {
            for cost in upgrade.as_array().into_iter().flatten() {
                let essence = s(cost, "essence_type");
                let id = if essence.is_empty() {
                    s(cost, "item_id").to_owned()
                } else {
                    format!("ESSENCE_{essence}")
                };
                if !id.is_empty() {
                    e.add(
                        m,
                        &id,
                        n(cost, "amount"),
                        if essence.is_empty() { 1.0 } else { 0.75 },
                    );
                }
            }
        }
        if costs.len() <= 5 {
            for id in [
                "FIRST_MASTER_STAR",
                "SECOND_MASTER_STAR",
                "THIRD_MASTER_STAR",
                "FOURTH_MASTER_STAR",
                "FIFTH_MASTER_STAR",
            ]
            .iter()
            .take(stars.saturating_sub(5))
            {
                e.add(m, id, 1.0, 1.0);
            }
        }
    }
    if let Some(gems) = data["gems"].as_object() {
        for (slot, value) in gems {
            if slot == "unlocked_slots" || slot.ends_with("_gem") {
                continue;
            }
            let quality = value.as_str().or_else(|| value["quality"].as_str());
            let kind = gems
                .get(&format!("{slot}_gem"))
                .and_then(Value::as_str)
                .unwrap_or_else(|| slot.split('_').next().unwrap_or(slot));
            if let Some(quality) = quality {
                e.add(
                    m,
                    &format!("{}_{}_GEM", quality.to_uppercase(), kind.to_uppercase()),
                    1.0,
                    1.0,
                );
            }
        }
        let divan = raw.starts_with("DIVAN_");
        if divan
            || ["CRIMSON", "AURORA", "TERROR", "HOLLOW", "FERVOR"]
                .iter()
                .any(|k| raw.contains(k))
        {
            let mut used = std::collections::HashSet::new();
            if let Some(slots) = item.and_then(|i| i["gemstone_slots"].as_array()) {
                for unlocked in gems
                    .get("unlocked_slots")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    if let Some((index, slot)) = slots.iter().enumerate().find(|(i, slot)| {
                        !used.contains(i)
                            && slot["slot_type"]
                                .as_str()
                                .is_some_and(|kind| unlocked.starts_with(kind))
                    }) {
                        used.insert(index);
                        for cost in slot["costs"].as_array().into_iter().flatten() {
                            let weight = if divan { 0.9 } else { 0.6 };
                            if cost["type"] == "COINS" {
                                let value = n(cost, "coins") * weight;
                                e.total += value;
                                e.parts.push(("Gemstone slot".into(), value));
                            } else if let Some(id) = cost["item_id"].as_str() {
                                e.add(m, id, n(cost, "amount"), weight);
                            }
                        }
                    }
                }
            }
        }
    }
    if data["attributes"]
        .as_object()
        .is_some_and(|a| !a.is_empty())
    {
        e.missing.push("Legacy attributes / prestige value".into());
    }
    e
}
fn reforge_stone(modifier: &str) -> Option<&'static str> {
    const PAIRS: &str = "stiff:HARDENED_WOOD salty:SALT_CUBE aote_stone:AOTE_STONE blazing:BLAZEN_SPHERE waxed:BLAZE_WAX rooted:BURROWING_SPORES candied:CANDY_CORN perfect:DIAMOND_ATOM fleet:DIAMONITE fabled:DRAGON_CLAW spiked:DRAGON_SCALE royal:DWARVEN_TREASURE hyper:ENDSTONE_GEODE coldfusion:ENTROPY_SUPPRESSOR blooming:FLOWERING_BOUQUET fanged:FULL_JAW_FANGED_KIT jaded:JADERALD jerry:JERRY_STONE magnetic:LAPIS_CRYSTAL earthy:LARGE_WALNUT fortified:METEOR_SHARD gilded:MIDAS_JEWEL cubic:MOLTEN_CUBE necrotic:NECROMANCER_BROOCH fruitful:ONYX precise:OPTICAL_LENS mossy:OVERGROWN_GRASS pitchin:PITCHIN_KOI undead:PREMIUM_FLESH blood_soaked:PRESUMED_GALLON_OF_RED_PAINT mithraic:PURE_MITHRIL reinforced:RARE_DIAMOND ridiculous:RED_NOSE loving:RED_SCARF auspicious:ROCK_GEMSTONE treacherous:RUSTY_ANCHOR headstrong:SALMON_OPAL strengthened:SEARING_STONE glistening:SHINY_PRISM bustling:SKYMART_BROCHURE spiritual:SPIRIT_DECOY suspicious:SUSPICIOUS_VIAL snowy:TERRY_SNOWGLOBE dimensional:TITANIUM_TESSERACT ambered:AMBER_MATERIAL beady:BEADY_EYES blessed:BLESSED_FRUIT bulky:BULKY_STONE buzzing:CLIPPED_WINGS submerged:DEEP_SEA_ORB renowned:DRAGON_HORN festive:FROZEN_BAUBLE giant:GIANT_TOOTH lustrous:GLEAMING_CRYSTAL bountiful:GOLDEN_BALL chomp:KUUDRA_MANDIBLE lucky:LUCKY_DICE stellar:PETRIFIED_STARFALL scraped:POCKET_ICEBERG ancient:PRECURSOR_GEAR refined:REFINED_AMBER empowered:SADAN_BROOCH withered:WITHER_BLOOD glacial:FRIGID_HUSK heated:HOT_STUFF dirty:DIRT_BOTTLE moil:MOIL_LOG toil:TOIL_LOG greater_spook:BOO_STONE";
    PAIRS
        .split_whitespace()
        .filter_map(|p| p.split_once(':'))
        .find(|(name, _)| *name == modifier)
        .map(|(_, id)| id)
}
fn pet(m: &Market, data: &Value) -> Estimate {
    let p = if let Some(raw) = data["petInfo"].as_str() {
        serde_json::from_str::<Value>(raw).unwrap_or_default()
    } else {
        data["petInfo"].clone()
    };
    let kind = s(&p, "type");
    let mut tier = s(&p, "tier");
    if s(&p, "heldItem") == "PET_ITEM_TIER_BOOST" {
        tier = match tier {
            "COMMON" => "UNCOMMON",
            "UNCOMMON" => "RARE",
            "RARE" => "EPIC",
            "EPIC" => "LEGENDARY",
            "LEGENDARY" => "MYTHIC",
            t => t,
        };
    }
    let offset = if kind == "BINGO" {
        0
    } else {
        match tier {
            "COMMON" => 0,
            "UNCOMMON" => 6,
            "RARE" => 11,
            "EPIC" => 16,
            _ => 20,
        }
    };
    let maxlevel = if kind == "GOLDEN_DRAGON" { 200 } else { 100 };
    let mut xp = vec![
        100, 110, 120, 130, 145, 160, 175, 190, 210, 230, 250, 275, 300, 330, 360, 400, 440, 490,
        540, 600, 660, 730, 800, 880, 960, 1050, 1150, 1260, 1380, 1510, 1650, 1800, 1960, 2130,
        2310, 2500, 2700, 2920, 3160, 3420, 3700, 4000, 4350, 4750, 5200, 5700, 6300, 7000, 7800,
        8700, 9700, 10800, 12000, 13300, 14700, 16200, 17800, 19500, 21300, 23200, 25200, 27400,
        29800, 32400, 35200, 38200, 41400, 44800, 48400, 52200, 56200, 60400, 64800, 69400, 74200,
        79200, 84700, 90700, 97200, 104200, 111700, 119700, 128200, 137200, 146700, 156700, 167700,
        179700, 192700, 206700, 221700, 237700, 254700, 272700, 291700, 311700, 333700, 357700,
        383700, 411700, 441700, 476700, 516700, 561700, 611700, 666700, 726700, 791700, 861700,
        936700, 1016700, 1101700, 1191700, 1286700, 1386700, 1496700, 1616700, 1746700, 1886700, 0,
        5555,
    ];
    xp.resize(220, 1886700);
    let costs = &xp[offset..offset + maxlevel - 1];
    let maxxp = costs.iter().map(|n| f64::from(*n)).sum::<f64>();
    let mut accumulated = 0.0;
    let mut level = 1;
    for cost in costs {
        if accumulated + f64::from(*cost) > n(&p, "exp") {
            break;
        }
        accumulated += f64::from(*cost);
        level += 1;
    }
    let low = m.replacement(&format!("LVL_1_{}_{}", s(&p, "tier"), kind));
    let high = m.replacement(&format!("LVL_100_{}_{}", s(&p, "tier"), kind));
    let mut e = Estimate::default();
    if let (Some(low), Some(high)) = (low, high) {
        let maximum = m
            .replacement(&format!("LVL_200_{}_{}", s(&p, "tier"), kind))
            .unwrap_or(high);
        e.total = if level < 100 {
            low + (high - low) / maxxp * n(&p, "exp")
        } else if level > 100 && level < 200 && level % 100 != 1 {
            high + (maximum - high) / 100.0 * (level % 100) as f64
        } else {
            maximum
        };
        if !s(&p, "skin").is_empty() {
            e.add(m, &format!("PET_SKIN_{}", s(&p, "skin")), 1.0, 0.67);
        }
        if !s(&p, "heldItem").is_empty() {
            e.add(m, s(&p, "heldItem"), 1.0, 1.0);
        }
        if n(&p, "candyUsed") > 0.0
            && !matches!(kind, "ENDER_DRAGON" | "GOLDEN_DRAGON" | "SCATHA")
            && n(&p, "exp") - n(&p, "candyUsed") * 1_000_000.0 < maxxp
        {
            e.total = (e.total * 0.65).max(
                e.total
                    - if level == 100 {
                        5_000_000.0
                    } else {
                        2_500_000.0
                    },
            );
        }
    } else {
        e.missing.push("Pet level price".into());
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn upgraded_wither_blade_uses_applied_values_and_scrolls_not_just_bin() {
        let mut m = Market::default();
        for (id, p) in [
            ("HYPERION", 1000.0),
            ("HOT_POTATO_BOOK", 10.0),
            ("FUMING_POTATO_BOOK", 100.0),
            ("RECOMBOBULATOR_3000", 200.0),
            ("IMPLOSION_SCROLL", 500.0),
            ("ENCHANTMENT_ULTIMATE_WISE_1", 10.0),
            ("ENCHANTMENT_ULTIMATE_WISE_5", 100.0),
        ] {
            m.lowest.insert(id.into(), p);
        }
        m.item_data.insert("HYPERION".into(), json!({}));
        let e = estimate(
            &m,
            &json!({"id":"HYPERION","hot_potato_count":15,"rarity_upgrades":1,
            "ability_scroll":["IMPLOSION_SCROLL"],"enchantments":{"ultimate_wise":5}}),
            1,
        );
        // 1000 + max(100,16*10)*.85 + 10*10 + 5*100*.6 + 200*.8 + 500
        assert_eq!(e.total, 2196.0);
    }
    #[test]
    fn unknown_upgrades_are_explicit_and_never_valued_at_fake_prices() {
        let mut m = Market::default();
        m.lowest.insert("TEST".into(), 100.0);
        let e = estimate(&m, &json!({"id":"TEST","ability_scroll":["UNKNOWN"]}), 1);
        assert_eq!(e.total, 100.0);
        assert!(e.missing.iter().any(|s| s == "UNKNOWN"));
    }
}
