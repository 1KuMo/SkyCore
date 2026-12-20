// SPDX-License-Identifier: LGPL-3.0-only
//! Equipped-pet HUD adapted from Skysoft 0.1.33 PetDisplayRenderer,
//! PetDisplayTextFormatter, PetItemOverlayRenderable, CircularLayoutRenderable.
use super::skysoft_hud::{color, enabled, number, place};
use super::skysoft_pet::{LevelProgress, Pet, Tracker};
use base64::{Engine, engine::general_purpose::STANDARD};
use mod_api::{ClientHost, DrawContext, GuiDraw, ItemKey, ItemStack, Text, text::TextContent};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn assets() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../data/skyblock_core/skysoft_pet_visuals.json"
        ))
        .expect("bundled Skysoft public pet models")
    })
}
pub(crate) fn stack(host: &dyn ClientHost, value: &Value) -> Option<ItemStack> {
    static KEYS: OnceLock<HashMap<String, ItemKey>> = OnceLock::new();
    let keys = KEYS.get_or_init(|| {
        host.item_keys()
            .into_iter()
            .filter_map(|key| mod_api::__private::item_key_id(key).map(|id| (id.to_owned(), key)))
            .collect()
    });
    // Not every renderer-only head/vanilla icon has a SkyBlock custom ID.
    // Do not invent custom_data merely to pass the market-entry parser.
    let entry = super::economy::entry_from_json(value).unwrap_or_else(|| super::economy::Entry {
        id: "renderer-only".into(),
        name: String::new(),
        material: value["id"].as_str().unwrap_or("").into(),
        lore: Vec::new(),
        components: value["components"].clone(),
        vanilla: true,
        tags: String::new(),
    });
    super::economy::icon(&entry, keys)
}
pub(crate) fn texture_head(host: &dyn ClientHost, texture: &str) -> Option<ItemStack> {
    if texture.is_empty() || texture.len() > 64 || !texture.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let encoded = STANDARD.encode(
        serde_json::to_vec(&json!({
            "textures":{"SKIN":{"url":format!("https://textures.minecraft.net/texture/{texture}")}}
        }))
        .ok()?,
    );
    stack(
        host,
        &json!({"id":"minecraft:player_head","components":{
            "minecraft:custom_name":{"text":"Pet"},
            "minecraft:profile":{"properties":[{"name":"textures","value":encoded}]}
        }}),
    )
}
#[derive(Default)]
pub(super) struct Renderer {
    model_key: String,
    frames: Vec<(ItemStack, u32)>,
    held_key: String,
    held: Option<ItemStack>,
    held_text: Option<String>,
}
fn short(value: f64) -> String {
    let value = value.trunc(); // Skysoft formats a long, not the fractional XP.
    let (suffix, divisor) = if value.abs() >= 1e9 {
        ("b", 1e9)
    } else if value.abs() >= 1e6 {
        ("m", 1e6)
    } else if value.abs() >= 1e3 {
        ("k", 1e3)
    } else {
        return format!("{value:.0}");
    };
    let n = value / divisor;
    let places = if n.abs() >= 100.0 { 0 } else { 1 };
    let rounded = if places == 0 {
        n.round_ties_even()
    } else {
        (n * 10.0).round_ties_even() / 10.0
    };
    let mut result = format!("{rounded:.places$}");
    if result.ends_with(".0") {
        result.truncate(result.len() - 2);
    }
    result + suffix
}
fn xp_pair(progress: &LevelProgress, settings: &Value) -> Option<String> {
    let (current, needed) = (progress.current?, progress.needed?);
    let separated = |v: f64| super::economy::coins(v.trunc());
    let (a, b) = match settings["xpFormat"].as_str().unwrap_or("DEFAULT") {
        "FORMATTED" => (short(current), short(needed)),
        "UNFORMATTED" => (separated(current), separated(needed)),
        _ => (separated(current), short(needed)),
    };
    let percentage = if enabled(settings, "nextLevelPercent") {
        let p = ((current / needed * 100.0).clamp(0.0, 100.0) * 10.0).round_ties_even() / 10.0;
        format!(" §7- §e{p:.1}%")
    } else {
        String::new()
    };
    Some(format!("§b{a}§9/§b{b}{percentage}"))
}
fn trim_initial_space(text: &mut Text) -> bool {
    if let TextContent::Literal(s) = &mut text.content {
        let mut chars = s.char_indices();
        while let Some((at, c)) = chars.next() {
            if c == '§' {
                chars.next();
                continue;
            }
            if c == ' ' {
                s.remove(at);
            }
            return true;
        }
    }
    text.children.iter_mut().any(trim_initial_space)
}
fn text_lines(
    pet: &Pet,
    progress: Option<&LevelProgress>,
    settings: &Value,
    held: Option<&str>,
) -> Vec<Text> {
    let Some(elements) = settings["enabledTexts"].as_array() else {
        return Vec::new();
    };
    elements
        .iter()
        .filter_map(|element| {
            let text = match element.as_str()? {
                "PET_NAME" => {
                    let mut text = pet.display.clone();
                    trim_initial_space(&mut text);
                    return Some(text);
                }
                "HELD_ITEM" => held.map(str::to_owned),
                "NEXT_LEVEL" => progress.and_then(|p| xp_pair(p, settings)),
                "TOTAL_XP" => progress
                    .and_then(|p| p.total)
                    .map(|xp| format!("§b{}", short(xp))),
                "OVERFLOW_XP" => progress
                    .filter(|p| p.needed.is_none())
                    .and_then(|p| p.current)
                    .filter(|xp| *xp > 0.0)
                    .map(|xp| format!("§7+§b{}", short(xp))),
                _ => None,
            }?;
            Some(Text::literal(text))
        })
        .collect()
}
/// Full-circle coverage from Skysoft's fragment equation, sampled as physical
/// pixel runs. The imported equipped-pet configuration has no arc/ring.
fn circle(draw: &mut dyn DrawContext, at: [f32; 2], diameter: f32, argb: u32, ratio: f32) {
    if argb >> 24 == 0 {
        return;
    }
    let ratio = ratio.clamp(0.5, 16.0);
    let size = (diameter * ratio).round().max(1.0) as i32;
    let r = size as f32 / 2.0;
    let inner = (r - 0.5).max(0.0);
    let coverage = |x: i32, y: i32| {
        let d = (x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2);
        let t = ((d - inner * inner) / (r * r - inner * inner).max(0.001)).clamp(0.0, 1.0);
        ((argb >> 24) as f32 * (1.0 - t * t * (3.0 - 2.0 * t))).round() as u32
    };
    for y in 0..size {
        let mut x = 0;
        while x < size {
            let alpha = coverage(x, y);
            let start = x;
            x += 1;
            while x < size && coverage(x, y) == alpha {
                x += 1;
            }
            if alpha > 0 {
                draw.fill(
                    [
                        at[0] + start as f32 / ratio,
                        at[1] + y as f32 / ratio,
                        (x - start) as f32 / ratio,
                        1.0 / ratio,
                    ],
                    (argb & 0xffffff) | (alpha << 24),
                );
            }
        }
    }
}
impl Renderer {
    fn prepare(
        &mut self,
        host: &dyn ClientHost,
        tracker: &Tracker,
        pet: &Pet,
        progress: &LevelProgress,
        c: &Value,
        now: Instant,
    ) {
        let evidence = tracker.visual(now);
        let skin = evidence.and_then(|v| v.skin.as_deref());
        let icon = &c["visual"]["equippedPet"]["icon"];
        let speed = number(icon, "skinAnimationSpeed", 1.0);
        let animated = enabled(icon, "skinAnimation") && speed > 0.0;
        let key = format!(
            "{}:{}:{:?}:{}:{}:{}",
            progress.internal_name,
            pet.identity.rarity.key(),
            pet.identity.skin_tag,
            skin.unwrap_or(""),
            animated,
            speed.to_bits()
        );
        if self.model_key != key {
            self.model_key = key;
            self.frames.clear();
            if let Some(skin) = skin {
                let animation = &assets()["animations"][skin];
                if let Some(textures) = animation["textures"].as_array() {
                    for (i, texture) in
                        textures
                            .iter()
                            .enumerate()
                            .take(if animated { usize::MAX } else { 1 })
                    {
                        let ticks = animation["ticksPerTexture"][i]
                            .as_u64()
                            .or_else(|| animation["ticks_per_texture"][i].as_u64())
                            .or_else(|| animation["ticks"].as_u64())
                            .unwrap_or(1);
                        let ticks = if animated {
                            (ticks as f32 / speed).round().max(1.0) as u32
                        } else {
                            1
                        };
                        if let Some(stack) = texture.as_str().and_then(|t| texture_head(host, t)) {
                            self.frames.push((stack, ticks));
                        }
                    }
                }
                if self.frames.is_empty() {
                    if let Some(stack) = stack(host, &assets()["items"][skin]) {
                        self.frames.push((stack, 1));
                    } else if let Some(e) = evidence {
                        self.frames.push((e.stack.clone(), 1));
                    }
                }
            } else if pet.identity.skin_tag.is_none() {
                if let Some(stack) = stack(
                    host,
                    &assets()["pets"][&progress.internal_name][pet.identity.rarity.key()],
                ) {
                    self.frames.push((stack, 1));
                }
            }
        }
        let held = pet
            .held_item
            .as_ref()
            .map(super::skysoft_pet::formatted)
            .unwrap_or_default();
        if self.held_key != held {
            self.held_key = held.clone();
            self.held = None;
            self.held_text = None;
            let constants: Value = serde_json::from_str(include_str!(
                "../data/skyblock_core/skysoft_pet_constants.json"
            ))
            .unwrap();
            let id = constants["data"]["pet_item_display_name_to_id"][&held]
                .as_str()
                .or_else(|| {
                    assets()["items"]
                        .as_object()?
                        .iter()
                        .find(|(_, model)| {
                            model["components"]["minecraft:custom_name"]["text"].as_str()
                                == Some(held.as_str())
                        })
                        .map(|(id, _)| id.as_str())
                });
            if let Some(id) = id {
                let model = &assets()["items"][id];
                self.held = stack(host, model);
                self.held_text = super::economy::entry_from_json(model).map(|e| e.name);
            }
            if self.held_text.is_none() && !held.is_empty() {
                self.held_text = Some(held);
            }
        }
    }
    pub fn render(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        c: &Value,
        tracker: &Tracker,
    ) {
        if !enabled(&c["general"], "enabled")
            || (enabled(&c["general"]["settings"], "hideInMenus") && host.screen_menu().is_some())
        {
            return;
        }
        let now = Instant::now();
        let Some(pet) = tracker.current(now) else {
            return;
        };
        let progress = tracker.resolved(now).map(|(_, p)| p);
        if let Some(progress) = progress {
            self.prepare(host, tracker, pet, progress, c, now);
        } else {
            self.frames.clear();
            self.model_key.clear();
            self.held = None;
            self.held_key.clear();
            self.held_text = pet
                .held_item
                .as_ref()
                .map(|t| super::clean_zone_text(&t.plain()).trim().to_owned());
        }
        let settings = &c["text"]["equippedPet"];
        let mut lines = text_lines(pet, progress, settings, self.held_text.as_deref());
        if progress.is_none() {
            lines.push(Text::literal("§cPet XP unavailable (rounded widget)"));
        }
        let visual = &c["visual"]["equippedPet"];
        let show_icon = enabled(&visual["icon"], "enabled") && !self.frames.is_empty();
        if pet.identity.skin_tag.is_some() && self.frames.is_empty() {
            lines.push(Text::literal("§cOpen Pets to resolve the active skin"));
        }
        let text_scale = number(settings, "textScale", 1.0).clamp(0.1, 10.0);
        let widths: Vec<_> = lines
            .iter()
            .map(|t| (draw.text_width(&t.plain()) * text_scale).ceil())
            .collect();
        let tw = widths.iter().copied().fold(0.0_f32, f32::max);
        let th = (lines.len() as f32 * 9.0 * text_scale).ceil();
        let icon_scale = number(&visual["icon"], "scale", 1.0).clamp(0.1, 10.0);
        let icon_size = (16.0 * icon_scale).round();
        let background = enabled(&visual["rarityBackground"], "enabled");
        let padding = if background {
            number(&visual["rarityBackground"]["customization"], "padding", 2.0).round()
        } else {
            0.0
        };
        let diameter = if show_icon {
            icon_size + 2.0 * padding
        } else {
            0.0
        };
        let location = settings["textLocation"].as_str().unwrap_or("RIGHT");
        let gap = if tw > 0.0 && diameter > 0.0 { 2.0 } else { 0.0 };
        let horizontal = matches!(location, "LEFT" | "RIGHT");
        let size = if horizontal {
            [tw + diameter + gap, th.max(diameter)]
        } else {
            [tw.max(diameter), th + diameter + gap]
        };
        let (at, scale) = place(&c["general"]["position"], draw.size(), size);
        let (at, scale) = crate::skysoft_layout::place("pet", draw.size(), size, at, scale);
        let screen = |p: [f32; 2]| [at[0] + p[0] * scale, at[1] + p[1] * scale];
        let (text_at, icon_at) = match location {
            "LEFT" => (
                [0.0, (size[1] - th) / 2.0],
                [tw + gap, (size[1] - diameter) / 2.0],
            ),
            "TOP" => (
                [(size[0] - tw) / 2.0, 0.0],
                [(size[0] - diameter) / 2.0, th + gap],
            ),
            "BOTTOM" => (
                [(size[0] - tw) / 2.0, diameter + gap],
                [(size[0] - diameter) / 2.0, 0.0],
            ),
            _ => (
                [diameter + gap, (size[1] - th) / 2.0],
                [0.0, (size[1] - diameter) / 2.0],
            ),
        };
        if show_icon {
            if background {
                let key = format!("{}Color", pet.identity.rarity.key().to_ascii_lowercase());
                let tint = color(
                    &visual["rarityBackground"]["customization"],
                    &key,
                    0x3a000000,
                );
                circle(
                    draw,
                    screen(icon_at),
                    diameter * scale,
                    tint,
                    super::settings_paint::viewport().2,
                );
            }
            let elapsed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
                / 50;
            let ticks: Vec<_> = self.frames.iter().map(|(_, ticks)| *ticks).collect();
            let index = frame_index(&ticks, elapsed);
            let head_at = [icon_at[0] + padding, icon_at[1] + padding];
            draw.item_stack(&self.frames[index].0, screen(head_at), icon_size * scale);
            if enabled(&visual["petItem"], "enabled")
                && let Some(held) = &self.held
            {
                let s = 16.0 * number(&visual["petItem"], "scale", 1.0).clamp(0.1, 10.0);
                let placement = visual["petItem"]["placement"]
                    .as_str()
                    .unwrap_or("BOTTOM_RIGHT");
                let x = if placement.contains("LEFT") {
                    0.0
                } else if placement.contains("RIGHT") {
                    icon_size
                } else {
                    icon_size / 2.0
                };
                let y = if placement.contains("TOP") {
                    0.0
                } else if placement.contains("BOTTOM") {
                    icon_size
                } else {
                    icon_size / 2.0
                };
                draw.item_stack(
                    held,
                    screen([head_at[0] + x - s / 2.0, head_at[1] + y - s / 2.0]),
                    s * scale,
                );
            }
        }
        for (i, text) in lines.into_iter().enumerate() {
            let dx = match settings["horizontalAlign"].as_str().unwrap_or("LEFT") {
                "CENTER" => (tw - widths[i]) / 2.0,
                "RIGHT" => tw - widths[i],
                _ => 0.0,
            };
            let p = screen([text_at[0] + dx, text_at[1] + i as f32 * 9.0 * text_scale]);
            use mod_api::client::hud_layout::PoseOp;
            // Poses are local to one extraction command buffer, not persistent
            // between DrawContext calls. Submit each text's complete pose.
            let _ = draw.gui_paint(&[
                GuiDraw::Push(vec![
                    PoseOp::Translate(p[0], p[1]),
                    PoseOp::Scale(scale * text_scale, scale * text_scale),
                ]),
                GuiDraw::Text {
                    text,
                    x: 0,
                    y: 0,
                    color: 0xffffffff,
                    shadow: true,
                },
                GuiDraw::Pop,
            ]);
        }
    }
}
fn frame_index(ticks: &[u32], elapsed: u64) -> usize {
    let total = ticks
        .iter()
        .map(|n| u64::from((*n).max(1)))
        .sum::<u64>()
        .max(1);
    let mut cursor = elapsed % total;
    for (i, ticks) in ticks.iter().enumerate() {
        if cursor < u64::from((*ticks).max(1)) {
            return i;
        }
        cursor -= u64::from((*ticks).max(1));
    }
    0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xp_text_matches_imported_format_and_drops_next_level_for_maxed_pets() {
        let progress = LevelProgress {
            internal_name: "ELEPHANT".into(),
            maximum_level: 100,
            total: Some(10000.0),
            current: Some(1234.9),
            needed: Some(20000.0),
        };
        let settings = json!({"xpFormat":"FORMATTED","nextLevelPercent":true});
        assert_eq!(
            xp_pair(&progress, &settings).as_deref(),
            Some("§b1.2k§9/§b20k §7- §e6.2%")
        );
        let maxed = LevelProgress {
            needed: None,
            ..progress
        };
        assert_eq!(xp_pair(&maxed, &settings), None);
        assert_eq!(short(123456.0), "123k");
        assert_eq!(short(1_500_000.0), "1.5m");
        assert_eq!(short(999.99), "999");
    }
    #[test]
    fn animation_uses_per_frame_ticks_and_repeats_at_the_full_cycle() {
        assert_eq!(
            (0..8)
                .map(|t| frame_index(&[2, 1, 3], t))
                .collect::<Vec<_>>(),
            vec![0, 0, 1, 2, 2, 2, 0, 0]
        );
    }
    #[test]
    fn personal_text_order_uses_real_widget_name_not_a_placeholder() {
        let values = [
            "Pet:",
            " §7[Lvl 2] §6Elephant",
            " §aGreen Bandana",
            " 15/730 XP",
        ];
        let super::super::skysoft_pet::Observation::Present(pet) =
            super::super::skysoft_pet::observe(
                &values.iter().map(|s| Text::literal(*s)).collect::<Vec<_>>(),
            )
        else {
            panic!("widget");
        };
        let c: Value =
            serde_json::from_str(include_str!("../data/skyblock_core/skysoft_hud.json")).unwrap();
        let lines = text_lines(
            &pet,
            pet.level_progress().as_ref(),
            &c["petDisplay"]["text"]["equippedPet"],
            Some("§aGreen Bandana"),
        );
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].plain(), "§7[Lvl 2] §6Elephant");
        assert_eq!(lines[1].plain(), "§b15§9/§b730 §7- §e2.1%");
        assert_eq!(lines[2].plain(), "§aGreen Bandana");
    }
    #[test]
    fn imported_models_use_real_head_profiles_and_animation_frames() {
        let head = &assets()["pets"]["ELEPHANT"]["LEGENDARY"];
        assert_eq!(head["id"], "minecraft:player_head");
        let encoded = head["components"]["minecraft:profile"]["properties"][0]["value"]
            .as_str()
            .unwrap();
        let profile: Value = serde_json::from_slice(&STANDARD.decode(encoded).unwrap()).unwrap();
        assert!(
            profile["textures"]["SKIN"]["url"]
                .as_str()
                .unwrap()
                .contains("textures.minecraft.net/texture/")
        );
        assert!(assets()["items"]["GREEN_BANDANA"].is_object());
        assert!(
            assets()["animations"]["PET_SKIN_ELEPHANT_COSMIC"]["textures"]
                .as_array()
                .unwrap()
                .len()
                > 1
        );
    }
}
