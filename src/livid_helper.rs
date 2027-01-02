// SPDX-License-Identifier: BSD-3-Clause
//! Odin Fabric 0.3.6's wool-based F5/M5 Livid Solver.

use super::*;
use mod_api::{DrawContext, GuiDraw, LevelRef, client::hud_layout::PoseOp};
use serde_json::Value;

pub const WOOL: [i32; 3] = [5, 108, 43];
pub(super) const POSITION: [f32; 3] = [10.0, 10.0, 2.0];
static TARGET: Mutex<Option<(LevelRef, &'static str)>> = Mutex::new(None);
static BLIND: AtomicBool = AtomicBool::new(false);

pub fn observe_blindness(blind: bool) {
    BLIND.store(blind, Ordering::Relaxed);
}

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    timer: bool,
    color: u32,
    position: [f32; 3],
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        let number = |key: &str, fallback| value[key].as_f64().map_or(fallback, |n| n as f32);
        Self {
            enabled: value["enabled"].as_bool().unwrap_or(true),
            timer: value["timer"].as_bool().unwrap_or(false),
            color: value["color"]
                .as_str()
                .and_then(|value| u32::from_str_radix(value.trim_start_matches('#'), 16).ok())
                .unwrap_or(0xffff5555),
            position: [
                number("x", POSITION[0]),
                number("y", POSITION[1]),
                number("scale", POSITION[2]).clamp(0.2, 5.0),
            ],
        }
    }
}

fn clone_name(block: &str) -> Option<&'static str> {
    match block {
        "minecraft:white_wool" => Some("Vendetta Livid"),
        "minecraft:magenta_wool" => Some("Crossed Livid"),
        "minecraft:yellow_wool" => Some("Arcade Livid"),
        "minecraft:lime_wool" => Some("Smile Livid"),
        "minecraft:gray_wool" => Some("Doctor Livid"),
        "minecraft:purple_wool" => Some("Purple Livid"),
        "minecraft:blue_wool" => Some("Scream Livid"),
        "minecraft:green_wool" => Some("Frog Livid"),
        "minecraft:red_wool" => Some("Hockey Livid"),
        _ => None,
    }
}

pub fn observe_wool(level: LevelRef, block: &str) {
    *TARGET.lock().unwrap() = clone_name(block).map(|name| (level, name));
}

pub(super) fn reset() {
    *TARGET.lock().unwrap() = None;
}

pub(super) fn render(
    host: &dyn ClientHost,
    level: LevelRef,
    settings: &Settings,
    candidates: &boss_overlays::Candidates,
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
) {
    let target = *TARGET.lock().unwrap();
    let Some((observed, name)) = target else {
        return;
    };
    if observed != level || BLIND.load(Ordering::Relaxed) {
        return;
    }
    for entity in candidates.entities(host, level) {
        if entity
            .kind(host)
            .is_some_and(|kind| kind.id(host) == "minecraft:player")
            && entity
                .name(host)
                .is_some_and(|raw| clean_zone_text(&raw).trim() == name)
            && let Some([min, max]) = entity.bounding_box(host)
        {
            add_box(
                lines,
                quads,
                min,
                max,
                settings.color,
                WorldDepth::ThroughWalls,
            );
            break;
        }
    }
}

pub(super) fn hud(draw: &mut dyn DrawContext, level: LevelRef, settings: &Settings) {
    if !settings.enabled || !settings.timer {
        return;
    }
    let Some(ticks) = odin_tick_timers::livid_ticks(level) else {
        return;
    };
    let mut label = Text::literal("Livid: ");
    label.style.color = Some("aqua".into());
    let mut value = Text::literal(format!("{ticks}t"));
    value.style.color = Some(
        match ticks {
            261.. => "green",
            131..=260 => "yellow",
            _ => "red",
        }
        .into(),
    );
    let [x, y, scale] = settings.position;
    let _ = draw.gui_paint(&[
        GuiDraw::Push(vec![PoseOp::Translate(x, y), PoseOp::Scale(scale, scale)]),
        GuiDraw::Text {
            text: label.append(value),
            x: 0,
            y: 0,
            color: u32::MAX,
            shadow: true,
        },
        GuiDraw::Pop,
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_odin_wool_colors_identify_clones() {
        assert_eq!(clone_name("minecraft:purple_wool"), Some("Purple Livid"));
        assert_eq!(clone_name("minecraft:magenta_wool"), Some("Crossed Livid"));
        assert_eq!(clone_name("minecraft:green_wool"), Some("Frog Livid"));
        assert_eq!(clone_name("minecraft:lime_wool"), Some("Smile Livid"));
        assert_eq!(clone_name("minecraft:black_wool"), None);
    }
}
