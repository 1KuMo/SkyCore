//! Passive readouts for Thorn's Spirit Bear progress and Sadan's first phase.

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
const INTEREST_SECONDS: f32 = 120.0;

#[derive(Clone, Debug, Default)]
pub(super) struct Settings {
    thorn: bool,
    include_f4: bool,
    terracottas: bool,
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        Self {
            thorn: value["thorn_counter"].as_bool().unwrap_or(false),
            include_f4: value["thorn_include_f4"].as_bool().unwrap_or(false),
            terracottas: value["terracotta_timer"].as_bool().unwrap_or(false),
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

fn interest_seconds(title: &str, progress: f32) -> Option<u64> {
    let (owner, label) = title.trim().split_once(['\'', '’'])?;
    (owner.eq_ignore_ascii_case("Sadan")
        && ["s Interest Meter", "s Interest Level", "s Interest"]
            .iter()
            .any(|expected| label.eq_ignore_ascii_case(expected))
        && (0.0..=1.0).contains(&progress))
    .then(|| (INTEREST_SECONDS * progress).round() as u64)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Waiting,
    Thorn,
    Terracottas(Option<Instant>),
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Readout {
    Spirits { killed: usize, total: usize },
    Interest(u64),
    Elapsed(u64),
}

#[derive(Default)]
pub(super) struct Tracker {
    phase: Phase,
    sample_after: Option<Instant>,
    saw_interest: bool,
    value: Option<Readout>,
    text: String,
}

impl Tracker {
    pub(super) fn observe(&mut self, phase: Phase) {
        match (self.phase, phase) {
            (_, Phase::Waiting) => {
                self.phase = Phase::Waiting;
                self.saw_interest = false;
            }
            (_, Phase::Ended)
            | (Phase::Waiting, Phase::Thorn | Phase::Terracottas(_))
            | (Phase::Terracottas(None), Phase::Terracottas(Some(_))) => self.phase = phase,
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
        let ring = settings.ring(floor).filter(|_| self.phase == Phase::Thorn);
        let sadan = settings.terracottas
            && matches!(floor, "F6" | "M6")
            && matches!(self.phase, Phase::Waiting | Phase::Terracottas(_));
        if ring.is_none() && !sadan {
            self.sample_after = None;
            self.set_value(None);
            return;
        }
        if self.sample_after.is_some_and(|after| now < after) {
            return;
        }
        self.sample_after = Some(now + SAMPLE_INTERVAL);
        if let Some(ring) = ring {
            let killed = ring_kills(ring, |at| {
                level
                    .block(host, at)
                    .and_then(mod_api::__private::block_key_id)
            });
            self.set_value(killed.map(|killed| Readout::Spirits {
                killed,
                total: ring.len(),
            }));
        } else {
            let interest = host.client_session().client_boss_bars().and_then(|bars| {
                bars.into_iter().find_map(|bar| {
                    let name = crate::hud_parsing::clean_zone_text(&bar.name.plain());
                    interest_seconds(&name, bar.progress)
                })
            });
            self.update_terracottas(interest, now);
        }
    }

    fn update_terracottas(&mut self, interest: Option<u64>, now: Instant) {
        if let Some(seconds) = interest {
            // A named server bar is also evidence of the phase if chat was missed.
            if self.phase == Phase::Waiting {
                self.phase = Phase::Terracottas(None);
            }
            self.saw_interest = true;
            self.set_value(Some(Readout::Interest(seconds)));
        } else if let Phase::Terracottas(Some(start)) = self.phase
            && !self.saw_interest
        {
            self.set_value(Some(Readout::Elapsed(
                now.saturating_duration_since(start).as_secs(),
            )));
        } else {
            self.set_value(None);
        }
    }

    fn set_value(&mut self, value: Option<Readout>) {
        if self.value == value {
            return;
        }
        self.value = value;
        self.text.clear();
        match value {
            Some(Readout::Spirits { killed, total }) => {
                let _ = write!(self.text, "Spirit kills: {killed}/{total}");
            }
            Some(Readout::Interest(seconds)) => {
                let _ = write!(
                    self.text,
                    "Terracottas: ~{}:{:02} left",
                    seconds / 60,
                    seconds % 60
                );
            }
            Some(Readout::Elapsed(seconds)) => {
                let _ = write!(
                    self.text,
                    "Terracottas: {}:{:02} elapsed",
                    seconds / 60,
                    seconds % 60
                );
            }
            None => {}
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

    #[test]
    fn terracotta_countdown_follows_server_progress_and_never_extends_a_finished_phase() {
        assert_eq!(interest_seconds("Sadan’s Interest Meter", 0.5), Some(60));
        assert_eq!(interest_seconds("Sadan", 0.5), None);
        assert_eq!(interest_seconds("Sadan's Interest Meter", f32::NAN), None);

        let now = Instant::now();
        let mut tracker = Tracker::default();
        tracker.observe(Phase::Terracottas(Some(now)));
        tracker.observe(Phase::Terracottas(Some(now + Duration::from_secs(2))));
        tracker.update_terracottas(None, now + Duration::from_secs(3));
        assert_eq!(tracker.value, Some(Readout::Elapsed(3)));
        tracker.update_terracottas(Some(73), now);
        tracker.update_terracottas(Some(69), now);
        assert_eq!(tracker.value, Some(Readout::Interest(69)));
        tracker.update_terracottas(None, now);
        assert!(tracker.text.is_empty());
        tracker.observe(Phase::Ended);
        tracker.observe(Phase::Terracottas(Some(now)));
        assert_eq!(tracker.phase, Phase::Ended);
        tracker.observe(Phase::Waiting);
        assert_eq!(tracker.phase, Phase::Waiting);
        assert!(!tracker.saw_interest);
    }
}
