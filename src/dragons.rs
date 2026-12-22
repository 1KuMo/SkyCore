// SPDX-License-Identifier: BSD-3-Clause
//! Passive port of OdinFabric 0.3.6 WitherDragons and WitherDragonsEnum.
use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;

const SPAWN_TICKS: u64 = 100;
static SERVER_TICK: AtomicU64 = AtomicU64::new(0);
static WORLD_EPOCH: AtomicU64 = AtomicU64::new(0);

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

const BEST_PATH: &str = "skyblock_core/dragon_bests.json";
const MAX_EVENTS: usize = 256;
type Level = mod_api::LevelRef;

#[derive(Clone, Copy)]
enum Observation {
    Flames(usize, Instant),
    Spawn(u32, Option<usize>),
    Death(u32),
    Removed(u32),
    Spray(u32),
    StatueGone(usize),
}

#[derive(Clone, Copy)]
struct LiveDragon {
    pos: [f64; 3],
    statue: Option<usize>,
    hp: Option<f32>,
}

#[derive(Default)]
struct Packets {
    level: Option<Level>,
    events: Vec<(u64, Observation)>,
    live: BTreeMap<u32, LiveDragon>,
}

impl Packets {
    fn select_level(&mut self, level: Level) {
        if self.level != Some(level) {
            *self = Self {
                level: Some(level),
                ..Self::default()
            };
        }
    }

    fn push(&mut self, event: Observation) {
        if self.events.len() < MAX_EVENTS {
            self.events.push((server_tick(), event));
        }
    }
}

static PACKETS: OnceLock<Mutex<Packets>> = OnceLock::new();
static TITLE: Mutex<Option<(Level, &'static str, u32)>> = Mutex::new(None);
static TRACKING: AtomicBool = AtomicBool::new(false);

fn packets() -> &'static Mutex<Packets> {
    PACKETS.get_or_init(|| Mutex::new(Packets::default()))
}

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
        let mut packets = packets().lock().unwrap();
        packets.select_level(level);
        packets.push(Observation::Flames(i, Instant::now()));
    }
}

fn spawn_statue(pos: [f64; 3]) -> Option<usize> {
    STATUES.iter().position(|statue| {
        let [min, max] = statue.bounds;
        (0..3).all(|axis| (min[axis]..max[axis]).contains(&pos[axis]))
    })
}

pub fn observe_m7_dragon_spawn(level: Level, id: u32, pos: [f64; 3]) {
    if pos.iter().all(|coordinate| coordinate.is_finite()) {
        let mut packets = packets().lock().unwrap();
        packets.select_level(level);
        let statue = spawn_statue(pos);
        packets.live.insert(
            id,
            LiveDragon {
                pos,
                statue,
                hp: None,
            },
        );
        packets.push(Observation::Spawn(id, statue));
    }
}

pub fn observe_m7_dragon_health(level: Level, id: u32, hp: f32) {
    if !hp.is_finite() {
        return;
    }
    let mut packets = packets().lock().unwrap();
    if packets.level == Some(level)
        && let Some(dragon) = packets.live.get_mut(&id)
    {
        let died = hp <= 0.0 && dragon.hp.is_none_or(|old| old > 0.0);
        dragon.hp = Some(hp);
        if died {
            packets.push(Observation::Death(id));
        }
    }
}

pub fn observe_m7_dragon_position(level: Level, id: u32, pos: [f64; 3]) {
    let mut packets = packets().lock().unwrap();
    if packets.level == Some(level)
        && let Some(dragon) = packets.live.get_mut(&id)
        && pos.iter().all(|coordinate| coordinate.is_finite())
    {
        dragon.pos = pos;
    }
}

pub fn remove_m7_dragon_entity(level: Level, id: u32) {
    let mut packets = packets().lock().unwrap();
    if packets.level == Some(level) && packets.live.remove(&id).is_some() {
        packets.push(Observation::Removed(id));
    }
}

pub fn observing_m7_dragons() -> bool {
    TRACKING.load(Ordering::Relaxed)
}

pub fn m7_dragon_statue_at(pos: [i32; 3]) -> bool {
    observing_m7_dragons() && STATUES.iter().any(|statue| statue.block == pos)
}

pub fn observe_m7_dragon_statue_gone(level: Level, pos: [i32; 3]) {
    if let Some(i) = STATUES.iter().position(|statue| statue.block == pos) {
        let mut packets = packets().lock().unwrap();
        packets.select_level(level);
        packets.push(Observation::StatueGone(i));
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
    *packets().lock().unwrap() = Packets::default();
    *TITLE.lock().unwrap() = None;
    TRACKING.store(false, Ordering::Relaxed);
    WORLD_EPOCH.fetch_add(1, Ordering::Relaxed);
}

pub fn observe_m7_dragon_spray(level: Level, entity: u32) {
    let mut packets = packets().lock().unwrap();
    if packets.level == Some(level) && !packets.live.is_empty() {
        packets.push(Observation::Spray(entity));
    }
}

pub fn take_m7_dragon_title(level: Level) -> Option<(&'static str, u32)> {
    match TITLE.lock().unwrap().take() {
        Some((source, title, color)) if source == level => Some((title, color)),
        _ => None,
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
    pub outline: bool,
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
            outline: true,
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
        out.outline = boolean("outline", out.outline);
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
    signal: Option<(u64, u64, Instant)>,
    entity: Option<u32>,
    spawned: Option<u64>,
    times_spawned: u32,
    sprayed: bool,
    statue_broken: bool,
}

impl Dragon {
    fn countdown(&self, tick: u64, now: Instant) -> Option<u64> {
        let (start, _, received) = self.signal?;
        if self.spawned.is_some() {
            return None;
        }
        // A batch of queued pings must not run the countdown faster than 20 TPS.
        let elapsed = now.saturating_duration_since(received).as_millis() / 50;
        let ticks = tick
            .saturating_sub(start)
            .min(elapsed.min(SPAWN_TICKS.into()) as u64);
        Some(SPAWN_TICKS.saturating_sub(ticks))
    }
}

#[derive(Default)]
pub(super) struct Tracker {
    dragons: [Dragon; 5],
    level: Option<Level>,
    last_death: Option<usize>,
    sequence: u64,
    bests: Option<BTreeMap<String, f32>>,
    epoch: u64,
}

fn message(host: &mut dyn ClientHost, statue: &Statue, tail: Text) {
    let mut name = Text::literal(statue.name);
    name.style.color = Some(format!("#{:06x}", statue.color & 0x00ff_ffff));
    let _ = host.chat_line(Text::literal("[SkyCore] ").append(name).append(tail));
}

impl Tracker {
    pub(super) fn clear(&mut self) {
        if self.level.is_some() {
            self.reset(None);
            reset_m7_dragon_packets();
        }
    }

    fn reset(&mut self, level: Option<Level>) {
        *self = Self {
            level,
            bests: self.bests.take(),
            epoch: WORLD_EPOCH.load(Ordering::Relaxed),
            ..Self::default()
        };
    }

    pub(super) fn tick(&mut self, host: &mut dyn ClientHost, level: Level, settings: &Settings) {
        if self.level != Some(level) || self.epoch != WORLD_EPOCH.load(Ordering::Relaxed) {
            self.reset(Some(level));
        }
        TRACKING.store(true, Ordering::Relaxed);
        let events = {
            let mut packets = packets().lock().unwrap();
            packets.select_level(level);
            std::mem::take(&mut packets.events)
        };
        for (tick, event) in events {
            match event {
                Observation::Flames(i, received)
                    if self.dragons[i].signal.is_none()
                        && self.dragons[i].spawned.is_none()
                        && !self.dragons[i].statue_broken =>
                {
                    self.sequence += 1;
                    self.dragons[i].signal = Some((tick, self.sequence, received));
                    if settings.title {
                        let statue = &STATUES[i];
                        *TITLE.lock().unwrap() = Some((level, statue.name, statue.color));
                        let _ = host.play_local_sound(
                            &mod_api::SoundPlay::ui("minecraft:block.note_block.pling"),
                            0,
                        );
                    }
                }
                Observation::Spawn(id, Some(i)) => {
                    let dragon = &mut self.dragons[i];
                    dragon.entity = Some(id);
                    self.set_alive(host, settings, i, tick);
                }
                Observation::Death(id) => {
                    if let Some(i) = self.dragon_index(id) {
                        self.finish(host, settings, i, Some(tick));
                    }
                }
                Observation::Removed(id) => {
                    if let Some(i) = self.dragon_index(id) {
                        let dragon = &mut self.dragons[i];
                        dragon.entity = None;
                        dragon.signal = None;
                        dragon.spawned = None;
                    }
                }
                Observation::StatueGone(i) => {
                    self.dragons[i].statue_broken = true;
                    self.finish(host, settings, i, None);
                }
                Observation::Spray(id) => self.spray(host, settings, id, tick),
                Observation::Flames(..) | Observation::Spawn(_, None) => {}
            }
        }
    }

    fn dragon_index(&self, id: u32) -> Option<usize> {
        self.dragons
            .iter()
            .position(|dragon| dragon.entity == Some(id))
    }

    fn set_alive(&mut self, host: &mut dyn ClientHost, settings: &Settings, i: usize, tick: u64) {
        let dragon = &mut self.dragons[i];
        if dragon.signal.is_some() && dragon.spawned.is_none() {
            dragon.spawned = Some(tick);
            dragon.times_spawned += 1;
            dragon.sprayed = false;
            if settings.announce_spawn {
                message(
                    host,
                    &STATUES[i],
                    Text::literal(format!(" dragon spawned ({})", dragon.times_spawned)),
                );
            }
        }
    }

    fn spray(&mut self, host: &mut dyn ClientHost, settings: &Settings, id: u32, tick: u64) {
        let Some(stand_pos) = host
            .entity(id)
            .filter(|e| {
                e.kind(host)
                    .is_some_and(|kind| kind.id(host) == "minecraft:armor_stand")
            })
            .and_then(|stand| stand.position(host))
        else {
            return;
        };
        let packets = packets().lock().unwrap();
        for (dragon, statue) in self.dragons.iter_mut().zip(&STATUES) {
            if let Some((at, pos)) = dragon
                .spawned
                .zip(dragon.entity.and_then(|id| packets.live.get(&id)))
                && !dragon.sprayed
                && (0..3)
                    .map(|i| (pos.pos[i] - stand_pos[i]).powi(2))
                    .sum::<f64>()
                    <= 64.0
            {
                dragon.sprayed = true;
                if settings.announce_spray {
                    let count = tick.saturating_sub(at);
                    let unit = if count == 1 { "tick" } else { "ticks" };
                    message(
                        host,
                        statue,
                        Text::literal(format!(" dragon was sprayed in {count} {unit}.")),
                    );
                }
            }
        }
    }

    pub(super) fn died(&mut self, host: &mut dyn ClientHost, settings: &Settings, id: u32) {
        if let Some(i) = self.dragon_index(id) {
            self.finish(host, settings, i, Some(server_tick()));
        }
    }

    fn finish(
        &mut self,
        host: &mut dyn ClientHost,
        settings: &Settings,
        i: usize,
        death_tick: Option<u64>,
    ) {
        let dragon = &mut self.dragons[i];
        let spawned = dragon.spawned.take();
        if dragon.signal.take().is_none() && dragon.entity.is_none() {
            return;
        }
        dragon.entity = None;
        self.last_death = Some(i);
        if let Some((tick, at)) = death_tick.zip(spawned)
            && settings.announce_lifetime
        {
            self.lifetime(host, i, tick.saturating_sub(at) as f32 / 20.0);
        }
    }

    fn lifetime(&mut self, host: &mut dyn ClientHost, i: usize, secs: f32) {
        let Ok(path) = mod_api::ConfigPath::new(BEST_PATH) else {
            return;
        };
        let bests = self.bests.get_or_insert_with(|| {
            host.data_files()
                .read(&path)
                .ok()
                .filter(|bytes| bytes.len() <= 4096)
                .and_then(|bytes| serde_json::from_slice::<BTreeMap<String, f32>>(&bytes).ok())
                .unwrap_or_default()
        });
        let name = STATUES[i].name;
        let old = bests.get(name).copied().unwrap_or(9999.0);
        let annotation = if secs < old {
            bests.insert(name.into(), secs);
            if let Ok(bytes) = serde_json::to_vec_pretty(bests) {
                let _ = host.data_files().write(&path, &bytes);
            }
            let mut best = Text::literal("New PB");
            best.style.bold = Some(true);
            best.style.color = Some("light_purple".into());
            Text::literal(" (")
                .append(best)
                .append(Text::literal(format!(") Old PB was {old}")))
        } else {
            Text::literal(format!(" ({old})"))
        };
        message(
            host,
            &STATUES[i],
            Text::literal(format!(" was alive for {secs}s!")).append(annotation),
        );
    }

    pub(super) fn chat(&mut self, host: &mut dyn ClientHost, settings: &Settings, line: &str) {
        let Some(level) = self.level.filter(|_| settings.enabled) else {
            return;
        };
        if matches!(
            line,
            "[BOSS] Wither King: Oh, this one hurts!"
                | "[BOSS] Wither King: I have more of those."
                | "[BOSS] Wither King: My soul is disposable."
        ) {
            self.tick(host, level, settings);
            if let Some(i) = self.last_death.take().or_else(|| {
                self.dragons
                    .iter()
                    .position(|dragon| dragon.signal.is_some())
            }) {
                if settings.confirm_death {
                    message(host, &STATUES[i], Text::literal(" dragon counts."));
                }
                self.finish(host, settings, i, None);
                self.last_death = None;
            }
        }
    }

    pub(super) fn outline(&self, level: Level, id: u32) -> Option<u32> {
        let packets = packets().lock().unwrap();
        if self.level != Some(level) || packets.level != Some(level) {
            return None;
        }
        let dragon = packets.live.get(&id)?;
        dragon.alive().then(|| dragon.color() & 0x00ff_ffff)
    }

    fn priority(&self) -> Option<usize> {
        self.dragons
            .iter()
            .enumerate()
            .filter_map(|(i, dragon)| dragon.signal.map(|(_, order, _)| (order, i)))
            .min()
            .map(|(_, i)| i)
    }
}

impl LiveDragon {
    fn alive(self) -> bool {
        self.hp.is_none_or(|hp| hp > 0.0)
    }

    fn color(self) -> u32 {
        self.statue.map_or(0xffffffff, |i| STATUES[i].color)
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
    host: &dyn ClientHost,
    settings: &Settings,
    lines: &mut Vec<WorldLine>,
    draw: &mut dyn mod_api::WorldDrawContext,
) {
    if !settings.enabled || tracker.level.is_none() {
        return;
    }
    let tick = server_tick();
    let now = Instant::now();
    for (dragon, statue) in tracker.dragons.iter().zip(&STATUES) {
        if settings.boxes && dragon.signal.is_some() && !dragon.statue_broken {
            let first = lines.len();
            box_edges(
                lines,
                box_corners(statue.bounds[0], statue.bounds[1]),
                statue.color,
                WorldDepth::Tested,
            );
            for edge in &mut lines[first..] {
                edge.width = 3.0;
            }
        }
        if settings.timer
            && let Some(left) = dragon.countdown(tick, now)
        {
            let (time, color) = timer(left, settings);
            let _ = draw.text(
                &WorldText::new(
                    statue.spawn,
                    format!("{}: {time}", &statue.name[..1]),
                    color,
                    WorldDepth::ThroughWalls,
                )
                .scale(5.0),
            );
        }
    }
    if settings.health {
        let packets = packets().lock().unwrap();
        for (&id, dragon) in packets
            .live
            .iter()
            .filter(|(_, dragon)| packets.level == tracker.level && dragon.alive())
        {
            let mut pos = host
                .entity(id)
                .filter(|entity| {
                    entity
                        .kind(host)
                        .is_some_and(|kind| kind.id(host) == "minecraft:ender_dragon")
                })
                .and_then(|entity| entity.position(host))
                .unwrap_or(dragon.pos);
            pos[1] += 3.0;
            let name = dragon.statue.map_or("Dragon", |i| STATUES[i].name);
            let (hp, color) = dragon
                .hp
                .map_or_else(|| ("?".into(), dragon.color()), health_label);
            let text = format!("{name}: {hp}");
            let _ =
                draw.text(&WorldText::new(pos, text, color, WorldDepth::ThroughWalls).scale(5.0));
        }
    }
    if settings.tracer
        && let Some(i) = tracker.priority()
        && tracker.dragons[i].spawned.is_none()
        && let Some(camera) = host.camera()
    {
        let [yaw, pitch] =
            [camera.yaw, camera.pitch].map(|degrees| f64::from(degrees).to_radians());
        let forward = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        lines.push(WorldLine::new(
            std::array::from_fn(|axis| camera.position[axis] + forward[axis]),
            STATUES[i].spawn,
            STATUES[i].color,
            3.0,
            WorldDepth::Tested,
        ));
    }
}

pub(super) fn hud(tracker: &Tracker, draw: &mut dyn mod_api::DrawContext, settings: &Settings) {
    if !settings.enabled || !settings.hud {
        return;
    }
    let Some(i) = tracker.priority() else { return };
    let Some(left) = tracker.dragons[i].countdown(server_tick(), Instant::now()) else {
        return;
    };
    let (time, color) = timer(left, settings);
    let statue = &STATUES[i];
    let mut prefix = Text::literal(format!("{}: ", &statue.name[..1]));
    prefix.style.color = Some(format!("#{:06x}", statue.color & 0x00ff_ffff));
    let mut time = Text::literal(time);
    time.style.color = Some(format!("#{:06x}", color & 0x00ff_ffff));
    let _ = draw.gui_paint(&[
        mod_api::GuiDraw::Push(vec![
            mod_api::client::hud_layout::PoseOp::Translate(settings.hud_at[0], settings.hud_at[1]),
            mod_api::client::hud_layout::PoseOp::Scale(settings.hud_scale, settings.hud_scale),
        ]),
        mod_api::GuiDraw::Text {
            text: Text::literal("").append(prefix).append(time),
            x: 0,
            y: 0,
            color: 0xffffffff,
            shadow: false,
        },
        mod_api::GuiDraw::Pop,
    ]);
}

fn health_label(hp: f32) -> (String, u32) {
    let text = if hp >= 1e9 {
        format!("{:.1}b", hp / 1e9)
    } else if hp >= 1e6 {
        format!("{:.1}m", hp / 1e6)
    } else if hp >= 1e3 {
        format!("{:.1}k", hp / 1e3)
    } else {
        (hp as u32).to_string()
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
    (text, color)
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
    fn countdown_limits_batched_pings_and_only_ends_on_actual_spawn() {
        let start = Instant::now();
        let mut dragon = Dragon {
            signal: Some((50, 1, start)),
            ..Dragon::default()
        };
        let settings = Settings::default();
        assert_eq!(
            timer(dragon.countdown(50, start).unwrap(), &settings).0,
            "5000ms"
        );
        let four_seconds = start + Duration::from_secs(4);
        assert_eq!(dragon.countdown(130, four_seconds), Some(20));
        assert_eq!(
            timer(dragon.countdown(250, four_seconds).unwrap(), &settings),
            ("1000ms".into(), 0xffff5555)
        );
        assert_eq!(
            dragon.countdown(155, start + Duration::from_secs(6)),
            Some(0)
        );
        dragon.spawned = Some(156);
        assert_eq!(dragon.countdown(156, start + Duration::from_secs(6)), None);
    }

    #[test]
    fn odin_hp_format_keeps_exact_color_thresholds_and_integer_low_health() {
        assert_eq!(health_label(1e9), ("1.0b".into(), 0xff55ff55));
        assert_eq!(health_label(500e6), ("500.0m".into(), 0xffffff55));
        assert_eq!(health_label(250e6), ("250.0m".into(), 0xffffaa00));
        assert_eq!(health_label(1200.0), ("1.2k".into(), 0xffff5555));
        assert_eq!(health_label(200.9), ("200".into(), 0xffff5555));
    }
}
