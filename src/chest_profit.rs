// SPDX-License-Identifier: LGPL-3.0-or-later
//! Skyblocker 6.12.0-beta.3 ChestValue / CroesusProfit for Catacombs rewards.
use crate::economy::{Market, Settings, coins};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Profit {
    pub value: f64,
    pub cost: Option<f64>,
    pub missing: Vec<String>,
}
impl Profit {
    pub fn complete(&self) -> bool {
        self.cost.is_some() && self.missing.is_empty()
    }
    pub fn color(&self) -> u32 {
        if !self.complete() {
            0xff5555ff
        } else if self.value.trunc().abs() < 1000.0 {
            0xff555555
        } else if self.value > 0.0 {
            0xff00aa00
        } else {
            0xffff5555
        }
    }
    pub fn label(&self) -> String {
        let value = self.value.trunc();
        let sign = if value > 0.0 { " +" } else { " " };
        format!("{sign}{} Coins", coins(value))
    }
}
pub fn reward_title(title: &str) -> bool {
    let title = crate::clean_zone_text(title);
    ["Wood", "Gold", "Diamond", "Emerald", "Obsidian", "Bedrock"]
        .iter()
        .any(|t| title == *t || title == format!("{t} Chest"))
}
pub fn croesus_title(title: &str) -> bool {
    title.starts_with("Catacombs - Flo") || title.starts_with("Master Catacombs - Flo")
}
pub fn chest_name(name: &str) -> bool {
    chest_tier(name).is_some()
}

fn chest_tier(name: &str) -> Option<&'static str> {
    let name = name.strip_suffix(" Chest").unwrap_or(name);
    ["Wood", "Gold", "Diamond", "Emerald", "Obsidian", "Bedrock"]
        .into_iter()
        .find(|tier| *tier == name)
}

pub(super) fn worthless(id: &str) -> bool {
    id.starts_with("DUNGEON_DISC_")
        || matches!(id, "MAXOR_THE_FISH" | "STORM_THE_FISH" | "GOLDOR_THE_FISH")
        || [
            "ENCHANTMENT_ULTIMATE_NO_PAIN_NO_GAIN_",
            "ENCHANTMENT_ULTIMATE_COMBO_",
            "ENCHANTMENT_ULTIMATE_BANK_",
            "ENCHANTMENT_ULTIMATE_JERRY_",
            "ENCHANTMENT_FEATHER_FALLING_",
            "ENCHANTMENT_INFINITE_QUIVER_",
        ]
        .iter()
        .any(|prefix| id.starts_with(prefix))
}
fn quantity(raw: &str) -> (String, Option<u32>) {
    let line = crate::clean_zone_text(raw).replace('✪', "");
    let line = line.trim();
    if let Some((name, n)) = line.rsplit_once(" x") {
        if let Ok(n) = n.replace(',', "").parse::<u32>() {
            return (name.trim().into(), Some(n));
        }
    }
    (line.into(), None)
}
fn roman(s: &str) -> Option<u32> {
    match s {
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        "V" => Some(5),
        "VI" => Some(6),
        "VII" => Some(7),
        "VIII" => Some(8),
        "IX" => Some(9),
        "X" => Some(10),
        _ => s.parse().ok(),
    }
}
pub fn resolve_name(m: &Market, name: &str) -> Option<String> {
    if let Some(kind) = name.strip_suffix(" Essence") {
        return Some(format!("ESSENCE_{}", kind.to_uppercase()));
    }
    if let Some(kind) = name.strip_suffix(" Shard") {
        let id = format!("SHARD_{}", kind.to_uppercase().replace([' ', '-'], "_"));
        if m.bazaar.contains_key(&id) || m.lowest.contains_key(&id) {
            return Some(id);
        }
    }
    if let Some(enchant) = name
        .strip_prefix("Enchanted Book (")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (name, tier) = enchant.rsplit_once(' ')?;
        let name = match name {
            "Bank" => "Ultimate Bank",
            "Combo" => "Ultimate Combo",
            "No Pain No Gain" => "Ultimate No Pain No Gain",
            "Wisdom" => "Ultimate Wisdom",
            "Last Stand" => "Ultimate Last Stand",
            "Rend" => "Ultimate Rend",
            "Legion" => "Ultimate Legion",
            "Swarm" => "Ultimate Swarm",
            "One For All" => "Ultimate One For All",
            "Soul Eater" => "Ultimate Soul Eater",
            s => s,
        };
        return Some(format!(
            "ENCHANTMENT_{}_{}",
            name.to_uppercase().replace(' ', "_"),
            roman(tier)?
        ));
    }
    let special = match name {
        "Spirit Shortbow" => "ITEM_SPIRIT_BOW",
        "Spirit Boots" => "THORNS_BOOTS",
        "Spirit Stone" => "SPIRIT_DECOY",
        "Shadow Warp" => "SHADOW_WARP_SCROLL",
        "Wither Shield" => "WITHER_SHIELD_SCROLL",
        "Implosion" => "IMPLOSION_SCROLL",
        "Adaptive Blade" => "STONE_BLADE",
        "Warped Stone" => "AOTE_STONE",
        "Bonzo's Staff" => "BONZO_STAFF",
        "Necromancer's Brooch" => "NECROMANCER_BROOCH",
        "Sadan's Brooch" => "SADAN_BROOCH",
        "Necron's Handle" => "NECRON_HANDLE",
        "Shiny Necron's Handle" => "SHINY_NECRON_HANDLE",
        "Giant's Sword" => "GIANTS_SWORD",
        "Scarf's Studies" => "SCARF_STUDIES",
        "Necron Dye" => "DYE_NECRON",
        "Wither Cloak Sword" => "WITHER_CLOAK",
        "Dungeon Disc" => "DUNGEON_DISC_1",
        "Clown Disc" => "DUNGEON_DISC_2",
        "Watcher Disc" => "DUNGEON_DISC_3",
        "Old Disc" => "DUNGEON_DISC_4",
        "Necron Disc" => "DUNGEON_DISC_5",
        _ => "",
    };
    if !special.is_empty() {
        return Some(special.into());
    }
    m.item_data
        .iter()
        .find(|(_, v)| v["name"].as_str() == Some(name))
        .map(|(id, _)| id.clone())
        .or_else(|| {
            m.entries
                .iter()
                .find(|e| e.name == name)
                .map(|e| e.id.clone())
        })
        .or_else(|| m.sell(name).map(|_| name.to_owned()))
        .or_else(|| {
            let id = name.to_uppercase().replace(" - ", "_").replace(' ', "_");
            m.sell(&id).map(|_| id)
        })
}
fn coin_cost(raw: &str) -> Option<f64> {
    let clean = crate::clean_zone_text(raw);
    let s = clean.trim();
    let s = s.strip_prefix("Cost:").map_or(s, str::trim);
    if s.eq_ignore_ascii_case("free") || s == "FREE!" {
        return Some(0.0);
    }
    s.strip_suffix(" Coins")?
        .replace(',', "")
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.0)
}
fn add_reward(
    p: &mut Profit,
    m: &Market,
    name: &str,
    id: Option<&str>,
    count: u32,
    settings: &Settings,
) {
    if name.ends_with(" Essence") && !settings.essence {
        return;
    }
    let resolved = if id.is_none() {
        resolve_name(m, name)
    } else {
        None
    };
    let Some(id) = id.or(resolved.as_deref()) else {
        p.missing.push(name.into());
        return;
    };
    if worthless(id) {
        return;
    }
    match m.sell(id) {
        Some(price) => {
            p.value += price * f64::from(count);
            if m.stale(id) {
                p.missing.push(format!("{name}: stale"));
            }
        }
        None => p.missing.push(name.into()),
    }
}
#[cfg(test)]
fn croesus(m: &Market, lore: &[String], settings: &Settings) -> Profit {
    croesus_lines(m, lore.iter().map(|line| (line.as_str(), false)), settings)
}

fn croesus_lines<'a>(
    m: &Market,
    lore: impl IntoIterator<Item = (&'a str, bool)>,
    settings: &Settings,
) -> Profit {
    let mut p = Profit {
        value: 0.0,
        cost: None,
        missing: vec![],
    };
    let mut contents = false;
    for (raw, epic) in lore {
        let line = crate::clean_zone_text(raw);
        let line = line.trim();
        if matches!(
            line,
            "Contents" | "Contents:" | "Chest Contents" | "Chest Contents:"
        ) {
            contents = true;
            continue;
        }
        if line == "Cost" || line.starts_with("Cost:") {
            contents = false;
            if let Some(cost) = line.strip_prefix("Cost:").and_then(coin_cost) {
                p.cost = Some(cost);
            }
            continue;
        }
        if line.is_empty() {
            contents = false;
            continue;
        }
        if line.to_ascii_lowercase().starts_with("already opened") {
            contents = false;
            continue;
        }
        if !contents {
            if let Some(cost) = coin_cost(line) {
                p.cost = Some(cost);
            }
            continue;
        }
        let (mut name, count) = quantity(raw);
        if name == "[Lvl 1] Spirit" {
            name = if epic || raw.contains("§5") {
                "LVL_1_EPIC_SPIRIT"
            } else {
                "LVL_1_LEGENDARY_SPIRIT"
            }
            .into();
        }
        add_reward(&mut p, m, &name, None, count.unwrap_or(1), settings);
    }
    if let Some(cost) = p.cost {
        p.value -= cost;
    }
    p
}
/// Snapshots contain menu-order index, display name, API id, quantity and lore.
pub type Reward = (usize, String, Option<String>, u32, Vec<String>);
pub fn reward(m: &Market, items: &[Reward], settings: &Settings) -> Profit {
    let mut p = Profit {
        value: 0.0,
        cost: None,
        missing: vec![],
    };
    let mut rerolled = false;
    for (_, name, id, count, lore) in items {
        if name.contains("Open Reward Chest") {
            p.cost = lore.iter().find_map(|s| coin_cost(s));
            continue;
        }
        if name.contains("Reroll Chest") {
            rerolled = lore
                .iter()
                .any(|s| s.contains("You already rerolled a chest!"));
            continue;
        }
        let (name, amount) = quantity(name);
        if name.ends_with(" Essence") || name.ends_with(" Shard") || id.is_some() {
            let id = id.as_deref().filter(|id| {
                if name.ends_with(" Essence") {
                    id.starts_with("ESSENCE_")
                } else if name.ends_with(" Shard") {
                    id.starts_with("SHARD_")
                } else {
                    true
                }
            });
            add_reward(&mut p, m, &name, id, amount.unwrap_or(*count), settings);
        }
    }
    if settings.kismet && rerolled {
        let mut fee = Profit {
            value: 0.0,
            cost: None,
            missing: vec![],
        };
        add_reward(
            &mut fee,
            m,
            "Kismet Feather",
            Some("KISMET_FEATHER"),
            1,
            settings,
        );
        p.value -= fee.value;
        p.missing.extend(fee.missing);
    }
    if let Some(cost) = p.cost {
        p.value -= cost;
    }
    p
}
const BEST_CHEST_COLOR: u32 = 0x8040c440;

/// Rank the available net estimates. A missing reward price is shown as an
/// estimate on that chest; a missing opening cost makes it unrankable.
pub fn highlights(values: &[(usize, Profit)], m: &Market) -> Vec<(usize, u32)> {
    let mut ranked = values
        .iter()
        .filter(|(_, p)| p.cost.is_some() && p.value > 0.0)
        .collect::<Vec<_>>();
    ranked.sort_by(|(ai, a), (bi, b)| b.value.total_cmp(&a.value).then(ai.cmp(bi)));
    let mut out = Vec::new();
    if let Some((slot, _)) = ranked.first() {
        out.push((*slot, BEST_CHEST_COLOR));
    }
    if let Some((slot, p)) = ranked.get(1) {
        if p.value > m.sell("DUNGEON_CHEST_KEY").unwrap_or(0.0) * 2.0 {
            out.push((*slot, 0x80ffff00));
        }
    }
    out
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct RunKey {
    page: String,
    slot: usize,
    name: String,
    details: Vec<String>,
}

struct SavedHighlight {
    tier: &'static str,
    slot: usize,
    color: u32,
}

fn opening_state(lines: &[String]) -> Option<crate::croesus_runs::Opened> {
    crate::croesus_runs::opened(lines.iter().map(String::as_str))
}

fn already_opened(lines: &[String]) -> bool {
    lines.iter().any(|line| {
        crate::clean_zone_text(line)
            .trim()
            .to_ascii_lowercase()
            .starts_with("already opened")
    })
}

#[derive(Default)]
pub struct View {
    menu: Option<mod_api::MenuRef>,
    next: Option<std::time::Instant>,
    price_stamp: (u64, [bool; 3]),
    options: [bool; 4],
    reward_ready: bool,
    stacks: Vec<(usize, mod_api::ItemStack)>,
    scratch: Vec<(usize, mod_api::ItemStack)>,
    highlights: Vec<(usize, u32)>,
    single: Option<(String, u32)>,
    run_world: Option<mod_api::LevelRef>,
    run: Option<RunKey>,
    opened: Option<crate::croesus_runs::Opened>,
    claimed_tier: Option<&'static str>,
    claimed_tiers: Vec<&'static str>,
    marked_open: Vec<usize>,
    suggestions: HashMap<RunKey, Vec<SavedHighlight>>,
}
impl View {
    pub fn observe_click(&mut self, host: &dyn mod_api::ClientHost, menu: mod_api::MenuRef) {
        let Some(page) = host
            .screen_title()
            .map(|title| crate::clean_zone_text(&title))
            .filter(|title| crate::croesus_runs::title(title.trim()))
        else {
            return;
        };
        let world = host.local_player().and_then(|player| player.level(host));
        if self.run_world != world {
            self.suggestions.clear();
            self.run_world = world;
        }
        self.run = None;
        self.opened = None;
        self.claimed_tier = None;
        self.claimed_tiers.clear();
        self.menu = None;
        let Some(slot) = menu
            .hovered_slot(host)
            .filter(|slot| crate::croesus_runs::run_slot(*slot))
        else {
            return;
        };
        let Some(stack) = menu.slot(host, slot).flatten() else {
            return;
        };
        let lore: Vec<_> = stack
            .lore(host)
            .iter()
            .map(|line| crate::clean_zone_text(&line.plain()))
            .collect();
        self.opened = opening_state(&lore);
        if self.opened.is_none() {
            return;
        }
        for line in &lore {
            let line = line.trim();
            let Some((label, tiers)) = line.split_once(':') else {
                continue;
            };
            if !matches!(
                label,
                "Opened Chest" | "Opened chest" | "Opened Chests" | "Opened chests"
            ) {
                continue;
            }
            for tier in tiers.split(',').filter_map(|tier| chest_tier(tier.trim())) {
                if !self.claimed_tiers.contains(&tier) {
                    self.claimed_tiers.push(tier);
                }
            }
        }
        self.claimed_tier = self.claimed_tiers.first().copied();
        // Claim and Kismet lines can change while the run's description stays the same.
        let details = lore
            .iter()
            .map(|line| line.trim())
            .filter(|line| {
                !line.is_empty()
                    && crate::croesus_runs::opened([*line]).is_none()
                    && *line != "Kismet Feather"
                    && !line.starts_with("Click ")
            })
            .map(str::to_owned)
            .collect();
        self.run = Some(RunKey {
            page,
            slot,
            name: stack.display_name_plain(host).unwrap_or_default(),
            details,
        });
    }

    pub fn render_highlights(
        &mut self,
        host: &dyn mod_api::ClientHost,
        draw: &mut dyn mod_api::DrawContext,
        m: &Market,
        s: &Settings,
    ) {
        self.refresh(host, m, s, [true, false, s.essence, s.kismet]);
        let Some(menu) = host.screen_menu() else {
            return;
        };
        if self.highlights.is_empty() {
            return;
        }
        let boxes = menu.slot_boxes(host).unwrap_or_default();
        for &(index, color) in &self.highlights {
            if let Some(Some([x, y, w, h])) = boxes.get(index) {
                draw.fill([*x, *y, *w, *h], color);
            }
        }
    }

    pub fn render(
        &mut self,
        host: &dyn mod_api::ClientHost,
        draw: &mut dyn mod_api::DrawContext,
        screen: &mod_api::ScreenView<'_>,
        m: &Market,
        s: &Settings,
    ) {
        let title = screen
            .title
            .map(|t| crate::clean_zone_text(&t.plain()))
            .unwrap_or_default();
        let is_reward = s.profit && reward_title(&title);
        if !is_reward {
            return;
        }
        self.refresh(host, m, s, [false, true, s.essence, s.kismet]);
        let Some((label, color)) = &self.single else {
            return;
        };
        let [x, y, width, _] = screen.rect;
        let available = width - 8.0;
        let max_width = ((available / 2.0).floor() - 2.0).max(available - draw.text_width(&title));
        let text_width = draw.text_width(label);
        let left = x + width - 4.0 - text_width.min(max_width);
        let top = y + 6.0;
        let overflow = text_width - max_width;
        if overflow <= 0.0 {
            draw.text(label, [left, top], *color, false);
        } else if draw.push_clip([left, top, max_width, 9.0]).is_ok() {
            let period = (f64::from(overflow) * 0.5).max(3.0);
            let angle = std::f64::consts::TAU * host.millis() as f64 / 1000.0 / period;
            let position = (std::f64::consts::FRAC_PI_2 * angle.cos()).sin() * 0.5 + 0.5;
            let offset = (f64::from(overflow) * position).trunc() as f32;
            draw.text(label, [left - offset, top], *color, false);
            let _ = draw.pop_clip();
        }
    }

    fn refresh(
        &mut self,
        host: &dyn mod_api::ClientHost,
        m: &Market,
        s: &Settings,
        options: [bool; 4],
    ) {
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let stamp = m.price_stamp();
        let invalid =
            self.menu != Some(menu) || self.price_stamp != stamp || self.options != options;
        if invalid || self.next.is_none_or(|t| std::time::Instant::now() >= t) {
            self.next = Some(std::time::Instant::now() + std::time::Duration::from_millis(200));
            self.scratch.clear();
            for (slot, kind) in menu
                .slot_kinds(host)
                .unwrap_or_default()
                .into_iter()
                .enumerate()
            {
                if !matches!(kind, mod_api::MenuSlotKind::Player(_))
                    && let Some(stack) = menu.slot(host, slot).flatten()
                {
                    self.scratch.push((slot, stack));
                }
            }
            let reward_ready = options[1]
                && menu.slot(host, 31).flatten().is_some()
                && menu.slot(host, 50).flatten().is_some();
            if invalid || self.stacks != self.scratch || self.reward_ready != reward_ready {
                self.menu = Some(menu);
                self.price_stamp = stamp;
                self.options = options;
                self.reward_ready = reward_ready;
                std::mem::swap(&mut self.stacks, &mut self.scratch);
                self.scratch.clear();
                self.revalue(host, m, s, options);
            } else {
                self.scratch.clear();
            }
        }
    }

    fn revalue(
        &mut self,
        host: &dyn mod_api::ClientHost,
        m: &Market,
        s: &Settings,
        [is_croesus, is_reward, _, _]: [bool; 4],
    ) {
        self.single = None;
        let mut items = Vec::new();
        let mut values = Vec::new();
        let mut tiers = Vec::new();
        let mut marked_open = Vec::new();
        for (i, stack) in &self.stacks {
            let name = crate::clean_zone_text(&stack.display_name_plain(host).unwrap_or_default());
            if is_croesus && let Some(tier) = chest_tier(&name) {
                let (profit, opened) = croesus_stack_info(host, stack, m, s);
                if opened {
                    marked_open.push(*i);
                }
                tiers.push((*i, tier));
                values.push((*i, profit));
            }
            if is_reward {
                let lore = if name.contains("Open Reward Chest") || name.contains("Reroll Chest") {
                    stack.lore(host).iter().map(|line| line.plain()).collect()
                } else {
                    Vec::new()
                };
                items.push((*i, name, crate::economy::api_id(stack), stack.count(), lore));
            }
        }
        self.marked_open = marked_open;
        if self.reward_ready {
            let profit = reward(m, &items, s);
            self.single = Some((profit.label(), profit.color()));
        }
        self.highlights = if is_croesus {
            self.recommendations(&values, &tiers, m)
        } else {
            Vec::new()
        };
    }

    fn recommendations(
        &mut self,
        values: &[(usize, Profit)],
        tiers: &[(usize, &'static str)],
        market: &Market,
    ) -> Vec<(usize, u32)> {
        let claimed = matches!(
            self.opened,
            Some(crate::croesus_runs::Opened::One | crate::croesus_runs::Opened::Two)
        );
        if let Some(run) = &self.run
            && let Some(saved) = self.suggestions.get(run)
        {
            let best = saved.iter().find(|entry| entry.color == BEST_CHEST_COLOR);
            let best_is_unpriced = best.is_some_and(|best| {
                !tiers.iter().any(|(slot, tier)| {
                    *tier == best.tier
                        && values
                            .iter()
                            .any(|(index, profit)| index == slot && profit.cost.is_some())
                })
            });
            if claimed || best_is_unpriced {
                return saved
                    .iter()
                    .filter_map(|entry| {
                        if let Some((slot, _)) = tiers.iter().find(|(_, tier)| *tier == entry.tier)
                        {
                            return Some((*slot, entry.color));
                        }
                        // A claimed chest can become a placeholder. Keep its saved
                        // slot only if the server hasn't put another chest there.
                        (entry.color == BEST_CHEST_COLOR
                            && !tiers.iter().any(|(slot, _)| *slot == entry.slot))
                        .then_some((entry.slot, entry.color))
                    })
                    .collect();
            }
        }
        let mut open: Vec<(usize, &'static str)> = Vec::new();
        for &(slot, tier) in tiers {
            let claimed_tier =
                self.claimed_tier == Some(tier) || self.claimed_tiers.contains(&tier);
            if self.marked_open.contains(&slot) || claimed && claimed_tier {
                open.push((slot, tier));
            }
        }
        // A run can list a claimed tier that the server has not shown as a
        // chest; without its stack there is no evidence to place the color.
        if claimed && open.is_empty() {
            return Vec::new();
        }
        let ranked = if open.is_empty() {
            highlights(values, market)
        } else {
            let green = self
                .claimed_tier
                .and_then(|tier| open.iter().find(|(_, t)| *t == tier).map(|(slot, _)| *slot))
                .or_else(|| {
                    self.claimed_tiers.iter().find_map(|tier| {
                        open.iter().find(|(_, t)| t == tier).map(|(slot, _)| *slot)
                    })
                })
                .unwrap_or_else(|| {
                    open.iter()
                        .map(|(slot, _)| {
                            let value = values
                                .iter()
                                .find(|(index, _)| index == slot)
                                .map_or(f64::NEG_INFINITY, |(_, profit)| profit.value);
                            (*slot, value)
                        })
                        .max_by(|(aslot, avalue), (bslot, bvalue)| {
                            avalue.total_cmp(bvalue).then(bslot.cmp(aslot))
                        })
                        .map(|(slot, _)| slot)
                        .unwrap()
                });
            let mut out = vec![(green, BEST_CHEST_COLOR)];
            let mut others = values
                .iter()
                .filter(|(slot, _)| *slot != green)
                .filter_map(|(slot, profit)| {
                    let is_open = open.iter().any(|(open_slot, _)| open_slot == slot);
                    let value = if profit.cost.is_some() {
                        profit.value
                    } else if is_open && profit.missing.is_empty() {
                        // An opened chest no longer shows its cost line; its
                        // contents still identify whether it was profitable.
                        profit.value
                    } else {
                        return None;
                    };
                    (value > 0.0).then_some((*slot, value))
                })
                .collect::<Vec<_>>();
            others.sort_by(|(aslot, avalue), (bslot, bvalue)| {
                bvalue.total_cmp(avalue).then(aslot.cmp(bslot))
            });
            if let Some(&(slot, value)) = others.first()
                && value > market.sell("DUNGEON_CHEST_KEY").unwrap_or(0.0) * 2.0
            {
                out.push((slot, 0x80ffff00));
            }
            out
        };
        if let Some(run) = &self.run
            && (!ranked.is_empty()
                || !values.is_empty() && values.iter().all(|(_, profit)| profit.complete()))
        {
            if self.suggestions.len() >= 120 && !self.suggestions.contains_key(run) {
                self.suggestions.clear();
            }
            self.suggestions.insert(
                run.clone(),
                ranked
                    .iter()
                    .filter_map(|(slot, color)| {
                        let (_, tier) = tiers.iter().find(|(index, _)| index == slot)?;
                        Some(SavedHighlight {
                            tier,
                            slot: *slot,
                            color: *color,
                        })
                    })
                    .collect(),
            );
        }
        ranked
    }
}

pub(super) fn croesus_stack_info(
    host: &dyn mod_api::ClientHost,
    stack: &mod_api::ItemStack,
    m: &Market,
    s: &Settings,
) -> (Profit, bool) {
    let lore = stack.lore(host);
    let plain: Vec<_> = lore.iter().map(mod_api::Text::plain).collect();
    let profit = croesus_lines(
        m,
        plain.iter().zip(&lore).map(|(line, text)| {
            let epic = matches!(
                text.style.color.as_deref(),
                Some("dark_purple" | "#aa00aa" | "#AA00AA")
            );
            (line.as_str(), epic)
        }),
        s,
    );
    (profit, already_opened(&plain))
}

fn croesus_stack(
    host: &dyn mod_api::ClientHost,
    stack: &mod_api::ItemStack,
    m: &Market,
    s: &Settings,
) -> Profit {
    croesus_stack_info(host, stack, m, s).0
}

pub fn tooltip(
    host: &dyn mod_api::ClientHost,
    stack: &mod_api::ItemStack,
    m: &Market,
    s: &Settings,
) -> Option<mod_api::Text> {
    if !s.croesus
        || stack.item().id(host) != "minecraft:player_head"
        || !host
            .screen_title()
            .is_some_and(|title| croesus_title(&crate::clean_zone_text(&title)))
        || !stack
            .display_name_plain(host)
            .is_some_and(|name| chest_name(&crate::clean_zone_text(&name)))
    {
        return None;
    }
    let menu = host.screen_menu()?;
    let slot = menu.hovered_slot(host)?;
    if matches!(
        menu.slot_kinds(host)?.get(slot)?,
        mod_api::MenuSlotKind::Player(_)
    ) || menu.slot(host, slot)?.as_ref() != Some(stack)
    {
        return None;
    }
    let profit = croesus_stack(host, stack, m, s);
    let value = if profit.cost.is_some() {
        coins(profit.value.round_ties_even())
    } else {
        "—".into()
    };
    let suffix = if profit.complete() {
        ""
    } else {
        " (Incomplete Price Data)"
    };
    let colored = |text, color: &str| {
        let mut text = mod_api::Text::literal(text);
        text.style.color = Some(color.into());
        text
    };
    // Skyblocker's normal prefix, sampled from its OKLab ramp at each letter.
    let colors = [
        "#00ff4c", "#00fb6d", "#00f686", "#00f29c", "#00edaf", "#00e8c0", "#00e2d1", "#00dce1",
        "#02d6f0", "#14d0ff",
    ];
    let mut line = mod_api::Text::literal("").append(colored("[".into(), "gray"));
    for (letter, color) in "Skyblocker".chars().zip(colors) {
        line.children.push(colored(letter.to_string(), color));
    }
    line.children.push(colored("] ".into(), "gray"));
    line.children.push(mod_api::Text::literal(format!(
        "Chest Value: {value}{suffix}"
    )));
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn croesus_contents_cost_quantities_and_missing_prices_are_distinct() {
        let mut m = Market::default();
        m.lowest.insert("NECRON_HANDLE".into(), 100_000_000.0);
        m.item_data.insert(
            "NECRON_HANDLE".into(),
            serde_json::json!({"name":"Necron's Handle"}),
        );
        m.bazaar.insert(
            "ESSENCE_WITHER".into(),
            crate::economy::Bazaar {
                buy: Some(3.0),
                sell: Some(2.0),
            },
        );
        let lore = [
            "Contents",
            "Necron's Handle",
            "Wither Essence x50",
            "",
            "Cost",
            "10,000,000 Coins",
        ]
        .map(str::to_owned);
        let p = croesus(&m, &lore, &Settings::default());
        assert_eq!(p.cost, Some(10_000_000.0));
        assert_eq!(p.value, 90_000_100.0);
        let unknown = croesus(
            &m,
            &[
                "Contents".into(),
                "Unknown Drop".into(),
                "".into(),
                "FREE".into(),
            ],
            &Settings::default(),
        );
        assert_eq!(unknown.missing, vec!["Unknown Drop"]);
        assert!(!unknown.complete());
    }
    #[test]
    fn enchanted_book_aliases_match_actual_croesus_ids() {
        let m = Market::default();
        assert_eq!(
            resolve_name(&m, "Enchanted Book (Legion I)").as_deref(),
            Some("ENCHANTMENT_ULTIMATE_LEGION_1")
        );
        assert_eq!(
            resolve_name(&m, "Enchanted Book (Rejuvenate III)").as_deref(),
            Some("ENCHANTMENT_REJUVENATE_3")
        );
        assert_eq!(
            quantity("§dWither Essence x1,000"),
            ("Wither Essence".into(), Some(1000))
        );
    }
    #[test]
    fn ranks_known_costs_even_when_other_chests_are_incomplete() {
        let m = Market::default();
        let p = |v| Profit {
            value: v,
            cost: Some(0.0),
            missing: vec![],
        };
        assert_eq!(
            highlights(&[(10, p(-1.0)), (11, p(5000.0)), (12, p(4000.0))], &m),
            vec![(11, 0x8040c440), (12, 0x80ffff00)]
        );
        assert_eq!(p(999.0).color(), 0xff555555);
        let mut missing = p(9999.0);
        missing.missing.push("unknown".into());
        assert_eq!(
            highlights(&[(11, p(5000.0)), (12, missing.clone())], &m),
            vec![(12, 0x8040c440), (11, 0x80ffff00)]
        );
        missing.cost = None;
        assert_eq!(
            highlights(&[(11, p(-5000.0)), (12, missing), (13, p(0.0))], &m),
            vec![]
        );
    }

    #[test]
    fn reopening_a_claimed_run_keeps_its_original_recommendations() {
        use crate::croesus_runs::Opened;

        let market = Market::default();
        let profit = |value, cost| Profit {
            value,
            cost,
            missing: Vec::new(),
        };
        let mut view = View {
            run: Some(RunKey {
                page: "(2/4) Croesus".into(),
                slot: 10,
                name: "Floor VII".into(),
                details: vec!["S+".into()],
            }),
            opened: Some(Opened::None),
            ..View::default()
        };
        let tiers = [(11, "Bedrock"), (12, "Gold")];
        let original = [
            (11, profit(8000.0, Some(2000.0))),
            (12, profit(6000.0, Some(0.0))),
        ];
        let expected = vec![(11, 0x8040c440), (12, 0x80ffff00)];
        assert_eq!(view.recommendations(&original, &tiers, &market), expected);

        view.opened = Some(Opened::One);
        view.claimed_tier = Some("Bedrock");
        let reopened = [(11, profit(0.0, None)), (12, profit(6000.0, Some(0.0)))];
        assert_eq!(view.recommendations(&reopened, &tiers, &market), expected);
        assert_eq!(
            view.recommendations(&reopened[1..], &tiers[1..], &market),
            expected
        );
        assert_eq!(
            view.recommendations(&[(11, reopened[1].1.clone())], &[(11, "Gold")], &market),
            vec![(11, 0x80ffff00)]
        );
        assert_eq!(
            view.recommendations(
                &[(14, reopened[0].1.clone()), reopened[1].clone()],
                &[(14, "Bedrock"), (12, "Gold")],
                &market
            ),
            vec![(14, BEST_CHEST_COLOR), (12, 0x80ffff00)]
        );
        view.opened = Some(Opened::None);
        assert_eq!(
            view.recommendations(&reopened[1..], &tiers[1..], &market),
            expected
        );
        view.opened = Some(Opened::One);
        view.suggestions.clear();
        assert!(
            view.recommendations(&reopened[1..], &tiers[1..], &market)
                .is_empty()
        );
    }

    #[test]
    fn an_open_run_without_history_keeps_the_opened_winner_and_second_profit() {
        use crate::croesus_runs::Opened;

        let mut market = Market::default();
        market.bazaar.insert(
            "DUNGEON_CHEST_KEY".into(),
            crate::economy::Bazaar {
                buy: Some(2_000.0),
                sell: Some(1_000.0),
            },
        );
        let profit = |value, cost| Profit {
            value,
            cost,
            missing: Vec::new(),
        };
        let tiers = [(11, "Bedrock"), (12, "Gold"), (13, "Emerald")];

        // The opened chest keeps its cost-free contents; the best remaining
        // chest is the yellow second even when its advertised cost is known.
        let mut view = View {
            opened: Some(Opened::One),
            claimed_tier: Some("Bedrock"),
            marked_open: vec![11],
            ..View::default()
        };
        assert_eq!(
            view.recommendations(
                &[
                    (11, profit(8_000.0, None)),
                    (12, profit(6_000.0, Some(0.0))),
                    (13, profit(1_500.0, Some(0.0))),
                ],
                &tiers,
                &market
            ),
            vec![(11, BEST_CHEST_COLOR), (12, 0x80ffff00)]
        );

        // Both opened chests are still visible in an old run: the more
        // profitable one stays green and the second one turns yellow.
        let mut view = View {
            opened: Some(Opened::Two),
            marked_open: vec![11, 12],
            ..View::default()
        };
        assert_eq!(
            view.recommendations(
                &[(11, profit(8_000.0, None)), (12, profit(6_000.0, None)),],
                &tiers[..2],
                &market
            ),
            vec![(11, BEST_CHEST_COLOR), (12, 0x80ffff00)]
        );

        // Without a profitable second chest only the opened winner is green.
        let mut view = View {
            opened: Some(Opened::One),
            claimed_tier: Some("Bedrock"),
            marked_open: vec![11],
            ..View::default()
        };
        assert_eq!(
            view.recommendations(
                &[
                    (11, profit(8_000.0, None)),
                    (12, profit(1_500.0, Some(0.0))),
                ],
                &tiers[..2],
                &market
            ),
            vec![(11, BEST_CHEST_COLOR)]
        );
    }

    #[test]
    fn opened_lore_does_not_become_an_unknown_reward() {
        let mut market = Market::default();
        market.bazaar.insert(
            "SHARD_THORN".into(),
            crate::economy::Bazaar {
                buy: Some(4_000.0),
                sell: Some(3_000.0),
            },
        );
        let lore = ["Contents", "Thorn Shard x2", "§aAlready opened!"].map(str::to_owned);
        assert!(already_opened(&lore));
        let p = croesus(&market, &lore, &Settings::default());
        assert_eq!(p.value, 6_000.0);
        assert_eq!(p.cost, None);
        assert!(
            !p.missing
                .iter()
                .any(|missing| missing.contains("Already opened"))
        );
    }

    #[test]
    fn both_views_use_bazaar_sell_and_count_shards_and_essence_once() {
        let mut m = Market::default();
        for (id, price) in [("ESSENCE_WITHER", 20.0), ("SHARD_THORN", 3_000.0)] {
            m.bazaar.insert(
                id.into(),
                crate::economy::Bazaar {
                    buy: Some(999_999.0),
                    sell: Some(price),
                },
            );
        }
        let lore = [
            "Contents",
            "Thorn Shard x3",
            "Wither Essence x50",
            "Cost: 2,000 Coins",
        ]
        .map(str::to_owned);
        let items = [
            (
                10,
                "Thorn Shard x3".into(),
                Some("SHARD_THORN".into()),
                3,
                vec![],
            ),
            (11, "Wither Essence".into(), None, 50, vec![]),
            (
                31,
                "Open Reward Chest".into(),
                None,
                1,
                vec!["Cost: 2,000 Coins".into()],
            ),
            (
                50,
                "Reroll Chest".into(),
                None,
                1,
                vec!["You already rerolled a chest!".into()],
            ),
        ];
        let settings = Settings::default();
        assert_eq!(croesus(&m, &lore, &settings).value, 8_000.0);
        assert_eq!(reward(&m, &items, &settings).label(), " +8,000 Coins");
        let settings = Settings {
            essence: false,
            ..settings
        };
        assert_eq!(reward(&m, &items, &settings).value, 7_000.0);
        assert_eq!(croesus(&m, &lore, &settings).value, 7_000.0);
    }

    #[test]
    fn croesus_cost_can_follow_contents_without_a_separator() {
        let lore = ["Contents:", "Unknown Drop", "Cost: 10,000 Coins"].map(str::to_owned);
        let p = croesus(&Market::default(), &lore, &Settings::default());
        assert_eq!(p.cost, Some(10_000.0));
        assert_eq!(p.value, -10_000.0);
        assert_eq!(p.missing, ["Unknown Drop"]);
        assert!(chest_name("Bedrock Chest"));
    }
}
