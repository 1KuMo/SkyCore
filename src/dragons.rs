//! Passive M7 Wither Dragon tracking, matching Odin's enabled dragon overlay.
use super::*;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    pub timer: bool,
    pub boxes: bool,
    pub tracer: bool,
    pub title: bool,
    pub health: bool,
    pub hud: bool,
    pub hud_at: [f32; 2],
    pub hud_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            timer: true,
            boxes: true,
            tracer: true,
            title: true,
            health: true,
            hud: false,
            hud_at: [10.0, 10.0],
            hud_scale: 2.0,
        }
    }
}

impl Settings {
    pub(super) fn load(value: &serde_json::Value) -> Self {
        let mut out = Self::default();
        let Some(object) = value.as_object() else {
            return out;
        };
        let boolean = |key: &str, default: bool| {
            object
                .get(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(default)
        };
        let number = |key: &str, default: f32| {
            object
                .get(key)
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite())
                .map(|value| value as f32)
                .unwrap_or(default)
        };
        out.enabled = boolean("enabled", out.enabled);
        out.timer = boolean("timer", out.timer);
        out.boxes = boolean("boxes", out.boxes);
        out.tracer = boolean("tracer", out.tracer);
        out.title = boolean("title", out.title);
        out.health = boolean("health", out.health);
        out.hud = boolean("hud", out.hud);
        out.hud_at = [number("hud_x", 10.0), number("hud_y", 10.0)];
        out.hud_scale = number("hud_scale", 2.0).clamp(0.5, 4.0);
        out
    }
}

#[derive(Clone, Debug)]
pub(super) struct Dragon {
    pub id: u32,
    pub position: [f64; 3],
    pub color: u32,
    pub health: Option<f32>,
    pub max_health: Option<f32>,
    pub spawned: Instant,
    pub last_seen: Instant,
}

#[derive(Default)]
pub(super) struct Tracker {
    dragons: Vec<Dragon>,
    level: Option<mod_api::LevelRef>,
}

impl Tracker {
    pub(super) fn clear(&mut self) {
        self.dragons.clear();
        self.level = None;
    }

    pub(super) fn scan(&mut self, host: &dyn ClientHost, level: mod_api::LevelRef, now: Instant) {
        if self.level != Some(level) {
            self.dragons.clear();
            self.level = Some(level);
        }
        let Some(entities) = level.entities_in(host, [-500.0, 0.0, -500.0], [500.0, 256.0, 500.0])
        else {
            return;
        };
        let mut seen = HashSet::new();
        for entity in entities {
            let Some(kind) = entity.kind(host).map(|kind| kind.id(host)) else {
                continue;
            };
            let name = entity
                .name(host)
                .map(|name| clean_zone_text(&name).to_ascii_lowercase())
                .unwrap_or_default();
            if kind != "minecraft:ender_dragon" && !name.contains("dragon") {
                continue;
            }
            let Some(position) = entity.position(host) else {
                continue;
            };
            let id = entity.id();
            let color = dragon_color(&name);
            seen.insert(id);
            if let Some(dragon) = self.dragons.iter_mut().find(|dragon| dragon.id == id) {
                dragon.position = position;
                dragon.color = color;
                dragon.health = host.living(entity).and_then(|living| living.health(host));
                dragon.max_health = host
                    .living(entity)
                    .and_then(|living| living.max_health(host));
                dragon.last_seen = now;
            } else {
                self.dragons.push(Dragon {
                    id,
                    position,
                    color,
                    health: host.living(entity).and_then(|living| living.health(host)),
                    max_health: host
                        .living(entity)
                        .and_then(|living| living.max_health(host)),
                    spawned: now,
                    last_seen: now,
                });
            }
        }
        self.dragons.retain(|dragon| {
            seen.contains(&dragon.id)
                || now.saturating_duration_since(dragon.last_seen) < Duration::from_secs(2)
        });
    }

    pub(super) fn active(&self, now: Instant) -> Vec<Dragon> {
        self.dragons
            .iter()
            .filter(|dragon| {
                now.saturating_duration_since(dragon.last_seen) < Duration::from_secs(2)
            })
            .cloned()
            .collect()
    }
}

fn dragon_color(name: &str) -> u32 {
    if name.contains("red") {
        0xffff5555
    } else if name.contains("orange") {
        0xffffaa00
    } else if name.contains("purple") {
        0xffaa55ff
    } else if name.contains("green") {
        0xff55ff55
    } else if name.contains("blue") {
        0xff5555ff
    } else {
        0xffff5555
    }
}

pub(super) fn render(
    tracker: &Tracker,
    _host: &dyn ClientHost,
    player: [f64; 3],
    settings: &Settings,
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
    now: Instant,
    draw: &mut dyn mod_api::WorldDrawContext,
) {
    if !settings.enabled {
        return;
    }
    let dragons = tracker.active(now);
    if dragons.is_empty() {
        return;
    }
    for dragon in &dragons {
        let [x, y, z] = dragon.position;
        if settings.boxes {
            add_box(
                lines,
                quads,
                [x - 1.5, y - 1.0, z - 1.5],
                [x + 1.5, y + 3.0, z + 1.5],
                dragon.color,
                WorldDepth::ThroughWalls,
            );
        }
        if settings.tracer {
            lines.push(WorldLine::new(
                [player[0], player[1] + 1.0, player[2]],
                [x, y + 1.0, z],
                dragon.color,
                2.0,
                WorldDepth::ThroughWalls,
            ));
        }
        if settings.title {
            let mut label = String::from("Dragon");
            if settings.health {
                if let (Some(health), Some(max)) = (dragon.health, dragon.max_health) {
                    label.push_str(&format!(" {health:.0}/{max:.0}"));
                }
            }
            if settings.timer {
                label.push_str(&format!(
                    " {:.2}s",
                    now.saturating_duration_since(dragon.spawned).as_secs_f32()
                ));
            }
            let _ = draw.text(&WorldText::new(
                [x, y + 3.3, z],
                label,
                dragon.color,
                WorldDepth::ThroughWalls,
            ));
        }
    }
}

pub(super) fn hud(
    tracker: &Tracker,
    draw: &mut dyn mod_api::DrawContext,
    settings: &Settings,
    now: Instant,
) {
    if !settings.enabled || !settings.hud {
        return;
    }
    let dragons = tracker.active(now);
    if dragons.is_empty() {
        return;
    }
    let _ = draw.gui_paint(&[
        mod_api::GuiDraw::Push(vec![
            mod_api::client::hud_layout::PoseOp::Translate(settings.hud_at[0], settings.hud_at[1]),
            mod_api::client::hud_layout::PoseOp::Scale(settings.hud_scale, settings.hud_scale),
        ]),
        mod_api::GuiDraw::Text {
            text: Text::literal(format!("Dragons: {}", dragons.len())),
            x: 0,
            y: 0,
            color: 0xffff5555,
            shadow: false,
        },
        mod_api::GuiDraw::Pop,
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragon_names_use_distinct_odin_colors() {
        assert_eq!(dragon_color("red dragon"), 0xffff5555);
        assert_eq!(dragon_color("orange dragon"), 0xffffaa00);
        assert_eq!(dragon_color("purple dragon"), 0xffaa55ff);
        assert_eq!(dragon_color("green dragon"), 0xff55ff55);
        assert_eq!(dragon_color("blue dragon"), 0xff5555ff);
    }

    #[test]
    fn unknown_dragon_names_have_a_safe_default_color() {
        assert_eq!(dragon_color("wither dragon"), 0xffff5555);
    }
}
