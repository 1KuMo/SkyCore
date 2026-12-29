//! Passive readout for Thorn's Spirit Bear progress.

use mod_api::{ClientHost, DrawContext, LevelRef};
use serde_json::Value;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

// Positions of the scoreboard ring in the two fixed Thorn arenas (Odin 0.3.6).
// At y=77, each sea lantern represents one spirit killed in the current wave.
const F4_RING: [[i32; 2]; 25] = [
    [-3, 33],
    [-9, 31],
    [-16, 26],
    [-20, 20],
    [-23, 13],
    [-24, 6],
    [-24, 0],
    [-22, -7],
    [-18, -13],
    [-12, -19],
    [-5, -22],
    [1, -24],
    [8, -24],
    [14, -23],
    [21, -19],
    [27, -14],
    [31, -8],
    [33, -1],
    [34, 5],
    [33, 12],
    [31, 19],
    [27, 25],
    [20, 30],
    [14, 33],
    [7, 34],
];
const M4_RING: [[i32; 2]; 30] = [
    [-2, 33],
    [-7, 32],
    [-13, 28],
    [-17, 24],
    [-21, 18],
    [-23, 13],
    [-24, 7],
    [-24, 2],
    [-23, -4],
    [-21, -9],
    [-17, -14],
    [-12, -19],
    [-6, -22],
    [-1, -23],
    [5, -24],
    [10, -24],
    [16, -22],
    [21, -19],
    [27, -15],
    [30, -10],
    [32, -5],
    [34, 1],
    [34, 7],
    [33, 12],
    [31, 18],
    [28, 23],
    [23, 28],
    [18, 31],
    [12, 33],
    [7, 34],
];
const SAMPLE_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Clone, Debug)]
pub(super) struct Settings {
    thorn: bool,
    include_f4: bool,
    pub terracottas: bool,
    pub ticks: crate::odin_tick_timers::Settings,
    pub livid: crate::livid_helper::Settings,
}

impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        Self {
            thorn: value["thorn_counter"].as_bool().unwrap_or(false),
            include_f4: value["thorn_include_f4"].as_bool().unwrap_or(false),
            terracottas: value["terracotta_timer"].as_bool().unwrap_or(true),
            ticks: crate::odin_tick_timers::Settings::load(&value["odin_tick_timers"]),
            livid: crate::livid_helper::Settings::load(&value["livid_helper"]),
        }
    }

    fn ring(&self, floor: &str) -> Option<&'static [[i32; 2]]> {
        match floor {
            "M4" if self.thorn => Some(&M4_RING),
            "F4" if self.thorn && self.include_f4 => Some(&F4_RING),
            _ => None,
        }
    }
}

fn ring_kills<'a>(
    ring: &[[i32; 2]],
    mut block_id: impl FnMut([i32; 3]) -> Option<&'a str>,
) -> Option<usize> {
    let mut kills = 0;
    for &[x, z] in ring {
        match block_id([x, 77, z])? {
            "minecraft:sea_lantern" => kills += 1,
            "minecraft:coal_block" => {}
            _ => return None,
        }
    }
    Some(kills)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Waiting,
    Thorn,
    Ended,
}

#[derive(Default)]
pub(super) struct Tracker {
    phase: Phase,
    sample_after: Option<Instant>,
    value: Option<(usize, usize)>,
    text: String,
}

impl Tracker {
    pub(super) fn observe(&mut self, phase: Phase) {
        match (self.phase, phase) {
            (_, Phase::Waiting | Phase::Ended) | (Phase::Waiting, Phase::Thorn) => {
                self.phase = phase
            }
            _ => return,
        }
        self.sample_after = None;
        self.set_value(None);
    }

    pub(super) fn tick(
        &mut self,
        host: &dyn ClientHost,
        level: Option<LevelRef>,
        floor: &str,
        settings: &Settings,
        now: Instant,
    ) {
        let Some(level) = level else {
            self.observe(Phase::Waiting);
            return;
        };
        let Some(ring) = settings.ring(floor).filter(|_| self.phase == Phase::Thorn) else {
            self.sample_after = None;
            self.set_value(None);
            return;
        };
        if self.sample_after.is_some_and(|after| now < after) {
            return;
        }
        self.sample_after = Some(now + SAMPLE_INTERVAL);
        let killed = ring_kills(ring, |at| {
            level
                .block(host, at)
                .and_then(mod_api::__private::block_key_id)
        });
        self.set_value(killed.map(|killed| (killed, ring.len())));
    }

    fn set_value(&mut self, value: Option<(usize, usize)>) {
        if self.value == value {
            return;
        }
        self.value = value;
        self.text.clear();
        if let Some((killed, total)) = value {
            let _ = write!(self.text, "Spirit kills: {killed}/{total}");
        }
    }

    pub(super) fn draw(
        &self,
        host: &dyn ClientHost,
        level: Option<LevelRef>,
        draw: &mut dyn DrawContext,
    ) {
        if self.text.is_empty() || level != crate::dungeon_map_level(host) {
            return;
        }
        let [w, h] = draw.size();
        let x = (w - draw.text_width(&self.text)) * 0.5;
        draw.text(&self.text, [x, h * 0.25], 0xffffdf80, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thorn_ring_counts_the_current_wave_and_rejects_missing_or_foreign_blocks() {
        let settings = Settings::load(&serde_json::json!({"thorn_counter": true}));
        assert!(settings.ring("F4").is_none());
        assert!(settings.ring("M5").is_none());
        assert!(Settings::default().ring("M4").is_none());
        let both = Settings {
            include_f4: true,
            ..settings.clone()
        };
        assert_eq!(both.ring("F4").unwrap().len(), 25);
        let ring = settings.ring("M4").unwrap();
        assert_eq!(ring.len(), 30);
        assert_eq!(
            ring_kills(ring, |[x, y, z]| {
                assert_eq!(y, 77);
                Some(if [x, z] == ring[0] {
                    "minecraft:sea_lantern"
                } else {
                    "minecraft:coal_block"
                })
            }),
            Some(1),
        );
        assert_eq!(ring_kills(ring, |_| Some("minecraft:coal_block")), Some(0));
        assert_eq!(ring_kills(ring, |_| None), None);
        assert_eq!(ring_kills(ring, |_| Some("minecraft:air")), None);
    }
}
