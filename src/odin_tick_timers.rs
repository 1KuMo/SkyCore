// SPDX-License-Identifier: BSD-3-Clause
//! Passive adaptation of Odin's TickTimers; only incoming server pings advance the clock.

use mod_api::{DrawContext, GuiDraw, LevelRef, Text, client::hud_layout::PoseOp};
use serde_json::Value;
use std::{
    sync::{LazyLock, Mutex},
    time::Instant,
};

const GOLDOR_PERIOD: u64 = 60;
// Match the timings in the reference Odin 0.2.2 client.
const GOLDOR_START: u64 = 104;
const PY_DELAY: u64 = 95;
const LIGHTNING_DELAY: u64 = 560;
const STORM_LENGTH: u64 = 540;
const FREEZE_DELAY: u64 = 160;
const FREEZE_WINDOW: u64 = 100;
const PAD_PERIOD: u64 = 20;
const TICK_MS: u64 = 50;

#[derive(Clone, Copy)]
pub(super) struct Timer {
    pub label: &'static str,
    pub key: &'static str,
    pub toggle: &'static str,
    pub layout: &'static str,
    enabled: bool,
    row: f32,
}

macro_rules! timer {
    ($key:literal, $label:literal, $enabled:literal, $row:literal) => {
        Timer {
            label: $label,
            key: $key,
            toggle: concat!("/boss_overlays/odin_tick_timers/", $key),
            layout: concat!("boss_overlays/odin_tick_timers/layout/", $key),
            enabled: $enabled,
            row: $row,
        }
    };
}

pub(super) const TIMERS: [Timer; 8] = [
    timer!("goldor", "Goldor Tick", true, 0.0),
    timer!("py", "Storm PY", true, 1.0),
    timer!("storm_pad", "Storm Pad", false, 2.0),
    timer!("storm_lightning", "Storm Lightning", false, 3.0),
    timer!("storm_ticks", "Storm Ticks", false, 4.0),
    timer!("fire_freeze", "Professor Fire Freeze", false, 5.0),
    timer!("server_lag", "Server Lag", false, 6.0),
    timer!("goldor_start", "Goldor Start", false, 7.0),
];

impl Timer {
    pub(super) fn position(self, value: &Value) -> [f32; 3] {
        let number = |value: &Value, key: &str, default| {
            value[key]
                .as_f64()
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let layout = &value["layout"][self.key];
        let old_scale = number(value, "scale", 1.0).clamp(0.2, 5.0);
        [
            number(layout, "x", number(value, "x", 12.0)),
            number(
                layout,
                "y",
                number(value, "y", 92.0) + self.row * 15.0 * old_scale,
            ),
            number(layout, "scale", old_scale).clamp(0.2, 5.0),
        ]
    }
}

#[derive(Clone, Debug)]
pub(super) struct Settings {
    enabled: bool,
    ticks: bool,
    symbol: bool,
    prefix: bool,
    visible: [bool; TIMERS.len()],
    positions: [[f32; 3]; TIMERS.len()],
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        let flag = |key: &str, default| value[key].as_bool().unwrap_or(default);
        Self {
            enabled: flag("enabled", true),
            ticks: flag("display_in_ticks", false),
            symbol: flag("show_symbol", true),
            prefix: flag("show_prefix", true),
            visible: TIMERS.map(|timer| flag(timer.key, timer.enabled)),
            positions: TIMERS.map(|timer| timer.position(value)),
        }
    }

    fn format(&self, ms: u64) -> String {
        if self.ticks {
            format!("{}{}", ms / TICK_MS, if self.symbol { "t" } else { "" })
        } else {
            format!(
                "{:.2}{}",
                ms as f64 / 1000.0,
                if self.symbol { "s" } else { "" }
            )
        }
    }
}

#[derive(Default)]
struct Clock {
    level: Option<LevelRef>,
    tick: u64,
    lag_base: Option<(u64, Instant)>,
    lag: u64,
    goldor_cycle: Option<u64>,
    goldor_start: Option<u64>,
    storm_start: Option<u64>,
    lightning: Option<u64>,
    py: Option<u64>,
    fire_freeze: Option<u64>,
}

impl Clock {
    fn scope(&mut self, level: Option<LevelRef>) {
        if self.level != level {
            *self = Self {
                level,
                ..Self::default()
            };
        }
    }

    fn ping(&mut self, now: Instant) {
        self.tick += 1;
        let (first_tick, first_time) = *self.lag_base.get_or_insert((self.tick, now));
        self.lag = (now.saturating_duration_since(first_time).as_millis() as u64)
            .saturating_sub((self.tick - first_tick) * TICK_MS);
    }

    fn chat(&mut self, line: &str) {
        match line.trim() {
            "[BOSS] Goldor: Who dares trespass into my domain?" => {
                self.goldor_cycle = Some(self.tick);
            }
            "The Core entrance is opening!" => {
                self.goldor_start = None;
                self.goldor_cycle = None;
            }
            "[BOSS] Storm: I should have known that I stood no chance." => {
                self.goldor_start = Some(self.tick + GOLDOR_START);
                self.storm_start = None;
            }
            "[BOSS] Storm: Pathetic Maxor, just like expected." => {
                self.storm_start = Some(self.tick);
                self.lightning = Some(self.tick + LIGHTNING_DELAY);
            }
            "[BOSS] Storm: ENERGY HEED MY CALL!"
            | "[BOSS] Storm: THUNDER LET ME BE YOUR CATALYST!" => {
                self.py.get_or_insert(self.tick + PY_DELAY);
            }
            "[BOSS] The Professor: Oh? You found my Guardians' one weakness?" => {
                self.fire_freeze = Some(self.tick + FREEZE_DELAY);
            }
            _ => {}
        }
    }

    fn reading(&self, timer: usize) -> Option<Reading> {
        let left = |end: Option<u64>| end?.checked_sub(self.tick);
        let cycle = |start: Option<u64>, period| {
            let elapsed = self.tick - start?;
            Some((period - elapsed % period) % period)
        };
        let value = match timer {
            0 => {
                let start = self.goldor_cycle?;
                let elapsed = self.tick - start;
                let ticks = if elapsed == 0 {
                    GOLDOR_PERIOD
                } else if elapsed > GOLDOR_PERIOD
                    && self
                        .goldor_start
                        .is_some_and(|end| end > start + GOLDOR_PERIOD)
                {
                    return None;
                } else {
                    cycle(Some(start), GOLDOR_PERIOD)?
                };
                Reading::ticks("Tick", ticks, GOLDOR_PERIOD)
            }
            1 => Reading::ticks("PY", left(self.py)?, PY_DELAY),
            2 => {
                let elapsed = self.tick - self.storm_start?;
                let ticks = if elapsed == 0 {
                    PAD_PERIOD
                } else {
                    cycle(self.storm_start, PAD_PERIOD)?
                };
                Reading::ticks("Pad", ticks, PAD_PERIOD)
            }
            3 => Reading::ticks("Lightning", left(self.lightning)?, LIGHTNING_DELAY),
            4 => Reading::ticks("Storm", self.tick - self.storm_start?, STORM_LENGTH),
            5 => {
                let n = left(self.fire_freeze)?;
                if n <= FREEZE_WINDOW {
                    return Some(Reading::UseFreeze);
                }
                Reading::ticks(
                    "Fire Freeze",
                    n - FREEZE_WINDOW,
                    FREEZE_DELAY - FREEZE_WINDOW,
                )
            }
            6 => Reading::Lag(self.lag_base.map(|_| self.lag)?),
            7 => Reading::ticks("Start", left(self.goldor_start)?, 100),
            _ => return None,
        };
        Some(value)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Reading {
    Timer {
        prefix: &'static str,
        ticks: u64,
        max: u64,
    },
    Lag(u64),
    UseFreeze,
}

impl Reading {
    fn ticks(prefix: &'static str, ticks: u64, max: u64) -> Self {
        Self::Timer { prefix, ticks, max }
    }

    fn text(self, settings: &Settings) -> Text {
        let (prefix, ms, color) = match self {
            Self::Timer { prefix, ticks, max } => (
                prefix,
                ticks * TICK_MS,
                if ticks * 100 >= max * 66 {
                    "green"
                } else if ticks * 100 >= max * 33 {
                    "gold"
                } else {
                    "red"
                },
            ),
            Self::Lag(ms) => (
                "Lag",
                ms,
                if ms < 1000 {
                    "green"
                } else if ms < 3000 {
                    "gold"
                } else {
                    "red"
                },
            ),
            Self::UseFreeze => return Text::literal("Use Fire Freeze"),
        };
        let styled = |value: String, color: &str| {
            let mut text = Text::literal(value);
            text.style.color = Some(color.into());
            text
        };
        let value = styled(settings.format(ms), color);
        if settings.prefix {
            let prefix_color = match prefix {
                "Tick" | "Lag" => "gray",
                "Start" => "green",
                "Fire Freeze" => "white",
                _ => "aqua",
            };
            styled(format!("{prefix}: "), prefix_color).append(value)
        } else {
            value
        }
    }
}

static CLOCK: LazyLock<Mutex<Clock>> = LazyLock::new(|| Mutex::new(Clock::default()));

pub(super) fn reset() {
    *CLOCK.lock().unwrap() = Clock::default();
}

pub fn server_ping(level: LevelRef, id: i32) {
    if id != 0 {
        let mut clock = CLOCK.lock().unwrap();
        clock.scope(Some(level));
        clock.ping(Instant::now());
    }
}

pub fn observed_chat(level: LevelRef, line: &str) {
    let line = crate::hud_parsing::borrow_clean_zone_text(line);
    let mut clock = CLOCK.lock().unwrap();
    clock.scope(Some(level));
    clock.chat(&line);
}

pub(super) fn hud(draw: &mut dyn DrawContext, settings: &Settings, level: LevelRef) {
    if !settings.enabled {
        return;
    }
    let readings = {
        let clock = CLOCK.lock().unwrap();
        if clock.level != Some(level) {
            return;
        }
        std::array::from_fn::<_, { TIMERS.len() }, _>(|index| {
            settings.visible[index]
                .then(|| clock.reading(index))
                .flatten()
        })
    };
    let mut commands = Vec::new();
    for (index, reading) in readings.into_iter().enumerate() {
        let Some(reading) = reading else { continue };
        let [x, y, scale] = settings.positions[index];
        commands.extend([
            GuiDraw::Push(vec![PoseOp::Translate(x, y), PoseOp::Scale(scale, scale)]),
            GuiDraw::Text {
                text: reading.text(settings),
                x: 0,
                y: 0,
                color: 0xffffffff,
                shadow: true,
            },
            GuiDraw::Pop,
        ]);
    }
    if !commands.is_empty() {
        let _ = draw.gui_paint(&commands);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goldor_countdown_cycles_and_clears_when_core_opens() {
        let mut clock = Clock::default();
        clock.chat("[BOSS] Storm: I should have known that I stood no chance.");
        assert_eq!(clock.reading(7), Some(Reading::ticks("Start", 104, 100)));
        assert_eq!(clock.reading(0), None);
        clock.tick = 64;
        clock.chat("[BOSS] Goldor: Who dares trespass into my domain?");
        assert_eq!(clock.reading(0), Some(Reading::ticks("Tick", 60, 60)));
        clock.tick = 65;
        assert_eq!(clock.reading(0), Some(Reading::ticks("Tick", 59, 60)));
        clock.tick = 124;
        assert_eq!(clock.reading(0), Some(Reading::ticks("Tick", 0, 60)));
        clock.tick = 125;
        assert_eq!(clock.reading(0), Some(Reading::ticks("Tick", 59, 60)));
        clock.chat("The Core entrance is opening!");
        assert_eq!(clock.reading(0), None);
        assert_eq!(clock.reading(7), None);
    }

    #[test]
    fn py_starts_once_and_only_counts_server_ticks() {
        let mut clock = Clock::default();
        clock.chat(" [BOSS] Storm: THUNDER LET ME BE YOUR CATALYST! ");
        assert_eq!(clock.reading(1), Some(Reading::ticks("PY", 95, 95)));
        clock.ping(Instant::now());
        clock.chat("[BOSS] Storm: ENERGY HEED MY CALL!");
        assert_eq!(clock.reading(1), Some(Reading::ticks("PY", 94, 95)));
        clock.tick = 95;
        assert_eq!(clock.reading(1), Some(Reading::ticks("PY", 0, 95)));
        clock.tick = 96;
        assert_eq!(clock.reading(1), None);
        assert_eq!(
            Settings::load(&Value::Null).visible,
            [true, true, false, false, false, false, false, false]
        );
    }

    #[test]
    fn timer_layout_overrides_do_not_move_other_timers() {
        let value = serde_json::json!({
            "x": 20, "y": 30, "scale": 2,
            "layout": {"py": {"x": 80, "y": 90, "scale": 3}}
        });
        let settings = Settings::load(&value);
        assert_eq!(settings.positions[0], [20.0, 30.0, 2.0]);
        assert_eq!(settings.positions[1], [80.0, 90.0, 3.0]);
        assert_eq!(settings.positions[2], [20.0, 90.0, 2.0]);
        assert_eq!(settings.format(95 * 50), "4.75s");
    }

    #[test]
    fn optional_storm_freeze_and_lag_timers_follow_their_own_boundaries() {
        let mut clock = Clock::default();
        let now = Instant::now();
        clock.ping(now);
        clock.chat("[BOSS] Storm: Pathetic Maxor, just like expected.");
        clock.ping(now + std::time::Duration::from_millis(150));
        assert_eq!(clock.reading(2), Some(Reading::ticks("Pad", 19, 20)));
        assert_eq!(
            clock.reading(3),
            Some(Reading::ticks("Lightning", 559, 560))
        );
        assert_eq!(clock.reading(4), Some(Reading::ticks("Storm", 1, 540)));
        assert_eq!(clock.reading(6), Some(Reading::Lag(100)));
        clock.chat("[BOSS] Storm: I should have known that I stood no chance.");
        assert_eq!(clock.reading(2), None);
        assert_eq!(clock.reading(4), None);
        clock.chat("[BOSS] The Professor: Oh? You found my Guardians' one weakness?");
        assert_eq!(
            clock.reading(5),
            Some(Reading::ticks("Fire Freeze", 60, 60))
        );
        clock.tick += 60;
        assert_eq!(clock.reading(5), Some(Reading::UseFreeze));
        clock.tick += 101;
        assert_eq!(clock.reading(5), None);
    }
}
