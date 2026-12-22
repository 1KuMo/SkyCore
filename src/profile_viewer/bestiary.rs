// SPDX-License-Identifier: GPL-3.0-only
use super::{
    Action, GOLD, MUTED, TEXT, button, centered, contains, icon, item_text, number, reference_icon,
    sprite,
};
use crate::economy::coins;
use mod_api::{ClientHost, DrawContext, ItemStack, Text};
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

pub(super) struct Bestiary {
    kills: Option<HashMap<String, u64>>,
    tiers: usize,
    possible: usize,
    maxed: usize,
}

fn categories() -> &'static [Value] {
    static DATA: OnceLock<Vec<Value>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/skyblock_core/pv_bestiary.json"))
            .expect("SkyBlockPv bestiary reference")
    })
}

fn groups(category: &Value) -> &[Value] {
    category["groups"]
        .as_array()
        .map_or_else(|| std::slice::from_ref(category), Vec::as_slice)
}

fn mobs(group: &Value) -> impl Iterator<Item = &Value> {
    group["mobs"].as_array().into_iter().flatten()
}

fn milestones(mob: &Value) -> impl Iterator<Item = u64> + '_ {
    mob["kills"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
}

impl Bestiary {
    pub(super) fn read(data: &Value) -> Self {
        let kills = data["kills"].as_object().or_else(|| {
            data.as_object()
                .filter(|data| data.keys().any(|key| key.starts_with("kills_")))
        });
        let mut result = Self {
            kills: kills.map(|kills| {
                kills
                    .iter()
                    .filter_map(|(id, count)| {
                        Some((
                            id.trim_start_matches("kills_").to_owned(),
                            number(count)? as u64,
                        ))
                    })
                    .collect()
            }),
            tiers: 0,
            possible: 0,
            maxed: 0,
        };
        for mob in categories().iter().flat_map(groups).flat_map(mobs) {
            let Some(kills) = result.kills(mob) else {
                break;
            };
            let possible = milestones(mob).count();
            let tiers = milestones(mob)
                .take_while(|&target| kills >= target)
                .count();
            result.tiers += tiers;
            result.possible += possible;
            result.maxed += usize::from(possible != 0 && tiers == possible);
        }
        result
    }

    fn kills(&self, mob: &Value) -> Option<u64> {
        let kills = self.kills.as_ref()?;
        Some(
            mob["ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|id| kills.get(id).copied())
                .fold(0, u64::saturating_add),
        )
    }
}

pub(super) fn pages() -> usize {
    categories().iter().map(|cat| groups(cat).len()).sum()
}

fn draw_icon(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    entry: &Value,
    heads: &mut HashMap<String, Option<ItemStack>>,
    at: [f32; 2],
) {
    reference_icon(
        host,
        draw,
        heads,
        entry["texture"].as_str(),
        entry["item"].as_str().unwrap_or("minecraft:player_head"),
        at,
        16.0,
    );
}

pub(super) fn draw(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    data: &Bestiary,
    page: usize,
    mouse: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
    buttons: &mut Vec<([f32; 4], Action)>,
    tooltip: &mut Vec<Text>,
) {
    if data.kills.is_none() {
        centered(draw, "No public bestiary data", 291.0, 60.0, MUTED);
        return;
    }
    let maxed = data.possible != 0 && data.tiers >= data.possible;
    let level = format!("Bestiary Level: {}.{}", data.tiers / 10, data.tiers % 10);
    icon(host, draw, "minecraft:writable_book", [214.0, 41.0], 16.0);
    centered(draw, &level, 291.0, 40.0, TEXT);
    super::panels::progress_bar(
        draw,
        [241.0, 54.0],
        100.0,
        if maxed {
            1.0
        } else {
            (data.tiers % 10) as f32 / 10.0
        },
        maxed,
    );
    if contains([211.0, 38.0, 135.0, 23.0], mouse) {
        *tooltip = vec![
            Text::literal(level),
            Text::literal(format!("Tiers: {}/{}", data.tiers, data.possible)),
            Text::literal(format!("Mobs Maxed: {}", data.maxed)),
        ];
    }
    let mut first_page = 0;
    let mut selected = None;
    for (i, category) in categories().iter().enumerate() {
        let entries = groups(category);
        let active = (first_page..first_page + entries.len()).contains(&page);
        let rect = [51.0 + i as f32 * 23.0, 69.0, 22.0, 22.0];
        button(draw, rect, "", mouse);
        draw_icon(host, draw, category, heads, [rect[0] + 3.0, rect[1] + 3.0]);
        if active {
            draw.fill([rect[0] + 3.0, rect[1] + 20.0, 16.0, 1.0], GOLD);
            selected = Some((entries, first_page));
        }
        if contains(rect, mouse) {
            *tooltip = category["name"]
                .as_str()
                .map(Text::literal)
                .into_iter()
                .collect();
        }
        buttons.push((rect, Action::SelectPage(first_page)));
        first_page += entries.len();
    }
    let Some((entries, start)) = selected else {
        return;
    };
    if entries.len() > 1 {
        for (i, group) in entries.iter().enumerate() {
            let x = 291.0 - entries.len() as f32 * 12.0 + i as f32 * 24.0;
            let rect = [x, 97.0, 22.0, 22.0];
            button(draw, rect, "", mouse);
            draw_icon(host, draw, group, heads, [x + 3.0, 100.0]);
            if contains(rect, mouse) {
                *tooltip = group["name"]
                    .as_str()
                    .map(Text::literal)
                    .into_iter()
                    .collect();
            }
            buttons.push((rect, Action::SelectPage(start + i)));
        }
    }
    let group = &entries[page - start];
    if let Some(name) = group["name"].as_str() {
        centered(draw, name, 291.0, 127.0, MUTED);
    }
    for (i, mob) in mobs(group).enumerate() {
        let rect = [
            195.0 + (i % 8) as f32 * 24.0,
            143.0 + (i / 8) as f32 * 24.0,
            24.0,
            24.0,
        ];
        let at = [rect[0] + 4.0, rect[1] + 4.0];
        let kills = data.kills(mob).unwrap_or_default();
        let tier = milestones(mob)
            .take_while(|&target| kills >= target)
            .count();
        let possible = milestones(mob).count();
        sprite(draw, "inventory/singular", rect, None, 24);
        if kills == 0 {
            icon(host, draw, "minecraft:gray_dye", at, 16.0);
        } else {
            draw_icon(host, draw, mob, heads, at);
        }
        let label = tier.to_string();
        let color = if tier == possible && possible > 0 {
            GOLD
        } else {
            TEXT
        };
        draw.text(
            &label,
            [rect[0] + 22.0 - draw.text_width(&label), rect[1] + 14.0],
            color,
            true,
        );
        if contains(rect, mouse) {
            *tooltip = mob["name"]
                .as_str()
                .map(|name| item_text(host, name))
                .into_iter()
                .collect();
            tooltip.push(Text::literal(format!("Level: {tier}/{possible}")));
            tooltip.push(Text::literal(format!("Kills: {}", coins(kills as f64))));
            if let Some(next) = milestones(mob).nth(tier) {
                tooltip.push(Text::literal(format!(
                    "Next Level: {} / {}",
                    coins(kills as f64),
                    coins(next as f64)
                )));
            }
        }
    }
}
