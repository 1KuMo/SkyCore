// SPDX-License-Identifier: BSD-3-Clause
//! Passive adaptation of Odin's TickTimers; only incoming server pings advance the clock.

use mod_api::{DrawContext, GuiDraw, LevelRef, Text, client::hud_layout::PoseOp};
use serde_json::Value;
use std::{
    sync::{LazyLock, Mutex},
    time::Instant,
};

const GOLDOR_PERIOD: u64 = 60;
const GOLDOR_START: u64 = 64;
const PY_DELAY: u64 = 55;
const LIGHTNING_DELAY: u64 = 520;
const STORM_LENGTH: u64 = 540;
const FREEZE_DELAY: u64 = 160;
const FREEZE_WINDOW: u64 = 100;
const PAD_PERIOD: u64 = 20;
const TICK_MS: u64 = 50;

pub(super) const POSITION: [f32; 3] = [12.0, 92.0, 1.0];
pub(super) const LABELS: [(&str, bool); 7] = [
    ("goldor", true),
    ("py", true),
    ("storm_pad", false),
    ("storm_lightning", false),
    ("storm_ticks", false),
    ("fire_freeze", false),
    ("server_lag", false),
];

#[derive(Clone, Debug)]
pub(super) struct Settings {
    enabled: bool,
    start_timer: bool,
    ticks: bool,
    symbol: bool,
    prefix: bool,
    visible: [bool; LABELS.len()],
    position: [f32; 3],
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        let flag = |key: &str, default| value[key].as_bool().unwrap_or(default);
        let number = |key: &str, default| {
            value[key]
                .as_f64()
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        Self {
            enabled: flag("enabled", true),
            start_timer: flag("goldor_start", false),
            ticks: flag("display_in_ticks", true),
            symbol: flag("show_symbol", true),
            prefix: flag("show_prefix", true),
            visible: LABELS.map(|(key, default)| flag(key, default)),
            position: [
                number("x", POSITION[0]),
                number("y", POSITION[1]),
                number("scale", POSITION[2]).clamp(0.25, 4.0),
            ],
        }
    }

    fn format(&self, prefix: &str, ms: u64) -> String {
        let value = if self.ticks {
            format!("{}{}", ms / TICK_MS, if self.symbol { "t" } else { "" })
        } else {
            format!(
                "{:.2}{}",
                ms as f64 / 1000.0,
                if self.symbol { "s" } else { "" }
            )
        };
        if self.prefix {
            format!("{prefix}: {value}")
        } else {
            value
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
        match line {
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

    fn reading(&self, timer: usize, goldor_start: bool) -> Option<Reading> {
        let left = |end: Option<u64>| end?.checked_sub(self.tick);
        let cycle = |start: Option<u64>, period| {
            let elapsed = self.tick - start?;
            Some((period - elapsed % period) % period)
        };
        let value = match timer {
            0 => {
                if goldor_start && let Some(n) = left(self.goldor_start) {
                    return Some(Reading::ticks("Start", n, GOLDOR_START));
                }
                Reading::ticks(
                    "Tick",
                    cycle(self.goldor_cycle, GOLDOR_PERIOD)?,
                    GOLDOR_PERIOD,
                )
            }
            1 => Reading::ticks("PY", left(self.py)?, PY_DELAY),
            2 => Reading::ticks("Pad", cycle(self.storm_start, PAD_PERIOD)?, PAD_PERIOD),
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

    fn format(self, settings: &Settings) -> (String, u32) {
        const GREEN: u32 = 0xff55ff55;
        const GOLD: u32 = 0xffffaa00;
        const RED: u32 = 0xffff5555;
        match self {
            Self::Timer { prefix, ticks, max } => (
                settings.format(prefix, ticks * TICK_MS),
                if ticks * 100 >= max * 66 {
                    GREEN
                } else if ticks * 100 >= max * 33 {
                    GOLD
                } else {
                    RED
                },
            ),
            Self::Lag(ms) => (
                settings.format("Lag", ms),
                if ms < 1000 {
                    GREEN
                } else if ms < 3000 {
                    GOLD
                } else {
                    RED
                },
            ),
            Self::UseFreeze => ("Use Fire Freeze".into(), GREEN),
        }
    }
}

static CLOCK: LazyLock<Mutex<Clock>> = LazyLock::new(|| Mutex::new(Clock::default()));

pub(super) fn scope(level: Option<LevelRef>) {
    CLOCK.lock().unwrap().scope(level);
}

pub fn server_ping(level: LevelRef, id: i32) {
    if id != 0 {
        let mut clock = CLOCK.lock().unwrap();
        clock.scope(Some(level));
        clock.ping(Instant::now());
    }
}

pub(super) fn observed_chat(level: LevelRef, line: &str) {
    let mut clock = CLOCK.lock().unwrap();
    clock.scope(Some(level));
    clock.chat(line);
}

pub(super) fn hud(draw: &mut dyn DrawContext, settings: &Settings, level: LevelRef, dungeon: bool) {
    if !settings.enabled {
        return;
    }
    let readings = {
        let clock = CLOCK.lock().unwrap();
        if clock.level != Some(level) {
            return;
        }
        std::array::from_fn::<_, { LABELS.len() }, _>(|index| {
            if settings.visible[index] && (dungeon || index == 6) {
                clock.reading(index, settings.start_timer)
            } else {
                None
            }
        })
    };
    if readings.iter().all(Option::is_none) {
        return;
    }
    let [x, y, scale] = settings.position;
    let mut commands = vec![GuiDraw::Push(vec![
        PoseOp::Translate(x, y),
        PoseOp::Scale(scale, scale),
    ])];
    for (row, reading) in readings.into_iter().flatten().enumerate() {
        let (text, color) = reading.format(settings);
        commands.push(GuiDraw::Text {
            text: Text::literal(text),
            x: 0,
            y: row as i32 * 11,
            color,
            shadow: true,
        });
    }
    commands.push(GuiDraw::Pop);
    let _ = draw.gui_paint(&commands);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goldor_countdown_cycles_and_clears_when_core_opens() {
        let mut clock = Clock::default();
        clock.chat("[BOSS] Storm: I should have known that I stood no chance.");
        assert_eq!(
            clock.reading(0, true),
            Some(Reading::ticks("Start", 64, 64))
        );
        assert_eq!(clock.reading(0, false), None);
        clock.tick = 70;
        clock.chat("[BOSS] Goldor: Who dares trespass into my domain?");
        clock.tick = 71;
        assert_eq!(
            clock.reading(0, false),
            Some(Reading::ticks("Tick", 59, 60))
        );
        clock.chat("The Core entrance is opening!");
        assert_eq!(clock.reading(0, true), None);
    }

    #[test]
    fn py_starts_once_and_only_counts_server_ticks() {
        let mut clock = Clock::default();
        clock.chat("[BOSS] Storm: ENERGY HEED MY CALL!");
        clock.ping(Instant::now());
        clock.chat("[BOSS] Storm: THUNDER LET ME BE YOUR CATALYST!");
        assert_eq!(clock.reading(1, false), Some(Reading::ticks("PY", 54, 55)));
        clock.tick = 56;
        assert_eq!(clock.reading(1, false), None);
        assert_eq!(
            Settings::load(&Value::Null).visible,
            [true, true, false, false, false, false, false]
        );
    }

    #[test]
    fn optional_storm_freeze_and_lag_timers_follow_their_own_boundaries() {
        let mut clock = Clock::default();
        let now = Instant::now();
        clock.ping(now);
        clock.chat("[BOSS] Storm: Pathetic Maxor, just like expected.");
        clock.ping(now + std::time::Duration::from_millis(150));
        assert_eq!(clock.reading(2, false), Some(Reading::ticks("Pad", 19, 20)));
        assert_eq!(
            clock.reading(3, false),
            Some(Reading::ticks("Lightning", 519, 520))
        );
        assert_eq!(
            clock.reading(4, false),
            Some(Reading::ticks("Storm", 1, 540))
        );
        assert_eq!(clock.reading(6, false), Some(Reading::Lag(100)));
        clock.chat("[BOSS] Storm: I should have known that I stood no chance.");
        assert_eq!(clock.reading(2, false), None);
        assert_eq!(clock.reading(4, false), None);
        clock.chat("[BOSS] The Professor: Oh? You found my Guardians' one weakness?");
        assert_eq!(
            clock.reading(5, false),
            Some(Reading::ticks("Fire Freeze", 60, 60))
        );
        clock.tick += 60;
        assert_eq!(clock.reading(5, false), Some(Reading::UseFreeze));
        clock.tick += 101;
        assert_eq!(clock.reading(5, false), None);
    }
}
