//! Passive Odin 0.3.6 Blood Camp observations and geometry. No attacks or aiming.
use mod_api::client::hud_layout::PoseOp;
use mod_api::{ClientHost, LevelRef, RenderLevelStageEvent, WorldDepth, WorldLine, WorldText};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, OnceLock},
    time::Instant,
};

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    assist: bool,
    spawn_color: u32,
    final_color: u32,
    position_color: u32,
    box_size: f64,
    line: bool,
    time: bool,
    tick: i64,
    offset: i64,
    interpolation: bool,
    ping_offset: bool,
    manual_offset: f64,
    move_alert: bool,
    pub hud: bool,
    pub hud_at: [f32; 2],
    pub hud_scale: f32,
    pub watcher_bar: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}
impl Settings {
    pub fn load(v: &Value) -> Self {
        let b = |k: &str, d| v[k].as_bool().unwrap_or(d);
        let n = |k: &str, d: f64| v[k].as_f64().filter(|x| x.is_finite()).unwrap_or(d);
        let c = |k: &str, d: u32| {
            v[k].as_str()
                .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
                .unwrap_or(d)
        };
        Self {
            enabled: b("enabled", true),
            assist: b("assist", true),
            spawn_color: c("spawn_color", 0xffff5555),
            final_color: c("final_color", 0xff00aaaa),
            position_color: c("position_color", 0xff55ff55),
            box_size: n("box_size", 1.0).clamp(0.1, 1.0),
            line: b("line", true),
            time: b("time_left", true),
            tick: n("tick", 38.0).clamp(35.0, 41.0) as i64,
            offset: n("offset_ms", 40.0).clamp(-100.0, 100.0) as i64,
            interpolation: b("interpolation", true),
            ping_offset: b("ping_offset", true),
            manual_offset: n("mob_box_offset_ms", 0.0).clamp(0.0, 300.0),
            move_alert: b("move_alert", true),
            hud: b("move_hud", true),
            hud_at: [n("hud_x", 256.0) as f32, n("hud_y", 176.0) as f32],
            hud_scale: n("hud_scale", 2.0).clamp(0.5, 4.0) as f32,
            watcher_bar: b("watcher_bar", true),
        }
    }
}

type Pos = [f64; 3];
#[derive(Clone, Debug)]
struct Track {
    start: Pos,
    current: Pos,
    previous: Pos,
    end: Pos,
    last_end: Pos,
    speed: Pos,
    updated: Instant,
    started: i64,
    first: bool,
    has_endpoint: bool,
}

impl Track {
    fn blend(&self, from: Pos, to: Pos, now: Instant, milliseconds: f64) -> Pos {
        let fraction = (now.saturating_duration_since(self.updated).as_secs_f64() * 1000.0
            / milliseconds)
            .clamp(0.0, 1.0);
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * fraction)
    }

    fn endpoint(&self, now: Instant) -> Pos {
        self.blend(self.last_end, self.end, now, 100.0)
    }
}
#[derive(Default)]
struct Blood {
    level: Option<LevelRef>,
    settings: Settings,
    active: bool,
    clock: i64,
    first: bool,
    move_until: Option<i64>,
    title: bool,
    messages: Vec<String>,
    tracks: HashMap<u32, Track>,
}
static BLOOD: OnceLock<Mutex<Blood>> = OnceLock::new();
fn state() -> &'static Mutex<Blood> {
    BLOOD.get_or_init(|| Mutex::new(Blood::default()))
}

impl Blood {
    fn scope(&mut self, level: Option<LevelRef>, active: bool, settings: &Settings) {
        if self.level != level || self.active != active {
            *self = Self {
                level,
                active,
                first: true,
                settings: settings.clone(),
                ..Self::default()
            };
        } else {
            self.settings = settings.clone();
        }
    }
    fn ping(&mut self, id: i32) {
        if !self.active || id == 0 {
            return;
        }
        self.clock += 50;
        if self.move_until.is_some_and(|end| self.clock >= end) {
            self.move_until = None;
            self.title = self.settings.move_alert;
        }
    }
    fn chat(&mut self, line: &str) {
        if !self.active {
            return;
        }
        let Some(message) = line.strip_prefix("[BOSS] The Watcher: ") else {
            return;
        };
        if matches!(
            message,
            "Congratulations, you made it through the Entrance."
                | "Ah, you've finally arrived."
                | "Ah, we meet again..."
                | "So you made it this far... interesting."
                | "You've managed to scratch and claw your way here, eh?"
                | "I'm starting to get tired of seeing you around here..."
                | "Oh... hello?"
                | "Things feel a little more roomy now, eh?"
                | "Ah, we meet again. As I foresaw..."
        ) {
            if self.move_until.is_none() {
                self.move_until = Some(self.clock + 20_000);
                if self.settings.move_alert {
                    self.messages.push("Watcher will move in 20s.".to_owned());
                }
            }
        } else if message == "Let's see how you can handle this." {
            self.first = false;
        } else if message == "You have proven yourself. You may pass." {
            self.tracks.clear();
            self.move_until = None;
        }
    }
    fn moved(&mut self, id: u32, old: Pos, new: Pos) {
        if !self.active
            || !self.settings.assist
            || new == [0.0; 3]
            || new == old
            || !new.iter().chain(old.iter()).all(|v| v.is_finite())
        {
            return;
        }
        let now = Instant::now();
        let track = self.tracks.entry(id).or_insert(Track {
            start: new,
            current: new,
            previous: new,
            end: new,
            last_end: new,
            speed: [0.0; 3],
            updated: now,
            started: self.clock,
            first: self.first,
            has_endpoint: false,
        });
        if track.current == new {
            return;
        }
        // Retarget from the point currently on screen, rather than snapping
        // to the previous packet's prediction every time a new packet arrives.
        track.previous = track.blend(track.previous, track.current, now, 50.0);
        track.current = new;
        let delta: Pos = std::array::from_fn(|i| new[i] - track.start[i]);
        let length = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
        track.last_end = track.endpoint(now);
        // Normalizing a tiny initial displacement magnifies network
        // quantization into a many-block endpoint jump. Wait for travel.
        if length >= 0.75 {
            track.end = std::array::from_fn(|i| {
                track.start[i] + delta[i] / length * if track.first { 16.1 } else { 11.9 }
            });
            if !track.has_endpoint {
                track.last_end = track.end;
                track.has_endpoint = true;
            }
        }
        let elapsed = self.clock - track.started;
        if elapsed > 0 {
            track.speed = std::array::from_fn(|i| (new[i] - track.start[i]) / elapsed as f64);
        }
        track.updated = now;
    }
    fn plans(&self, latency: f64, now: Instant) -> Vec<Plan> {
        if !self.active || !self.settings.assist {
            return Vec::new();
        }
        self.tracks
            .values()
            .filter_map(|t| {
                let elapsed = self.clock - t.started;
                if elapsed <= 0 || !t.has_endpoint {
                    return None;
                }
                let remaining = if t.first { 2000 } else { 0 } + self.settings.tick * 50 - elapsed
                    + self.settings.offset;
                let offset = if self.settings.ping_offset {
                    latency
                } else {
                    self.settings.manual_offset
                };
                let at = if self.settings.interpolation {
                    t.blend(t.previous, t.current, now, 50.0)
                } else {
                    t.current
                };
                let current = std::array::from_fn(|i| at[i] + t.speed[i] * offset);
                let end = t.endpoint(now);
                Some(Plan {
                    current,
                    end,
                    merged: remaining as f64 <= offset,
                    seconds: (remaining - self.settings.offset) as f64 / 1000.0,
                })
            })
            .collect()
    }
}
#[derive(Debug)]
struct Plan {
    current: Pos,
    end: Pos,
    merged: bool,
    seconds: f64,
}

pub(super) fn scope(level: Option<LevelRef>, active: bool, settings: &Settings) {
    state()
        .lock()
        .unwrap()
        .scope(level, active && settings.enabled, settings);
}
pub fn active() -> bool {
    state().lock().unwrap().active
}
pub fn ping(level: LevelRef, id: i32) {
    let mut s = state().lock().unwrap();
    if s.level == Some(level) {
        s.ping(id);
    }
}
pub fn moved(level: LevelRef, id: u32, old: Pos, new: Pos) {
    let mut s = state().lock().unwrap();
    if s.level == Some(level) {
        s.moved(id, old, new);
    }
}
pub fn retain(level: LevelRef, live: Vec<u32>) {
    let mut s = state().lock().unwrap();
    if s.level == Some(level) {
        let live: HashSet<_> = live.into_iter().collect();
        s.tracks.retain(|id, _| live.contains(id));
    }
}
pub(super) fn chat(line: &str) {
    state().lock().unwrap().chat(line);
}
pub(super) fn messages() -> Vec<String> {
    std::mem::take(&mut state().lock().unwrap().messages)
}
pub fn take_title() -> bool {
    std::mem::take(&mut state().lock().unwrap().title)
}
pub(super) fn move_seconds() -> Option<f32> {
    let s = state().lock().unwrap();
    s.active.then_some(())?;
    s.move_until
        .map(|end| (end - s.clock).max(0) as f32 / 1000.0)
}
pub(super) fn render(
    host: &dyn ClientHost,
    event: &mut RenderLevelStageEvent<'_>,
    lines: &mut Vec<WorldLine>,
) {
    let (settings, plans) = {
        let s = state().lock().unwrap();
        (
            s.settings.clone(),
            s.plans(
                host.client_session().client_latency().unwrap_or(0) as f64,
                Instant::now(),
            ),
        )
    };
    for p in plans {
        let box_at = |at: Pos, color, lines: &mut Vec<WorldLine>| {
            let h = settings.box_size / 2.0;
            super::box_edges(
                lines,
                super::box_corners(
                    [at[0] - h, at[1] + 1.5, at[2] - h],
                    [at[0] + h, at[1] + 1.5 + settings.box_size, at[2] + h],
                ),
                color,
                WorldDepth::ThroughWalls,
            );
        };
        if !p.merged {
            box_at(p.current, settings.position_color, lines);
        }
        box_at(
            p.end,
            if p.merged {
                settings.final_color
            } else {
                settings.spawn_color
            },
            lines,
        );
        if settings.line {
            lines.push(WorldLine::new(
                [p.current[0], p.current[1] + 2.0, p.current[2]],
                [p.end[0], p.end[1] + 2.0, p.end[2]],
                0xffff5555,
                1.0,
                WorldDepth::ThroughWalls,
            ));
        }
        if settings.time {
            let color = if p.seconds > 1.5 {
                0xff55ff55
            } else if p.seconds >= 0.5 {
                0xffffaa00
            } else if p.seconds >= 0.0 {
                0xffff5555
            } else {
                0xff5555ff
            };
            let _ = event.draw.text(
                &WorldText::new(
                    [p.end[0], p.end[1] + 2.0, p.end[2]],
                    format!("{:.2}s", p.seconds),
                    color,
                    WorldDepth::ThroughWalls,
                )
                .scale(2.0),
            );
        }
    }
}

pub(super) fn hud(
    host: &dyn ClientHost,
    draw: &mut dyn mod_api::DrawContext,
    settings: &Settings,
    floor: u8,
) {
    if !active() {
        return;
    }
    if settings.hud
        && let Some(seconds) = move_seconds()
    {
        let _ = draw.gui_paint(&[
            mod_api::GuiDraw::Push(vec![
                PoseOp::Translate(settings.hud_at[0], settings.hud_at[1]),
                PoseOp::Scale(settings.hud_scale, settings.hud_scale),
            ]),
            mod_api::GuiDraw::Text {
                text: mod_api::Text::literal(format!("Move Timer: {seconds:.2}s")),
                x: 0,
                y: 0,
                color: 0xffff5555,
                shadow: false,
            },
            mod_api::GuiDraw::Pop,
        ]);
    }
    if settings.watcher_bar
        && let Some(bars) = host.client_session().client_boss_bars()
    {
        let [width, _] = draw.size();
        for (index, bar) in bars.iter().enumerate() {
            if super::clean_zone_text(&bar.name.plain()) == "The Watcher" && bar.progress >= 0.05 {
                let total = 8 + u32::from(floor);
                let current = (total as f32 * bar.progress).round() as u32;
                draw.text(
                    &format!("{current}/{total}"),
                    [width / 2.0 + 96.0, 3.0 + index as f32 * 19.0],
                    0xffff5555,
                    true,
                );
            }
        }
    }
}

pub fn head_kind(url: &str) -> u8 {
    let hash = url.rsplit('/').next().unwrap_or("");
    if WATCHER.contains(&hash) {
        1
    } else if MOBS.contains(&hash) {
        2
    } else {
        0
    }
}
const WATCHER: &[&str] = &[
    "5662b6fb4b8b586dc4cdf803b0444d9b41d245cdf668dab38fa6c064afe8e461",
    "2739d7f4e66a7db2ea6cd414e4c4ba41df7a92455c9fc42caab014665c367ad5",
    "bf6e1e7ed36586c2d98057002bc1adc981e2889f7bd7b5b3852bc55cc7802204",
    "4cec40008e1c31c1984f4d650abb3410f2037119fd624afc953563b73515a077",
    "b37dd18b5983a767e556dc64424af4b9abdb75d4c9e8b097818afbc431bf0e09",
    "f5f0d78fe38d1d7f75f08cdcf2a1855d6da0337e114a3c63e3bf3c618bc732b0",
    "51967db5e3199916252021903cf4e9952ef7cec220faaca1ba79bafe5938bd80",
    "9fd61e8055f6ee97ab5b6196a8d7ec98078ac37e00376157b6b520eaaa2f93af",
    "e5c1dc47a04ce57001a8b726f018cdef40b7ea9d7bd6d835ca495a0ef169f893",
];
const MOBS: &[&str] = &[
    "5a79860aca799407c0faa10b1bbcf42998fad4ebcf31d7a214180826b4ac94e1",
    "4774871190c878c9a2c4496c1e10257c6c4ea13807d72c15d7ac6ab3a7a9a8dc",
    "f4624a9a8c69ca204504abb043d47456cd9b09749a36357462303f276a229d4",
    "c919e5b8d56f062a21d224de14af771e2f55d09b59e7b099d09daa57540b79cf",
    "a89f6303af85877610912dc04b8b1e89724752f0a7eea05ab6547e228179c06f",
    "67237eddaebdbbdaacfa912885560ccdc65da93b4c3d513532868ec23bb5b448",
    "ff184c19e725623d32828a0a4e741e86f135ac63dbc828ff3c8468338f3683b",
    "5cccd53f5191c29a9dc8f0170fbdc4e59e66476aae33de27b468f1de1b7cf3b2",
    "b5ba76e02cab72fa7d8ac54ceec849976ab0b00a01068d68c266766bf70c3997",
    "aa23c8cde2943c84249de8351bc3540be5f8afaaba8b2cb032fc5acad78a269b",
    "9171f35b8f508142bd8c65417d0f324153ab9147739ee4d10dea733cc80eaa20",
    "7d12b2ade413a6cd7cca3c95e961ba9f0ae7165fa41fc7b5d5f094a01240c609",
    "96c3e31cfc66733275c42fcfb5d9a44342d643b55cd14c9c77d273a2352",
    "8421ba5b8e3573ef97beb5b40e15d15b20f30631c4c5330c3deda3047df0e92",
    "ad22772f769045fdc5be819ad68b01a97ac04c60886d2ca7afee39b282f7a383",
    "ad67f97d7f821729beb34a82c3f13592b40439fe5248e72576fde7aa180bf77",
    "fb3973a752b24a2f3abb003427f6dbe6ca3a61db0a1bcf351c6eab27ec27e50",
    "12716ecbf5b8da00b05f316ec6af61e8bd02805b21eb8e440151468dc656549c",
    "3260325171a7ba8460830c0eea515c757a665e5b16a14207ba1a3182752bee87",
    "62d8fd3aa5617b1dac0aae9c81f6dd70ad93a59942f460d27e4d55a5cb8918e8",
    "56fc854bb84cf4b7697297973e02b79bc10698460b51a639c60e5e417734e11",
    "7de7bbbdf22bfe17980d4e20687e386f11d59ee1db6f8b4762391b79a5ac532d",
    "c1007c5b7114abec734206d4fc613da4f3a0e99f71ff949cedadc99079135a0b",
];

#[cfg(test)]
mod tests {
    use super::*;
    fn level(epoch: u64) -> LevelRef {
        LevelRef::new(
            mod_api::WorldEpoch::new(epoch),
            mod_api::DimensionKey::OVERWORLD,
        )
    }
    fn blood() -> Blood {
        let mut b = Blood::default();
        b.scope(Some(level(1)), true, &Settings::default());
        b
    }
    #[test]
    fn countdown_uses_nonzero_server_pings_and_is_cleared_on_exit() {
        let mut b = blood();
        b.chat("Player: [BOSS] The Watcher: Ah, you've finally arrived.");
        assert_eq!(b.move_until, None);
        b.chat("[BOSS] The Watcher: Ah, you've finally arrived.");
        assert_eq!(b.move_until, Some(20_000));
        b.ping(0);
        assert_eq!(b.clock, 0);
        for _ in 0..399 {
            b.ping(-5);
        }
        assert!(!b.title);
        b.ping(1);
        assert!(b.title);
        assert_eq!(b.move_until, None);
        assert!(std::mem::take(&mut b.title));
        b.ping(1);
        assert!(!b.title);
        b.chat("[BOSS] The Watcher: Ah, we meet again...");
        b.scope(Some(level(2)), true, &Settings::default());
        assert_eq!(b.move_until, None);
        assert_eq!(b.clock, 0);
        b.chat("[BOSS] The Watcher: Ah, we meet again...");
        b.scope(Some(level(2)), false, &Settings::default());
        b.chat("[BOSS] The Watcher: Ah, we meet again...");
        assert_eq!(b.move_until, None);
    }
    #[test]
    fn first_and_later_skulls_use_odins_distance_timing_and_ping_prediction() {
        let mut b = blood();
        b.moved(10, [9.0, 100.0, 0.0], [10.0, 100.0, 0.0]);
        assert!(b.plans(100.0, Instant::now()).is_empty()); // no division by zero
        b.ping(1);
        b.ping(1);
        b.moved(10, [10.0, 100.0, 0.0], [11.0, 100.0, 0.0]);
        b.ping(1);
        b.ping(1);
        let later = || Instant::now() + std::time::Duration::from_millis(100);
        let p = &b.plans(100.0, later())[0];
        assert!((p.end[0] - 26.1).abs() < 1e-8);
        assert!((p.current[0] - 12.0).abs() < 1e-8);
        assert!((p.seconds - 3.7).abs() < 1e-8);
        assert!(!p.merged);
        b.chat("[BOSS] The Watcher: Let's see how you can handle this.");
        b.moved(20, [19.0, 100.0, 0.0], [20.0, 100.0, 0.0]);
        b.ping(1);
        b.ping(1);
        b.moved(20, [20.0, 100.0, 0.0], [21.0, 100.0, 0.0]);
        b.ping(1);
        b.ping(1);
        let p = b
            .plans(100.0, later())
            .into_iter()
            .find(|p| p.end[0] > 30.0)
            .unwrap();
        assert!((p.end[0] - 31.9).abs() < 1e-8);
        assert!((p.seconds - 1.7).abs() < 1e-8);
        for _ in 0..33 {
            b.ping(1);
        }
        assert!(
            b.plans(100.0, later())
                .iter()
                .find(|p| p.end[0] > 30.0)
                .unwrap()
                .merged
        );
    }

    #[test]
    fn changing_the_prediction_does_not_jump_to_a_previous_endpoint() {
        let mut b = blood();
        b.moved(10, [9.0, 100.0, 0.0], [10.0, 100.0, 0.0]);
        b.ping(1);
        b.moved(10, [10.0, 100.0, 0.0], [10.01, 100.0, 0.0]);
        assert!(b.plans(0.0, Instant::now()).is_empty());
        b.moved(10, [10.01, 100.0, 0.0], [11.0, 100.0, 0.0]);
        let first = b.tracks[&10].end;
        b.moved(10, [11.0, 100.0, 0.0], [11.5, 100.0, 0.3]);
        let track = &b.tracks[&10];
        assert_eq!(track.endpoint(track.updated), first);
        assert_ne!(track.end, first);
        let settled = track.updated + std::time::Duration::from_millis(100);
        assert_eq!(track.endpoint(settled), track.end);
    }
    #[test]
    fn empty_unchanged_invalid_positions_and_nonblood_profiles_do_not_create_predictions() {
        let mut b = blood();
        b.moved(1, [1.0; 3], [0.0; 3]);
        b.moved(2, [1.0; 3], [1.0; 3]);
        b.moved(3, [1.0; 3], [f64::NAN; 3]);
        assert!(b.tracks.is_empty());
        assert_eq!(
            head_kind(
                "https://textures.minecraft.net/texture/5662b6fb4b8b586dc4cdf803b0444d9b41d245cdf668dab38fa6c064afe8e461"
            ),
            1
        );
        assert_eq!(
            head_kind(
                "https://textures.minecraft.net/texture/5a79860aca799407c0faa10b1bbcf42998fad4ebcf31d7a214180826b4ac94e1"
            ),
            2
        );
        assert_eq!(
            head_kind("https://textures.minecraft.net/texture/unrelated"),
            0
        );
        b.moved(4, [1.0; 3], [2.0; 3]);
        b.scope(None, false, &Settings::default());
        assert!(b.tracks.is_empty());
    }
}
