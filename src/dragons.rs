// SPDX-License-Identifier: BSD-3-Clause
//! Passive port of OdinFabric 0.3.6 WitherDragons and WitherDragonsEnum.
use super::*;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};

const SPAWN_TICKS: u64 = 100;
static SERVER_TICK: AtomicU64 = AtomicU64::new(0);

struct Statue {
    name: &'static str,
    spawn: [f64; 3],
    block: [i32; 3],
    bounds: [[f64; 3]; 2],
    signal: [[f64; 2]; 2],
    color: u32,
}

const STATUES: [Statue; 5] = [
    Statue {
        name: "Red",
        spawn: [27.5, 14.5, 59.5],
        block: [32, 22, 59],
        bounds: [[14.5, 13.0, 45.5], [39.5, 28.0, 70.5]],
        signal: [[24.0, 30.0], [56.0, 62.0]],
        color: 0xffff5555,
    },
    Statue {
        name: "Orange",
        spawn: [85.5, 14.5, 56.5],
        block: [80, 23, 56],
        bounds: [[72.0, 8.0, 47.0], [102.0, 28.0, 77.0]],
        signal: [[82.0, 88.0], [53.0, 59.0]],
        color: 0xffffaa00,
    },
    Statue {
        name: "Green",
        spawn: [27.5, 14.5, 94.5],
        block: [32, 23, 94],
        bounds: [[7.0, 8.0, 80.0], [37.0, 28.0, 110.0]],
        signal: [[23.0, 29.0], [91.0, 97.0]],
        color: 0xff55ff55,
    },
    Statue {
        name: "Blue",
        spawn: [84.5, 14.5, 94.5],
        block: [79, 23, 94],
        bounds: [[71.5, 13.0, 82.5], [96.5, 26.0, 107.5]],
        signal: [[82.0, 88.0], [91.0, 97.0]],
        color: 0xff55ffff,
    },
    Statue {
        name: "Purple",
        spawn: [56.5, 14.5, 125.5],
        block: [56, 22, 120],
        bounds: [[45.5, 13.0, 113.5], [68.5, 23.0, 136.5]],
        signal: [[53.0, 59.0], [122.0, 128.0]],
        color: 0xffaa00aa,
    },
];

type SpawnSignal = (mod_api::LevelRef, Instant, u64);
static SPAWN_SIGNALS: Mutex<[Option<SpawnSignal>; 5]> = Mutex::new([None; 5]);
static SPRAY_SIGNALS: Mutex<Vec<(mod_api::LevelRef, u32)>> = Mutex::new(Vec::new());

pub(super) fn in_arena([x, y, z]: [f64; 3]) -> bool {
    x > -7.0 && z > -7.0 && y <= 45.0
}

fn signal_statue([x, y, z]: [f64; 3]) -> Option<usize> {
    if y != 19.0 || x.fract() != 0.0 || z.fract() != 0.0 {
        return None;
    }
    STATUES.iter().position(|statue| {
        let [[x0, x1], [z0, z1]] = statue.signal;
        (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
    })
}

pub fn observe_m7_dragon_particles(level: mod_api::LevelRef, pos: [f64; 3]) {
    if let Some(i) = signal_statue(pos) {
        let now = Instant::now();
        let mut signals = SPAWN_SIGNALS.lock().unwrap();
        if signals[i].is_none_or(|(source, at, _)| {
            source != level || now.saturating_duration_since(at) >= Duration::from_secs(15)
        }) {
            signals[i] = Some((level, now, server_tick()));
        }
    }
}

pub fn m7_dragon_server_ping(id: i32) {
    if id != 0 {
        SERVER_TICK.fetch_add(1, Ordering::Relaxed);
    }
}

fn server_tick() -> u64 {
    SERVER_TICK.load(Ordering::Relaxed)
}

pub fn reset_m7_dragon_packets() {
    *SPAWN_SIGNALS.lock().unwrap() = [None; 5];
    SPRAY_SIGNALS.lock().unwrap().clear();
}

pub fn observe_m7_dragon_spray(level: mod_api::LevelRef, entity: u32) {
    let mut signals = SPRAY_SIGNALS.lock().unwrap();
    if signals.len() < 32 && !signals.contains(&(level, entity)) {
        signals.push((level, entity));
    }
}

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    pub timer: bool,
    pub boxes: bool,
    pub tracer: bool,
    pub title: bool,
    pub health: bool,
    pub confirm_death: bool,
    pub announce_spawn: bool,
    pub announce_lifetime: bool,
    pub announce_spray: bool,
    timer_style: TimerStyle,
    timer_symbol: bool,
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
            confirm_death: true,
            announce_spawn: true,
            announce_lifetime: true,
            announce_spray: true,
            timer_style: TimerStyle::Milliseconds,
            timer_symbol: true,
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
        out.confirm_death = boolean("confirm_death", out.confirm_death);
        out.announce_spawn = boolean("announce_spawn", out.announce_spawn);
        out.announce_lifetime = boolean("announce_lifetime", out.announce_lifetime);
        out.announce_spray = boolean("announce_spray", out.announce_spray);
        out.timer_symbol = boolean("timer_symbol", out.timer_symbol);
        out.timer_style = match object
            .get("timer_style")
            .and_then(serde_json::Value::as_str)
        {
            Some("seconds") => TimerStyle::Seconds,
            Some("ticks") => TimerStyle::Ticks,
            _ => TimerStyle::Milliseconds,
        };
        out.hud = boolean("hud", out.hud);
        out.hud_at = [number("hud_x", 10.0), number("hud_y", 10.0)];
        out.hud_scale = number("hud_scale", 2.0).clamp(0.5, 4.0);
        out
    }
}

#[derive(Clone, Copy, Debug)]
enum TimerStyle {
    Milliseconds,
    Seconds,
    Ticks,
}

#[derive(Default)]
struct Dragon {
    signal: Option<(Instant, u64)>,
    entity: Option<u32>,
    health: Option<(f32, [f64; 3])>,
    spawned: Option<u64>,
    times_spawned: u32,
    sprayed: bool,
    statue_seen: bool,
    statue_broken: bool,
}

impl Dragon {
    fn countdown(&self, tick: u64) -> Option<u64> {
        if self.entity.is_some() {
            return None;
        }
        self.signal
            .map(|(_, start)| SPAWN_TICKS.saturating_sub(tick.saturating_sub(start)))
            .filter(|&left| left > 0)
    }
}

#[derive(Default)]
pub(super) struct Tracker {
    dragons: [Dragon; 5],
    level: Option<mod_api::LevelRef>,
    title: Option<(usize, Instant)>,
    last_death: Option<usize>,
}

fn message(host: &mut dyn ClientHost, text: String) {
    let _ = host.chat_line(Text::literal(format!("[SkyCore] {text}")));
}

impl Tracker {
    pub(super) fn clear(&mut self) {
        if self.level.is_some() {
            *self = Self::default();
            reset_m7_dragon_packets();
        }
    }

    pub(super) fn scan(
        &mut self,
        host: &mut dyn ClientHost,
        level: mod_api::LevelRef,
        settings: &Settings,
        now: Instant,
    ) {
        if self.level != Some(level) {
            *self = Self {
                level: Some(level),
                ..Self::default()
            };
        }
        let signals = std::mem::take(&mut *SPAWN_SIGNALS.lock().unwrap());
        let sprays = std::mem::take(&mut *SPRAY_SIGNALS.lock().unwrap());
        let tick = server_tick();
        for (i, (dragon, statue)) in self.dragons.iter_mut().zip(&STATUES).enumerate() {
            if let Some(state) = level
                .block_state(host, statue.block)
                .and_then(|state| host.block_state_string(state))
            {
                if matches!(
                    state.as_str(),
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                ) {
                    if dragon.statue_seen {
                        dragon.statue_broken = true;
                        dragon.signal = None;
                    }
                } else {
                    dragon.statue_seen = true;
                }
            }
            if let Some((source, at, start)) = signals[i]
                && source == level
                && tick.saturating_sub(start) < SPAWN_TICKS
                && now.saturating_duration_since(at) < Duration::from_secs(15)
                && !dragon.statue_broken
                && dragon.signal.is_none()
                && dragon.entity.is_none()
            {
                dragon.signal = Some((at, start));
                if settings.title && self.title.is_none_or(|(_, then)| at >= then) {
                    self.title = Some((i, at));
                }
            }
            dragon.health = None;
        }
        let Some(entities) = level.entities_in(host, [0.0, -64.0, 28.0], [120.0, 65.0, 155.0])
        else {
            return;
        };
        for entity in entities {
            if !entity
                .kind(host)
                .is_some_and(|kind| kind.id(host) == "minecraft:ender_dragon")
            {
                continue;
            }
            let Some(pos) = entity.position(host) else {
                continue;
            };
            let id = entity.id();
            let matched = self
                .dragons
                .iter()
                .position(|dragon| dragon.entity == Some(id))
                .or_else(|| {
                    STATUES.iter().enumerate().position(|(i, statue)| {
                        let [min, max] = statue.bounds;
                        self.dragons[i].signal.is_some()
                            && self.dragons[i].entity.is_none()
                            && (0..3).all(|axis| (min[axis]..max[axis]).contains(&pos[axis]))
                    })
                });
            let Some(i) = matched else { continue };
            let dragon = &mut self.dragons[i];
            if dragon.entity.is_none() {
                dragon.entity = Some(id);
                dragon.spawned = Some(tick);
                dragon.times_spawned += 1;
                dragon.sprayed = false;
                if settings.announce_spawn {
                    message(
                        host,
                        format!(
                            "{} dragon spawned ({})",
                            STATUES[i].name, dragon.times_spawned
                        ),
                    );
                }
            }
            if let Some(hp) = host.living(entity).and_then(|living| living.health(host)) {
                if hp <= 0.0 {
                    self.died(host, settings, id);
                } else if hp.is_finite() {
                    dragon.health = Some((hp, pos));
                }
            }
        }
        for (source, id) in sprays {
            if source != level {
                continue;
            }
            let Some(stand) = host.entity(id).filter(|e| {
                e.kind(host)
                    .is_some_and(|kind| kind.id(host) == "minecraft:armor_stand")
            }) else {
                continue;
            };
            let Some(stand_pos) = stand.position(host) else {
                continue;
            };
            for (dragon, statue) in self.dragons.iter_mut().zip(&STATUES) {
                let Some((_, pos)) = dragon.health else {
                    continue;
                };
                let distance_sq: f64 = (0..3).map(|i| (stand_pos[i] - pos[i]).powi(2)).sum();
                if !dragon.sprayed
                    && distance_sq <= 64.0
                    && let Some(spawned) = dragon.spawned
                {
                    dragon.sprayed = true;
                    if settings.announce_spray {
                        let ticks = tick.saturating_sub(spawned);
                        message(
                            host,
                            format!("{} dragon was sprayed in {ticks} ticks.", statue.name),
                        );
                    }
                }
            }
        }
    }

    pub(super) fn died(&mut self, host: &mut dyn ClientHost, settings: &Settings, id: u32) {
        if let Some((i, dragon)) = self
            .dragons
            .iter_mut()
            .enumerate()
            .find(|(_, dragon)| dragon.entity == Some(id))
        {
            dragon.signal = None;
            dragon.entity = None;
            dragon.health = None;
            self.last_death = Some(i);
            if let Some(at) = dragon.spawned.take()
                && settings.announce_lifetime
            {
                let secs = server_tick().saturating_sub(at) as f32 / 20.0;
                message(
                    host,
                    format!("{} dragon was alive for {secs:.2}s.", STATUES[i].name),
                );
            }
        }
    }

    pub(super) fn chat(&mut self, host: &mut dyn ClientHost, settings: &Settings, line: &str) {
        if matches!(
            line,
            "[BOSS] Wither King: Oh, this one hurts!"
                | "[BOSS] Wither King: I have more of those."
                | "[BOSS] Wither King: My soul is disposable."
        ) && let Some(i) = self.last_death.take()
            && settings.confirm_death
        {
            message(host, format!("{} dragon counts.", STATUES[i].name));
        }
    }

    fn priority(&self) -> Option<usize> {
        self.dragons
            .iter()
            .enumerate()
            .filter_map(|(i, dragon)| dragon.signal.map(|at| (at, i)))
            .min()
            .map(|(_, i)| i)
    }
}

fn timer(ticks: u64, settings: &Settings) -> (String, u32) {
    let (text, unit) = match settings.timer_style {
        TimerStyle::Milliseconds => ((ticks * 50).to_string(), "ms"),
        TimerStyle::Seconds => (format!("{:.1}", ticks as f64 / 20.0), "s"),
        TimerStyle::Ticks => (ticks.to_string(), "t"),
    };
    let color = match ticks {
        0..=20 => 0xffff5555,
        21..=60 => 0xffffff55,
        _ => 0xff55ff55,
    };
    (
        if settings.timer_symbol {
            text + unit
        } else {
            text
        },
        color,
    )
}

pub(super) fn render(
    tracker: &Tracker,
    player: [f64; 3],
    settings: &Settings,
    lines: &mut Vec<WorldLine>,
    draw: &mut dyn mod_api::WorldDrawContext,
) {
    if !settings.enabled || tracker.level.is_none() {
        return;
    }
    let tick = server_tick();
    for (dragon, statue) in tracker.dragons.iter().zip(&STATUES) {
        if settings.boxes && dragon.signal.is_some() && !dragon.statue_broken {
            box_edges(
                lines,
                box_corners(statue.bounds[0], statue.bounds[1]),
                statue.color,
                WorldDepth::ThroughWalls,
            );
        }
        if settings.timer
            && let Some(left) = dragon.countdown(tick)
        {
            let (time, color) = timer(left, settings);
            let _ = draw.text(&WorldText::new(
                statue.spawn,
                format!("{}: {time}", &statue.name[..1]),
                color,
                WorldDepth::ThroughWalls,
            ));
        }
        if settings.health
            && let Some((hp, pos)) = dragon.health
        {
            let (scale, unit) = if hp >= 1e9 {
                (1e9, "b")
            } else if hp >= 1e6 {
                (1e6, "m")
            } else if hp >= 1e3 {
                (1e3, "k")
            } else {
                (1.0, "")
            };
            let color = if hp >= 750e6 {
                0xff55ff55
            } else if hp >= 500e6 {
                0xffffff55
            } else if hp >= 250e6 {
                0xffffaa00
            } else {
                0xffff5555
            };
            let _ = draw.text(&WorldText::new(
                pos,
                format!("{:.1}{unit}", hp / scale),
                color,
                WorldDepth::ThroughWalls,
            ));
        }
    }
    if settings.tracer
        && let Some(i) = tracker.priority()
        && tracker.dragons[i].countdown(tick).is_some()
    {
        lines.push(WorldLine::new(
            [player[0], player[1] + 1.62, player[2]],
            STATUES[i].spawn,
            STATUES[i].color,
            2.0,
            WorldDepth::ThroughWalls,
        ));
    }
}

pub(super) fn hud(
    tracker: &Tracker,
    draw: &mut dyn mod_api::DrawContext,
    settings: &Settings,
    now: Instant,
) {
    if !settings.enabled {
        return;
    }
    if settings.title
        && let Some((i, at)) = tracker.title
        && now.saturating_duration_since(at) < Duration::from_secs(2)
    {
        let title = format!("{} is spawning!", STATUES[i].name);
        let width = draw.text_width(&title);
        let text = Text::literal(title);
        {
            let [w, h] = draw.size();
            let _ = draw.gui_paint(&[
                mod_api::GuiDraw::Push(vec![
                    mod_api::client::hud_layout::PoseOp::Translate(w / 2.0 - width, h / 3.0),
                    mod_api::client::hud_layout::PoseOp::Scale(2.0, 2.0),
                ]),
                mod_api::GuiDraw::Text {
                    text,
                    x: 0,
                    y: 0,
                    color: STATUES[i].color,
                    shadow: true,
                },
                mod_api::GuiDraw::Pop,
            ]);
        }
    }
    if !settings.hud {
        return;
    }
    let Some(i) = tracker.priority() else { return };
    let Some(left) = tracker.dragons[i].countdown(server_tick()) else {
        return;
    };
    let (time, color) = timer(left, settings);
    let _ = draw.gui_paint(&[
        mod_api::GuiDraw::Push(vec![
            mod_api::client::hud_layout::PoseOp::Translate(settings.hud_at[0], settings.hud_at[1]),
            mod_api::client::hud_layout::PoseOp::Scale(settings.hud_scale, settings.hud_scale),
        ]),
        mod_api::GuiDraw::Text {
            text: Text::literal(format!("{}: {time}", &STATUES[i].name[..1])),
            x: 0,
            y: 0,
            color,
            shadow: false,
        },
        mod_api::GuiDraw::Pop,
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odin_flame_coordinates_identify_each_statue_before_spawn() {
        for (i, statue) in STATUES.iter().enumerate() {
            let [x, _, z] = statue.spawn.map(f64::floor);
            assert_eq!(signal_statue([x, 19.0, z]), Some(i));
            assert_eq!(signal_statue([x, 18.0, z]), None);
            assert_eq!(signal_statue([x + 0.5, 19.0, z]), None);
        }
    }

    #[test]
    fn timer_starts_at_five_seconds_and_stops_on_entity_arrival() {
        let mut dragon = Dragon {
            signal: Some((Instant::now(), 50)),
            ..Dragon::default()
        };
        let settings = Settings::default();
        assert_eq!(timer(dragon.countdown(50).unwrap(), &settings).0, "5000ms");
        assert_eq!(
            timer(dragon.countdown(130).unwrap(), &settings),
            ("1000ms".into(), 0xffff5555)
        );
        dragon.entity = Some(42);
        assert_eq!(dragon.countdown(50), None);
    }
}
