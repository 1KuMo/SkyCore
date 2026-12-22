// SPDX-License-Identifier: LGPL-3.0-only
//! Skysoft 0.1.33's local clock and simple server metrics HUD.
use crate::chat_timestamp::{TimestampFormat, now_time};
use crate::skysoft_hud::{color, enabled, place, pop, push};
use crate::skysoft_hud_draw::HudDraw;
use mod_api::{ClientHost, DrawContext, LevelRef};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

const WHITE: u32 = 0xffffffff;
const LINE_HEIGHT: f32 = 9.0;
static FPS: AtomicU32 = AtomicU32::new(0);
static TPS: Mutex<Tps> = Mutex::new(Tps::new());
static PING_ENABLED: AtomicBool = AtomicBool::new(false);
static PING: Mutex<Ping> = Mutex::new(Ping::new());

#[derive(Clone, Copy, Debug)]
pub(super) struct Settings {
    pub server_info: bool,
    pub fps: bool,
    pub ping: bool,
    pub tps: bool,
    pub clock: bool,
}

impl Settings {
    pub(super) fn load(value: &Value, info: &Value) -> Self {
        let server = &info["serverInfoDisplay"];
        let metric = |name| {
            server["settings"]["metrics"]
                .as_array()
                .is_some_and(|metrics| metrics.iter().any(|metric| metric.as_str() == Some(name)))
        };
        let flag = |key: &str, fallback| value[key].as_bool().unwrap_or(fallback);
        Self {
            server_info: flag("server_info", enabled(server, "enabled")),
            fps: flag("fps", metric("FPS")),
            ping: flag("ping", metric("PING")),
            tps: flag("tps", metric("TPS")),
            clock: flag("clock", enabled(&info["realTimeDisplay"], "enabled")),
        }
    }

    pub(super) fn defaults_json(info: &Value) -> Value {
        let defaults = Self::load(&Value::Null, info);
        serde_json::json!({
            "server_info": defaults.server_info, "fps": defaults.fps,
            "ping": defaults.ping, "tps": defaults.tps, "clock": defaults.clock,
        })
    }
}

struct Ping {
    level: Option<LevelRef>,
    last_request: Option<Instant>,
    pending: Option<(i64, Instant)>,
    latency: Option<u32>,
}

impl Ping {
    const fn new() -> Self {
        Self {
            level: None,
            last_request: None,
            pending: None,
            latency: None,
        }
    }

    fn request(&mut self, level: LevelRef, token: i64, now: Instant) -> bool {
        if self.level != Some(level) {
            *self = Self {
                level: Some(level),
                ..Self::new()
            };
        }
        if let Some((_, sent)) = self.pending {
            if now.saturating_duration_since(sent) < Duration::from_secs(5) {
                return false;
            }
            self.pending = None;
            self.latency = None;
        }
        if self
            .last_request
            .is_some_and(|sent| now.saturating_duration_since(sent) < Duration::from_secs(1))
        {
            return false;
        }
        self.pending = Some((token, now));
        self.last_request = Some(now);
        true
    }

    fn receive(&mut self, level: LevelRef, token: i64, now: Instant) {
        if self.level == Some(level)
            && let Some((expected, sent)) = self.pending
            && expected == token
        {
            self.pending = None;
            let elapsed = now.saturating_duration_since(sent);
            self.latency = (elapsed < Duration::from_secs(5))
                .then(|| (elapsed.as_secs_f64() * 1_000.0).round() as u32);
        }
    }
}

pub(super) fn set_ping_enabled(enabled: bool) {
    if PING_ENABLED.swap(enabled, Ordering::Relaxed) && !enabled {
        *PING.lock().unwrap() = Ping::new();
    }
}

pub fn should_send_server_ping(level: LevelRef, token: i64) -> bool {
    PING_ENABLED.load(Ordering::Relaxed)
        && PING.lock().unwrap().request(level, token, Instant::now())
}

pub fn observe_server_pong(level: LevelRef, token: i64) {
    if PING_ENABLED.load(Ordering::Relaxed) {
        PING.lock().unwrap().receive(level, token, Instant::now());
    }
}

struct Tps {
    baseline: Option<(LevelRef, i64, Instant, f32)>,
    samples: VecDeque<f64>,
}

impl Tps {
    const fn new() -> Self {
        Self {
            baseline: None,
            samples: VecDeque::new(),
        }
    }

    fn record(&mut self, level: LevelRef, game_time: i64, now: Instant, target: f32) {
        if !target.is_finite() || target <= 0.0 {
            return;
        }
        let Some((old_level, old_ticks, old_time, old_target)) =
            self.baseline.replace((level, game_time, now, target))
        else {
            return;
        };
        let ticks = game_time.saturating_sub(old_ticks);
        let elapsed = now.saturating_duration_since(old_time).as_secs_f64();
        if old_level != level || old_target != target || ticks <= 0 || elapsed == 0.0 {
            self.samples.clear();
            return;
        }
        if self.samples.len() == 5 {
            self.samples.pop_front();
        }
        self.samples
            .push_back((ticks as f64 / elapsed).min(f64::from(target)));
    }

    fn value(&self, level: LevelRef) -> Option<f64> {
        if self.baseline?.0 != level || self.samples.is_empty() {
            return None;
        }
        Some(self.samples.iter().sum::<f64>() / self.samples.len() as f64)
    }
}

pub fn observe_hud_fps(fps: u32) {
    FPS.store(fps, Ordering::Relaxed);
}

pub fn observe_server_time(level: LevelRef, game_time: i64, target: f32) {
    TPS.lock()
        .unwrap()
        .record(level, game_time, Instant::now(), target);
}

pub fn reset_server_time() {
    *TPS.lock().unwrap() = Tps::new();
    *PING.lock().unwrap() = Ping::new();
}

pub(super) fn party_metric(host: &dyn ClientHost, metric: &str) -> String {
    let level = host.local_player().and_then(|player| player.level(host));
    match metric {
        "fps" => match FPS.load(Ordering::Relaxed) {
            0 => "FPS: unavailable".into(),
            value => format!("FPS: {value}"),
        },
        "tps" => level
            .and_then(|level| TPS.lock().unwrap().value(level))
            .map_or_else(
                || "TPS: unavailable".into(),
                |value| format!("TPS: {value:.1}"),
            ),
        "ping" => {
            let ping = PING.lock().unwrap();
            let value = (level.is_some() && ping.level == level)
                .then_some(ping.latency)
                .flatten();
            let value = value.or_else(|| {
                let local = crate::client_local_name(host)?;
                host.client_session()
                    .client_tab_list()?
                    .entries
                    .into_iter()
                    .find(|row| row.name.eq_ignore_ascii_case(&local))
                    .and_then(|row| u32::try_from(row.latency).ok())
            });
            value.map_or_else(
                || "Ping: unavailable".into(),
                |value| format!("Ping: {value}ms"),
            )
        }
        "time" => now_time(TimestampFormat::TwentyFourHourSeconds).map_or_else(
            || "Time: unavailable".into(),
            |value| format!("Time: {value}"),
        ),
        _ => unreachable!("party command has a known metric"),
    }
}

fn label(style: Option<&str>, name: &str, symbol: &str, value: &str) -> String {
    match style {
        Some("TEXT") => format!("{name}: {value}"),
        Some("SYMBOLS") => format!("{symbol} {value}"),
        _ => value.to_owned(),
    }
}

pub(super) fn render(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    info: &Value,
    settings: Settings,
) {
    let stats = &info["serverInfoDisplay"];
    let clock = &info["realTimeDisplay"];
    if (!settings.server_info && !settings.clock)
        || host.screen_menu().is_some()
        || host.local_player().is_none()
    {
        return;
    }
    let mut draw = HudDraw::new(draw);
    if settings.clock
        && let Some(format) = clock["settings"]["format"]
            .as_str()
            .and_then(TimestampFormat::parse)
        && let Some(time) = now_time(format)
    {
        let details = &clock["details"];
        let text = label(details["labelStyle"].as_str(), "Time", "⌚", &time);
        let screen = draw.size();
        let size = [draw.text_width(&text), LINE_HEIGHT];
        let (at, scale) = place(&clock["position"], screen, size);
        let (at, scale) = crate::skysoft_layout::place("local_clock", screen, size, at, scale);
        push(&mut draw, at, scale);
        draw.text(&text, [0.0, 0.0], color(details, "color", WHITE), true);
        pop(&mut draw);
    }
    if !settings.server_info
        || !host
            .client_session()
            .client_server()
            .is_some_and(|server| !server.integrated_local)
    {
        return;
    }
    let level = crate::dungeon_map_level(host);
    let ping = level.filter(|_| settings.ping).and_then(|level| {
        let ping = PING.lock().unwrap();
        (ping.level == Some(level))
            .then_some(ping.latency)
            .flatten()
    });
    let tps = level
        .filter(|_| settings.tps)
        .and_then(|level| TPS.lock().unwrap().value(level));
    let details = &stats["details"];
    let style = details["labelStyle"].as_str();
    let mut rows = Vec::with_capacity(3);
    let order = stats["settings"]["metrics"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let configured = order.iter().filter_map(Value::as_str);
    let appended = ["FPS", "PING", "TPS"]
        .into_iter()
        .filter(|name| !configured.clone().any(|metric| metric == *name));
    let ordered = configured.clone().chain(appended);
    for metric in ordered {
        let (name, symbol, key, value, unit) = match metric {
            "FPS" if settings.fps => (
                "FPS",
                "⚡",
                "fpsColor",
                FPS.load(Ordering::Relaxed).to_string(),
                " FPS",
            ),
            "PING" if settings.ping => (
                "Ping",
                "📶",
                "pingColor",
                ping.map_or_else(|| "--".into(), |ms| format!("{ms} ms")),
                "",
            ),
            "TPS" if settings.tps => (
                "TPS",
                "⇄",
                "tpsColor",
                tps.map_or_else(|| "--".into(), |rate| format!("{rate:.1}")),
                " TPS",
            ),
            _ => continue,
        };
        let signal = metric == "PING" && style == Some("SYMBOLS");
        let value = if style == Some("TEXT") {
            value
        } else {
            value + unit
        };
        let text = if signal {
            value
        } else {
            label(style, name, symbol, &value)
        };
        let width = draw.text_width(&text) + if signal { 9.0 } else { 0.0 };
        rows.push((text, width, color(details, key, WHITE), signal));
    }
    let horizontal = details["layout"].as_str() == Some("HORIZONTAL");
    let size = if horizontal {
        [
            rows.iter().map(|row| row.1).sum::<f32>() + rows.len().saturating_sub(1) as f32 * 4.0,
            LINE_HEIGHT,
        ]
    } else {
        [
            rows.iter().map(|row| row.1).fold(0.0, f32::max),
            rows.len() as f32 * LINE_HEIGHT,
        ]
    };
    if rows.is_empty() {
        return;
    }
    let screen = draw.size();
    let (at, scale) = place(&stats["position"], screen, size);
    let (at, scale) = crate::skysoft_layout::place("server_info", screen, size, at, scale);
    push(&mut draw, at, scale);
    let mut cursor = [0.0, 0.0];
    for (text, width, color, signal) in rows {
        let [x, y] = cursor;
        let text_x = if signal {
            for bar in 0..4 {
                let height = (bar + 1) as f32 * 2.0;
                draw.fill([x + bar as f32 * 2.0, y + 8.0 - height, 1.0, height], color);
            }
            x + 9.0
        } else {
            x
        };
        draw.text(&text, [text_x, y], color, true);
        if horizontal {
            cursor[0] += width + 4.0;
        } else {
            cursor[1] += LINE_HEIGHT;
        }
    }
    pop(&mut draw);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn level(epoch: u64) -> LevelRef {
        LevelRef::new(
            mod_api::WorldEpoch::new(epoch),
            mod_api::DimensionKey::OVERWORLD,
        )
    }

    #[test]
    fn measures_only_the_matching_pong_and_discards_timed_out_samples() {
        let start = Instant::now();
        let mut ping = Ping::new();
        assert!(ping.request(level(1), 10, start));
        ping.receive(level(1), 11, start + Duration::from_millis(1));
        ping.receive(level(2), 10, start + Duration::from_millis(1));
        assert_eq!(ping.latency, None);
        ping.receive(level(1), 10, start + Duration::from_millis(150));
        assert_eq!(ping.latency, Some(150));
        assert!(!ping.request(level(1), 12, start + Duration::from_millis(999)));
        assert!(ping.request(level(1), 12, start + Duration::from_secs(1)));
        assert!(!ping.request(level(1), 13, start + Duration::from_secs(5)));
        assert!(ping.request(level(1), 13, start + Duration::from_secs(6)));
        assert_eq!(ping.latency, None);
        ping.receive(level(1), 12, start + Duration::from_secs(6));
        assert_eq!(ping.latency, None);
    }

    #[test]
    fn f8_overrides_imported_toggles_without_changing_other_metrics() {
        let info = serde_json::json!({
            "serverInfoDisplay": {"enabled": true, "settings": {"metrics": ["FPS", "PING"]}},
            "realTimeDisplay": {"enabled": true},
        });
        let settings = Settings::load(&serde_json::json!({"ping": false, "tps": true}), &info);
        assert!(settings.server_info && settings.fps && settings.clock && settings.tps);
        assert!(!settings.ping);
    }

    #[test]
    fn tps_averages_recent_samples_and_restarts_on_world_change() {
        let start = Instant::now();
        let mut tps = Tps::new();
        tps.record(level(1), 0, start, 20.0);
        assert_eq!(tps.value(level(1)), None);
        for seconds in 1..=6 {
            let ticks = 30 + (seconds as i64 - 1) * 10;
            tps.record(level(1), ticks, start + Duration::from_secs(seconds), 20.0);
            if seconds == 1 {
                assert_eq!(tps.value(level(1)), Some(20.0));
            }
        }
        assert_eq!(tps.value(level(1)), Some(10.0));
        tps.record(level(2), 500, start + Duration::from_secs(7), 20.0);
        assert_eq!(tps.value(level(2)), None);
        assert_eq!(tps.value(level(1)), None);
    }
}
