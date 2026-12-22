// SPDX-License-Identifier: GPL-3.0-only
use super::{
    Action, MUTED, TEXT, button, category_tab, centered, clean, contains, icon, item_text,
    neu_reference, number, reference_icon, sprite,
};
use crate::economy::coins;
use mod_api::{ClientHost, DrawContext, ItemStack, Text};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

const MINING: [u64; 10] = [
    0, 3_000, 12_000, 37_000, 97_000, 197_000, 347_000, 557_000, 847_000, 1_247_000,
];
const FORAGING: [u64; 8] = [0, 3_000, 12_000, 37_000, 97_000, 197_000, 347_000, 547_000];

pub(super) struct Tree {
    xp: Option<u64>,
    selected: usize,
    presets: [Option<Preset>; 5],
}

struct Preset {
    name: Option<String>,
    nodes: Value,
    ability: Option<String>,
}

impl Tree {
    pub(super) fn read(tree: &Value, kind: &str) -> Self {
        let selected = tree["selected_skill_tree_slot"][kind]
            .as_u64()
            .unwrap_or(1)
            .clamp(1, 5);
        Self {
            xp: number(&tree["experience"][kind]).map(|xp| xp as u64),
            selected: selected as usize - 1,
            presets: std::array::from_fn(|i| {
                let key = if i == 0 {
                    kind.to_owned()
                } else {
                    format!("{kind}_{}", i + 1)
                };
                Some(Preset {
                    name: tree[&key]["custom_name"]
                        .as_str()
                        .map(|name| clean(name, 32)),
                    nodes: tree["nodes"]
                        .get(&key)
                        .filter(|nodes| nodes.is_object())?
                        .clone(),
                    ability: tree["selected_ability"][&key].as_str().map(str::to_owned),
                })
            }),
        }
    }

    pub(super) fn level(&self, mining: bool) -> Option<usize> {
        let xp = self.xp?;
        let curve = if mining {
            MINING.as_slice()
        } else {
            FORAGING.as_slice()
        };
        Some(curve.partition_point(|&threshold| threshold <= xp))
    }
}

pub(super) fn category(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    mining: bool,
    selected: bool,
    mouse: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
    buttons: &mut Vec<([f32; 4], Action)>,
    tooltip: &mut Vec<Text>,
) {
    let (main, title, skull) = if mining {
        ("minecraft:diamond_pickaxe", "HotM Tree", "hotm")
    } else {
        ("minecraft:oak_wood", "HotF Tree", "hotf")
    };
    for (tree, label) in [(false, "Main"), (true, title)] {
        let rect = category_tab(
            host,
            draw,
            if tree { 64.0 } else { 42.0 },
            if tree { "" } else { main },
            selected == tree,
            mouse,
        );
        if tree {
            reference_icon(
                host,
                draw,
                heads,
                neu_reference()["skulls"][skull].as_str(),
                "minecraft:player_head",
                [rect[0] + 7.0, rect[1] + 2.0],
                16.0,
            );
        }
        if contains(rect, mouse) {
            *tooltip = vec![Text::literal(label)];
        }
        buttons.push((rect, Action::SkillTree(tree)));
    }
}

pub(super) fn draw(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    tree: &Tree,
    mining: bool,
    preset: Option<usize>,
    mouse: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
    buttons: &mut Vec<([f32; 4], Action)>,
    tooltip: &mut Vec<Text>,
) {
    static NODES: OnceLock<Value> = OnceLock::new();
    let nodes = NODES.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/skyblock_core/pv_skill_trees.json"))
            .expect("SkyBlockPv skill tree reference")
    });
    let (kind, skull, title) = if mining {
        ("mining", "hotm", "Heart of the Mountain")
    } else {
        ("foraging", "hotf", "Heart of the Forest")
    };
    let selected = preset.unwrap_or(tree.selected);
    for (i, preset) in tree.presets.iter().enumerate() {
        let rect = [237.0 + i as f32 * 22.0, 40.0, 20.0, 20.0];
        button(draw, rect, "", mouse);
        reference_icon(
            host,
            draw,
            heads,
            neu_reference()["skulls"][skull].as_str(),
            "minecraft:player_head",
            [rect[0] + 2.0, rect[1] + 2.0],
            16.0,
        );
        if i == selected {
            draw.fill([rect[0] + 2.0, rect[1] + 18.0, 16.0, 1.0], 0xffcba5ee);
        }
        if contains(rect, mouse) {
            *tooltip = vec![Text::literal(format!("Slot {}", i + 1))];
            if let Some(name) = preset.as_ref().and_then(|preset| preset.name.as_deref()) {
                tooltip.push(Text::literal(name));
            }
        }
        buttons.push((rect, Action::TreePreset(i)));
    }
    let Some(preset) = tree.presets[selected].as_ref() else {
        centered(draw, "No public preset data", 291.0, 110.0, MUTED);
        return;
    };
    centered(
        draw,
        preset.name.as_deref().unwrap_or(title),
        291.0,
        67.0,
        TEXT,
    );
    let top = if mining { 9 } else { 7 };
    for node in nodes[kind].as_array().into_iter().flatten() {
        let (Some(x), Some(y), Some(name)) = (
            node["location"][0].as_i64(),
            node["location"][1].as_i64(),
            node["name"].as_str(),
        ) else {
            continue;
        };
        let rect = [
            241.0 + x as f32 * 24.0,
            84.0 + (top - y) as f32 * 24.0,
            24.0,
            24.0,
        ];
        let id = node["id"].as_str().unwrap_or_default();
        let kind = node["type"].as_str().unwrap_or_default();
        let rank = preset.nodes[id].as_u64().filter(|&level| level > 0);
        let tier = tree.level(mining).map(|level| level as i64);
        let disabled = preset.nodes[format!("toggle_{id}")].as_bool() == Some(false);
        let active = preset.ability.as_deref() == Some(id);
        let maxed = rank
            .zip(node["max"].as_u64())
            .is_some_and(|(level, max)| level >= max);
        let at = [rect[0] + 4.0, rect[1] + 4.0];
        sprite(draw, "inventory/singular", rect, None, 24);
        icon(
            host,
            draw,
            match (kind, mining) {
                ("TIER", _) if tier.is_some_and(|tier| tier > y) => {
                    "minecraft:green_stained_glass_pane"
                }
                ("TIER", _) if tier == Some(y) => "minecraft:yellow_stained_glass_pane",
                ("TIER", _) => "minecraft:red_stained_glass_pane",
                ("CORE", true) if maxed => "minecraft:diamond_block",
                ("CORE", true) if rank == Some(1) => "minecraft:copper_block",
                ("CORE", true) if rank.is_some() => "minecraft:redstone_block",
                ("CORE", true) => "minecraft:bedrock",
                ("CORE", false) if maxed => "minecraft:oak_wood",
                ("CORE", false) if rank == Some(1) => "minecraft:stripped_birch_wood",
                ("CORE", false) if rank.is_some() => "minecraft:stripped_oak_wood",
                ("CORE", false) => "minecraft:stripped_pale_oak_wood",
                ("ABILITY", true) if active => "minecraft:emerald_block",
                ("ABILITY", true) if rank.is_some() => "minecraft:redstone_block",
                ("ABILITY", true) => "minecraft:coal_block",
                ("ABILITY", false) if active => "minecraft:oak_sapling",
                ("ABILITY", false) if rank.is_some() => "minecraft:cherry_sapling",
                ("ABILITY", false) => "minecraft:pale_oak_sapling",
                (_, true) if disabled => "minecraft:redstone",
                (_, true) if maxed => "minecraft:diamond",
                (_, true) if rank.is_some() => "minecraft:emerald",
                (_, true) => "minecraft:coal",
                (_, false) if disabled => "minecraft:stripped_mangrove_log",
                (_, false) if maxed => "minecraft:oak_log",
                (_, false) if rank.is_some() => "minecraft:stripped_oak_log",
                (_, false) => "minecraft:pale_oak_button",
            },
            at,
            16.0,
        );
        if let Some(rank) = rank.filter(|&level| level > 1) {
            let label = rank.to_string();
            draw.text(
                &label,
                [rect[0] + 22.0 - draw.text_width(&label), rect[1] + 14.0],
                TEXT,
                true,
            );
        }
        if contains(rect, mouse) {
            *tooltip = vec![item_text(host, &format!("§e{name}"))];
            if kind == "TIER" {
                if let Some(xp) = tree.xp {
                    tooltip.push(Text::literal(format!("Total XP: {}", coins(xp as f64))));
                }
            } else {
                let status = match rank {
                    Some(level) => format!("Level {level}"),
                    None => "Locked".into(),
                };
                tooltip.push(Text::literal(if active {
                    format!("{status} · Selected")
                } else if disabled {
                    format!("{status} · Disabled")
                } else {
                    status
                }));
            }
            if let Some(rewards) = node["rewards"].as_array() {
                tooltip.extend(rewards.iter().filter_map(Value::as_str).map(|reward| {
                    let mut tag = false;
                    let text: String = reward
                        .chars()
                        .filter(|&ch| match ch {
                            '<' => {
                                tag = true;
                                false
                            }
                            '>' => {
                                tag = false;
                                false
                            }
                            _ => !tag,
                        })
                        .collect();
                    Text::literal(text)
                }));
            }
        }
    }
}
