// SPDX-License-Identifier: GPL-3.0-only
//! Public pet data and the NEU pet grid. Reference tables: licenses/skyblockpv/.
use super::{
    ACCENT, Action, BODY, MUTED, TEXT, centered, contains, human, icon, item_text, slice, sprite,
    sprite_tinted,
};
use crate::economy::coins;
use mod_api::{ClientHost, DrawContext, ItemStack, Text};
use regex::{Captures, Regex};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

const RARITIES: [&str; 7] = [
    "DIVINE",
    "MYTHIC",
    "LEGENDARY",
    "EPIC",
    "RARE",
    "UNCOMMON",
    "COMMON",
];
const VIEWPORT: [f32; 4] = [5.0, BODY[1] + 5.0, 371.0, BODY[3] - 10.0];
const CELL: f32 = 22.0;
const STEP: f32 = 27.0;
const COLUMNS: usize = 13;

fn repo() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../data/skyblock_core/pv_pet_reference.json"
        ))
        .expect("bundled SkyBlockPv pet reference")
    })
}

pub(super) fn dye_texture(id: &str) -> Option<&'static str> {
    repo()["dyes"][id].as_str()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Progress {
    level: usize,
    next: f32,
    max: f32,
}

fn progress(kind: &str, tier: &str, exp: u64) -> Option<Progress> {
    let data = &repo()["levels"];
    let custom = &data["overwrites"][kind.to_ascii_lowercase()];
    let (curve, offset) = if custom["use_dragon_curve"].as_bool() == Some(true) {
        (&data["dragon_curve"], 0)
    } else {
        let offset = if custom["disable_rarity_offsets"].as_bool() == Some(true) {
            0
        } else {
            data["rarity_offsets_map"][tier].as_u64().unwrap_or(0) as usize
        };
        (&data["xp_curve"], offset)
    };
    let cap = custom["level_cap"].as_u64().unwrap_or(100) as usize;
    let curve = curve.as_array()?.get(offset..offset + cap - 1)?;
    let mut total = 0;
    let mut level = 1;
    let mut next = None;
    for cost in curve {
        let cost = cost.as_u64()?;
        if total + cost <= exp {
            level += 1;
        } else if next.is_none() && cost != 0 {
            next = Some((exp - total) as f32 / cost as f32);
        }
        total += cost;
    }
    Some(Progress {
        level,
        next: next.unwrap_or(1.0),
        max: (exp as f32 / total as f32).min(1.0),
    })
}

pub(super) struct Pet {
    id: String,
    kind: String,
    tier: &'static str,
    active: bool,
    xp: Option<u64>,
    progress: Option<Progress>,
    held: Option<String>,
    skin: Option<String>,
    candy: Option<u64>,
    texture: Option<String>,
    tooltip: Vec<String>,
}

fn rarity(raw: &str) -> &'static str {
    RARITIES
        .into_iter()
        .find(|&tier| tier.eq_ignore_ascii_case(raw))
        .unwrap_or(match raw {
            "SUPREME" => "DIVINE",
            "LEGENJERRY" => "LEGENDARY",
            "SPECIAL" => "SPECIAL",
            "VERY_SPECIAL" => "VERY_SPECIAL",
            "ULTIMATE" => "ULTIMATE",
            "ADMIN" | "UNOBTAINABLE" => "ADMIN",
            _ => "COMMON",
        })
}

fn tier_color(tier: &str) -> u32 {
    match tier {
        "DIVINE" => 0xff55ffff,
        "MYTHIC" => 0xffff55ff,
        "LEGENDARY" => 0xffffaa00,
        "EPIC" => 0xffaa00aa,
        "RARE" => 0xff5555ff,
        "UNCOMMON" => 0xff55ff55,
        "ULTIMATE" => 0xffaa0000,
        "SPECIAL" | "VERY_SPECIAL" | "ADMIN" => 0xffff5555,
        _ => 0xffffffff,
    }
}

fn promoted(tier: &'static str) -> &'static str {
    match tier {
        "COMMON" => "UNCOMMON",
        "UNCOMMON" => "RARE",
        "RARE" => "EPIC",
        "EPIC" => "LEGENDARY",
        "LEGENDARY" => "MYTHIC",
        "MYTHIC" => "DIVINE",
        _ => tier,
    }
}

fn stat(template: &Value, variable: &str, level: usize, held: Option<&str>) -> Option<String> {
    let values = &template["stats"][variable];
    let first = values[0].as_f64()?;
    let last = values[1].as_f64()?;
    let offset = template["offset"].as_u64().unwrap_or(0) as usize;
    let fraction = (level - 1).saturating_sub(offset).min(99) as f32 / 99.0;
    let value = ((first + f64::from(fraction) * (last - first)) * 10_000.0).floor() / 10_000.0;
    let value = held.map_or(value, |held| {
        let effect = &repo()["held_stats"][held]["pet_stats"][variable];
        match (effect[0].as_str(), effect[1].as_f64()) {
            (Some("+"), Some(amount)) => value + amount,
            (Some("-"), Some(amount)) => value - amount,
            (Some("*"), Some(amount)) => value * amount,
            (Some("/"), Some(amount)) if amount != 0.0 => value / amount,
            (Some("="), Some(amount)) => amount,
            _ => value,
        }
    });
    Some(
        format!("{value:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned(),
    )
}

fn substitute(text: &str, template: &Value, level: usize, held: Option<&str>) -> String {
    static VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([A-Za-z0-9_]+)\}").unwrap());
    VAR.replace_all(text, |matches: &Captures<'_>| {
        if &matches[1] == "LVL" {
            level.to_string()
        } else {
            stat(template, &matches[1], level, held).unwrap_or_else(|| matches[0].to_owned())
        }
    })
    .into_owned()
}

pub(super) fn from_api(data: &Value) -> Vec<Pet> {
    let mut pets = Vec::new();
    for value in data.as_array().into_iter().flatten().take(500) {
        let Some(kind) = value["type"]
            .as_str()
            .filter(|kind| !kind.is_empty() && kind.len() < 80)
        else {
            continue;
        };
        let tier = rarity(value["tier"].as_str().unwrap_or_default());
        let xp = value["exp"]
            .as_f64()
            .filter(|xp| xp.is_finite() && *xp >= 0.0 && *xp <= i64::MAX as f64)
            .map(|xp| xp as u64);
        let progress = xp.and_then(|xp| progress(kind, tier, xp));
        let held = value["heldItem"].as_str().filter(|id| id.len() < 100);
        let display_tier = if held == Some("PET_ITEM_TIER_BOOST") {
            promoted(tier)
        } else {
            tier
        };
        let template = repo()["pets"][kind]
            .get(display_tier)
            .unwrap_or(&repo()["pets"][kind][tier]);
        let skin = value["skin"]
            .as_str()
            .filter(|id| id.len() < 100)
            .map(|id| format!("PET_SKIN_{}", id.trim_start_matches("PET_SKIN_")));
        let skin_data = skin.as_deref().and_then(|id| repo()["skins"].get(id));
        let texture = skin_data
            .and_then(|data| data["texture"].as_str())
            .or_else(|| template["texture"].as_str())
            .map(str::to_owned);
        let mut tooltip = if let Some(level) = progress.map(|progress| progress.level) {
            let name = template["name"]
                .as_str()
                .map(|name| substitute(name, template, level, held))
                .unwrap_or_else(|| format!("[Lvl {level}] {}", human(kind)));
            let mut tooltip = vec![name];
            tooltip.extend(
                template["lore"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|line| substitute(line, template, level, held)),
            );
            tooltip
        } else {
            vec![human(kind)]
        };
        if skin.is_some() {
            let color = skin_data
                .and_then(|data| data["color"].as_str())
                .unwrap_or("d");
            tooltip[0].push_str(&format!(" §{color}✦"));
        }
        pets.push(Pet {
            id: kind.to_owned(),
            kind: human(kind),
            tier,
            xp,
            progress,
            active: value["active"].as_bool() == Some(true),
            held: held.map(str::to_owned),
            skin,
            candy: value["candyUsed"].as_u64().filter(|used| *used != 0),
            texture,
            tooltip,
        });
    }
    pets.sort_by(|a, b| {
        let rank = |tier| {
            RARITIES
                .iter()
                .position(|&rarity| rarity == tier)
                .map_or(0, |index| index + 1)
        };
        rank(a.tier)
            .cmp(&rank(b.tier))
            .then_with(|| {
                b.progress
                    .map(|progress| progress.level)
                    .cmp(&a.progress.map(|progress| progress.level))
            })
            .then_with(|| b.xp.cmp(&a.xp))
    });
    pets
}

impl Pet {
    pub(super) fn market_value(&self, market: &crate::economy::Market) -> Option<f64> {
        let id = format!("LVL_1_{}_{}", self.tier, self.id);
        let base = market.fresh_lowest_bin(&id);
        let extras = [self.held.as_deref(), self.skin.as_deref()]
            .into_iter()
            .flatten()
            .filter_map(|id| {
                market
                    .replacement(id)
                    .filter(|price| *price > 0.0 && !market.replacement_stale(id))
            });
        base.into_iter().chain(extras).reduce(|a, b| a + b)
    }
}

#[derive(Default)]
pub(super) struct View {
    selected: Option<usize>,
    scroll: f32,
    screen_viewport: Option<[f32; 4]>,
    max_scroll: f32,
    scrollbar_drag: Option<f32>,
}

impl View {
    pub(super) fn select(&mut self, index: usize) {
        self.selected = Some(index);
    }

    pub(super) fn scroll(&mut self, mouse: [f32; 2], amount: f64) {
        if amount.is_finite()
            && self
                .screen_viewport
                .is_some_and(|rect| contains(rect, mouse))
        {
            self.scroll = (self.scroll - amount as f32 * STEP).clamp(0.0, self.max_scroll);
        }
    }

    pub(super) fn press_scrollbar(&mut self, mouse: [f32; 2]) -> bool {
        let Some([x, y, w, h]) = self.screen_viewport else {
            return false;
        };
        if self.max_scroll <= 0.0
            || !contains(
                [x + w - w * 6.0 / VIEWPORT[2], y, w * 6.0 / VIEWPORT[2], h],
                mouse,
            )
        {
            return false;
        }
        let thumb = h * VIEWPORT[3] / (VIEWPORT[3] + self.max_scroll);
        let thumb_y = y + (h - thumb) * self.scroll / self.max_scroll;
        self.scrollbar_drag = Some(if (thumb_y..thumb_y + thumb).contains(&mouse[1]) {
            mouse[1] - thumb_y
        } else {
            thumb / 2.0
        });
        self.drag(mouse);
        true
    }

    pub(super) fn drag(&mut self, mouse: [f32; 2]) {
        if let (Some(offset), Some([_, y, _, h])) = (self.scrollbar_drag, self.screen_viewport)
            && self.max_scroll > 0.0
        {
            let thumb = h * VIEWPORT[3] / (VIEWPORT[3] + self.max_scroll);
            self.scroll = ((mouse[1] - y - offset) / (h - thumb)).clamp(0.0, 1.0) * self.max_scroll;
        }
    }

    pub(super) fn release(&mut self) {
        self.scrollbar_drag = None;
    }

    pub(super) fn draw(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        pets: &[Pet],
        heads: &mut HashMap<String, Option<ItemStack>>,
        mouse: [f32; 2],
        origin: [f32; 2],
        scale: f32,
        buttons: &mut Vec<([f32; 4], Action)>,
        tooltip: &mut Vec<Text>,
    ) {
        let [x, y, w, h] = VIEWPORT;
        self.screen_viewport = Some([
            origin[0] + x * scale,
            origin[1] + y * scale,
            w * scale,
            h * scale,
        ]);
        self.max_scroll = (pets.len().div_ceil(COLUMNS) as f32 * STEP - (STEP - CELL) - h).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
        let selected = self
            .selected
            .or_else(|| pets.iter().position(|pet| pet.active));
        if pets.is_empty() {
            centered(
                draw,
                "No public pets for this profile.",
                x + w / 2.0,
                y + 34.0,
                MUTED,
            );
        }
        let clipped = draw.push_clip(VIEWPORT).is_ok();
        for (index, pet) in pets.iter().enumerate() {
            let px = x + index.rem_euclid(COLUMNS) as f32 * STEP;
            let py = y + (index / COLUMNS) as f32 * STEP - self.scroll;
            let top = py.max(y);
            let bottom = (py + CELL).min(y + h);
            if bottom <= top || (!clipped && (top != py || bottom != py + CELL)) {
                continue;
            }
            let hit = [px, top, CELL, bottom - top];
            sprite_tinted(
                draw,
                "inventory/singular",
                [px, py, CELL, CELL],
                None,
                if selected == Some(index) {
                    0xff55ff55
                } else {
                    u32::MAX
                },
            );
            draw_head(
                host,
                draw,
                heads,
                pet.texture.as_deref(),
                [px + 3.0, py + 3.0],
            );
            if let Some(progress) = pet.progress {
                let label = progress.level.to_string();
                draw.text(
                    &label,
                    [px + 20.0 - draw.text_width(&label), py + 13.0],
                    tier_color(pet.tier),
                    true,
                );
            }
            if contains(hit, mouse) {
                *tooltip = pet
                    .tooltip
                    .iter()
                    .map(|line| item_text(host, line))
                    .collect();
            }
            buttons.push((hit, Action::Pet(index)));
        }
        if clipped {
            let _ = draw.pop_clip();
        }
        if self.max_scroll > 0.0 {
            let bar_h = h * h / (h + self.max_scroll);
            draw.fill([x + w - 4.0, y, 3.0, h], 0x66000000);
            draw.fill(
                [
                    x + w - 4.0,
                    y + self.scroll * (h - bar_h) / self.max_scroll,
                    3.0,
                    bar_h,
                ],
                0xff808080,
            );
        }
        pet_info(
            host,
            draw,
            heads,
            mouse,
            selected.and_then(|index| pets.get(index)),
            tooltip,
        );
    }
}

fn draw_head(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    heads: &mut HashMap<String, Option<ItemStack>>,
    texture: Option<&str>,
    pos: [f32; 2],
) {
    if let Some(texture) = texture
        && let Some(stack) = heads
            .entry(texture.to_owned())
            .or_insert_with(|| crate::skysoft_pet_render::texture_head(host, texture))
    {
        draw.item_stack(stack, pos, 16.0);
    } else {
        icon(host, draw, "minecraft:player_head", pos, 16.0);
    }
}

fn pet_info(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    heads: &mut HashMap<String, Option<ItemStack>>,
    mouse: [f32; 2],
    pet: Option<&Pet>,
    tooltip: &mut Vec<Text>,
) {
    let x = 381.0;
    let y = BODY[1] + 5.0;
    let mut rows = vec![(
        "Name",
        pet.map_or("Unknown", |pet| pet.kind.as_str()).to_owned(),
    )];
    if let Some(pet) = pet {
        if let Some(level) = pet.progress {
            rows.push(("Level", level.level.to_string()));
        }
        if let Some(xp) = pet.xp {
            rows.push(("Exp", coins(xp as f64)));
        }
        if let Some(progress) = pet.progress {
            if progress.max >= 1.0 {
                rows.push(("Progress Max", "Maxed".into()));
            } else {
                rows.push(("Progress Next", format!("{:.2}%", progress.next * 100.0)));
                rows.push(("Progress Max", format!("{:.2}%", progress.max * 100.0)));
            }
        }
        if let Some(candy) = pet.candy {
            rows.push(("Candy Used", candy.to_string()));
        }
    }
    let held = pet.and_then(|pet| pet.held.as_deref());
    slice(
        draw,
        "box/rounded_box_thin",
        [
            x,
            y,
            196.0,
            32.0 + rows.len() as f32 * 12.0 + if held.is_some() { 18.0 } else { 0.0 },
        ],
    );
    slice(draw, "box/title", [x, y, 196.0, 20.0]);
    centered(draw, "Info", x + 98.0, y + 6.0, TEXT);
    sprite(
        draw,
        "icon/item/clipboard",
        [x + 7.0, y + 5.0, 9.0, 9.0],
        None,
        9,
    );
    for (index, (label, value)) in rows.iter().enumerate() {
        draw.text(
            &format!("{label}: {value}"),
            [x + 10.0, y + 26.0 + index as f32 * 12.0],
            MUTED,
            true,
        );
    }
    if let Some(held) = held {
        let held_y = y + 26.0 + rows.len() as f32 * 12.0;
        draw.text("Held Item: ", [x + 10.0, held_y + 3.0], MUTED, true);
        let pos = [x + 13.0 + draw.text_width("Held Item: "), held_y];
        let data = &repo()["held_items"][held];
        if let Some(texture) = data["texture"].as_str() {
            draw_head(host, draw, heads, Some(texture), pos);
        } else if let Some(material) = data["material"].as_str() {
            if data["glint"].as_bool() == Some(true)
                && let Some(stack) = crate::skysoft_pet_render::stack(
                    host,
                    &serde_json::json!({
                        "id": material, "components": {"minecraft:enchantment_glint_override": true}
                    }),
                )
            {
                draw.item_stack(&stack, pos, 16.0);
            } else {
                icon(host, draw, material, pos, 16.0);
            }
        } else {
            draw.text(&human(held), pos, ACCENT, true);
        }
        if contains([pos[0], pos[1], 16.0, 16.0], mouse) {
            let name = data["name"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| human(held));
            *tooltip = vec![item_text(host, &name)];
            tooltip.extend(
                data["lore"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|line| item_text(host, line)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn public_xp_uses_reference_offsets_and_dragon_curves() {
        assert_eq!(progress("SHEEP", "COMMON", 100).unwrap().level, 2);
        assert_eq!(progress("SHEEP", "LEGENDARY", 100).unwrap().level, 1);
        assert_eq!(
            progress("GOLDEN_DRAGON", "LEGENDARY", 660).unwrap().level,
            2
        );
        assert_eq!(
            progress("ROSE_DRAGON", "LEGENDARY", 1_000_000_000)
                .unwrap()
                .level,
            200
        );
        assert_eq!(progress("BINGO", "LEGENDARY", 100).unwrap().level, 2);
    }

    #[test]
    fn pets_keep_active_skin_and_level_while_sorting_by_original_tier() {
        let pets = from_api(&json!([
            {"type":"ELEPHANT", "tier":"LEGENDARY", "exp":0, "active":true, "skin":"ELEPHANT_BLUE_PLUSHIE"},
            {"type":"SHEEP", "tier":"MYTHIC", "exp":1234},
            {"type":"TIGER", "tier":"RARE", "exp":400}
        ]));
        assert_eq!(pets[0].kind, "Sheep");
        assert!(pets[1].active);
        assert_eq!(
            pets[1].texture.as_deref(),
            repo()["skins"]["PET_SKIN_ELEPHANT_BLUE_PLUSHIE"]["texture"].as_str()
        );
        assert!(pets[1].tooltip[0].contains("[Lvl 1]"));
    }
}
