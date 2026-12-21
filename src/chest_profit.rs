//! Skyblocker ChestValue / CroesusProfit, restricted to dungeon rewards.
use crate::economy::{Market, Settings, coins};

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
        } else if self.value.abs() < 1000.0 {
            0xff555555
        } else if self.value > 0.0 {
            0xff00aa00
        } else {
            0xffff5555
        }
    }
    pub fn label(&self) -> String {
        format!(
            "Profit: {}{} Coins{}",
            if self.value > 0.0 { "+" } else { "" },
            coins(self.value),
            if self.complete() { "" } else { " (incomplete)" }
        )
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
    ["Wood", "Gold", "Diamond", "Emerald", "Obsidian", "Bedrock"]
        .contains(&name.strip_suffix(" Chest").unwrap_or(name))
}

fn worthless(id: &str) -> bool {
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
pub fn quantity(raw: &str) -> (String, u32) {
    let line = crate::clean_zone_text(raw).replace('✪', "");
    let line = line.trim();
    if let Some((name, n)) = line.rsplit_once(" x") {
        if let Ok(n) = n.replace(',', "").parse::<u32>() {
            return (name.trim().into(), n);
        }
    }
    (line.into(), 1)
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
}
fn coin_cost(raw: &str) -> Option<f64> {
    let clean = crate::clean_zone_text(raw);
    let s = clean.trim();
    if s == "FREE" || s == "Free" || s == "FREE!" {
        return Some(0.0);
    }
    s.strip_suffix(" Coins")?
        .replace(',', "")
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.0)
}
fn add_reward(p: &mut Profit, m: &Market, name: &str, count: u32, settings: &Settings) {
    if name.ends_with(" Essence") && !settings.essence {
        return;
    }
    let Some(id) = resolve_name(m, name) else {
        p.missing.push(name.into());
        return;
    };
    if worthless(&id) {
        return;
    }
    match m.sell(&id) {
        Some(price) => {
            p.value += price * f64::from(count);
            if m.stale(&id) {
                p.missing.push(format!("{name}: stale"));
            }
        }
        None => p.missing.push(name.into()),
    }
}
pub fn croesus(m: &Market, lore: &[String], settings: &Settings) -> Profit {
    let mut p = Profit {
        value: 0.0,
        cost: None,
        missing: vec![],
    };
    let mut contents = false;
    for raw in lore {
        let line = crate::clean_zone_text(raw);
        let line = line.trim();
        if matches!(line, "Contents" | "Contents:") {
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
        if !contents {
            if let Some(cost) = coin_cost(line) {
                p.cost = Some(cost);
            }
            continue;
        }
        let (mut name, count) = quantity(raw);
        if name == "[Lvl 1] Spirit" {
            name = if raw.contains("§5") {
                "LVL_1_EPIC_SPIRIT"
            } else {
                "LVL_1_LEGENDARY_SPIRIT"
            }
            .into();
        }
        add_reward(&mut p, m, &name, count, settings);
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
        if name.contains("Essence") || name.contains("Shard") {
            let (name, n) = quantity(name);
            add_reward(&mut p, m, &name, n, settings);
        } else if let Some(id) = id {
            if worthless(id) {
                continue;
            }
            match m.sell(id) {
                Some(price) => {
                    p.value += price * f64::from(*count);
                    if m.stale(id) {
                        p.missing.push(format!("{name}: stale"));
                    }
                }
                None => p.missing.push(name.clone()),
            }
        }
    }
    if settings.kismet && rerolled {
        if let Some(price) = m.sell("KISMET_FEATHER") {
            p.value -= price;
        } else {
            p.missing.push("Kismet Feather".into());
        }
    }
    if let Some(cost) = p.cost {
        p.value -= cost;
    }
    p
}
/// Rank the available net estimates. A missing reward price is shown as an
/// estimate on that chest; a missing opening cost makes it unrankable.
pub fn highlights(values: &[(usize, Profit)], m: &Market) -> Vec<(usize, u32)> {
    let mut ranked = values
        .iter()
        .filter(|(_, p)| p.cost.is_some())
        .collect::<Vec<_>>();
    ranked.sort_by(|(ai, a), (bi, b)| {
        b.value
            .total_cmp(&a.value)
            .then_with(|| b.complete().cmp(&a.complete()))
            .then(ai.cmp(bi))
    });
    let mut out = Vec::new();
    if let Some((slot, _)) = ranked.first() {
        out.push((*slot, 0x6000ff00));
    }
    if let (Some((slot, p)), Some(key)) = (ranked.get(1), m.sell("DUNGEON_CHEST_KEY")) {
        if p.complete() && p.value > key * 2.0 {
            out.push((*slot, 0x60ffff00));
        }
    }
    out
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
    values: Vec<(usize, mod_api::Text, u32)>,
    highlights: Vec<(usize, u32)>,
    single: Option<(String, u32)>,
}
impl View {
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
        let is_croesus = s.croesus && croesus_title(&title);
        let is_reward = s.profit && reward_title(&title);
        if !is_croesus && !is_reward {
            self.menu = None;
            self.stacks.clear();
            self.values.clear();
            self.highlights.clear();
            self.single = None;
            return;
        }
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let stamp = m.price_stamp();
        let options = [is_croesus, is_reward, s.essence, s.kismet];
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
            let reward_ready = is_reward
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
        let boxes = if self.values.is_empty() {
            Vec::new()
        } else {
            menu.slot_boxes(host).unwrap_or_default()
        };
        for &(index, color) in &self.highlights {
            if let Some(Some([x, y, w, h])) = boxes.get(index) {
                draw.fill([*x - 1.0, *y - 1.0, *w + 2.0, *h + 2.0], color);
            }
        }
        for (index, label, color) in &self.values {
            if let Some(Some([x, y, _, _])) = boxes.get(*index) {
                let _ = draw.gui_paint(&[
                    mod_api::GuiDraw::Push(vec![
                        mod_api::client::hud_layout::PoseOp::Translate(*x, *y + 12.0),
                        mod_api::client::hud_layout::PoseOp::Scale(0.5, 0.5),
                    ]),
                    mod_api::GuiDraw::Text {
                        text: label.clone(),
                        x: 0,
                        y: 0,
                        color: *color,
                        shadow: true,
                    },
                    mod_api::GuiDraw::Pop,
                ]);
            }
        }
        if let Some((label, color)) = &self.single {
            draw.text(
                label,
                [screen.rect[0], (screen.rect[1] - 12.0).max(0.0)],
                *color,
                true,
            );
        }
    }

    fn revalue(
        &mut self,
        host: &dyn mod_api::ClientHost,
        m: &Market,
        s: &Settings,
        [is_croesus, is_reward, _, _]: [bool; 4],
    ) {
        self.values.clear();
        self.single = None;
        let mut items = Vec::new();
        let mut values = Vec::new();
        for (i, stack) in &self.stacks {
            let name = crate::clean_zone_text(&stack.display_name_plain(host).unwrap_or_default());
            if !is_reward && !chest_name(&name) {
                continue;
            }
            let lore = stack
                .lore(host)
                .iter()
                .map(|t| t.plain())
                .collect::<Vec<_>>();
            if is_croesus && chest_name(&name) {
                values.push((*i, croesus(m, &lore, s)));
            }
            if is_reward {
                items.push((*i, name, crate::economy::api_id(stack), stack.count(), lore));
            }
        }
        if self.reward_ready {
            let profit = reward(m, &items, s);
            self.single = Some((profit.label(), profit.color()));
        }
        self.highlights = highlights(&values, m);
        self.values.extend(values.into_iter().map(|(slot, profit)| {
            (
                slot,
                mod_api::Text::literal(if profit.cost.is_none() {
                    "--".to_owned()
                } else if profit.complete() {
                    compact(profit.value)
                } else {
                    format!("~{}", compact(profit.value))
                }),
                profit.color(),
            )
        }));
    }
}
fn compact(n: f64) -> String {
    let sign = if n > 0.0 {
        "+"
    } else if n < 0.0 {
        "-"
    } else {
        ""
    };
    let n = n.abs();
    if n >= 1e9 {
        format!("{sign}{:.1}b", n / 1e9)
    } else if n >= 1e6 {
        format!("{sign}{:.1}m", n / 1e6)
    } else if n >= 1000.0 {
        format!("{sign}{:.0}k", n / 1000.0)
    } else {
        format!("{sign}{n:.0}")
    }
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
            ("Wither Essence".into(), 1000)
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
            vec![(11, 0x6000ff00)]
        );
        assert_eq!(p(999.0).color(), 0xff555555);
        let mut missing = p(9999.0);
        missing.missing.push("unknown".into());
        assert_eq!(
            highlights(&[(11, p(5000.0)), (12, missing.clone())], &m),
            vec![(12, 0x6000ff00)]
        );
        missing.cost = None;
        assert_eq!(
            highlights(&[(11, p(-5000.0)), (12, missing), (13, p(0.0))], &m),
            vec![(13, 0x6000ff00)]
        );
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
