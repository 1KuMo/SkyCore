//! Odin's three F7 devices. Authoritative received block updates only:
//! no simulated clicks, chat commands, aiming, shooting or world mutations.
use mod_api::{
    ClientHost, LevelRef, RenderLevelStageEvent, WorldDepth, WorldLine, WorldQuad, WorldText,
};
use serde_json::Value;
use std::{
    collections::{HashSet, VecDeque},
    sync::Mutex,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
static ACTIVE_NAME: Mutex<Option<(LevelRef, Instant)>> = Mutex::new(None);
static COMPLETION_TITLE: AtomicBool = AtomicBool::new(false);
pub fn observe_active_device_name(level: LevelRef) {
    *ACTIVE_NAME.lock().unwrap() = Some((level, Instant::now()));
}
pub fn take_device_completion_title() -> bool {
    COMPLETION_TITLE.swap(false, Ordering::Relaxed)
}

type Pos = [i32; 3];
const START: Pos = [110, 121, 91];
const TARGETS: [Pos; 9] = [
    [68, 130, 50],
    [66, 130, 50],
    [64, 130, 50],
    [68, 128, 50],
    [66, 128, 50],
    [64, 128, 50],
    [68, 126, 50],
    [66, 126, 50],
    [64, 126, 50],
];
const ALIGN: [[i8; 25]; 9] = [
    [
        7, 7, -1, -1, -1, 1, -1, -1, -1, -1, 1, 3, 3, 3, 3, -1, -1, -1, -1, 1, -1, -1, -1, 7, 1,
    ],
    [
        -1, -1, 7, 7, 5, -1, 7, 1, -1, 5, -1, -1, -1, -1, -1, -1, 7, 5, -1, 1, -1, -1, 7, 7, 1,
    ],
    [
        7, 7, -1, -1, -1, 1, -1, -1, -1, -1, 1, 3, -1, 7, 5, -1, -1, -1, -1, 5, -1, -1, -1, 3, 3,
    ],
    [
        5, 3, 3, 3, -1, 5, -1, -1, -1, -1, 7, 7, -1, -1, -1, 1, -1, -1, -1, -1, 1, 3, 3, 3, -1,
    ],
    [
        5, 3, 3, 3, 3, 5, -1, -1, -1, 1, 7, 7, -1, -1, 1, -1, -1, -1, -1, 1, -1, 7, 7, 7, 1,
    ],
    [
        7, 7, 7, 7, -1, 1, -1, -1, -1, -1, 1, 3, 3, 3, 3, -1, -1, -1, -1, 1, -1, 7, 7, 7, 1,
    ],
    [
        -1, -1, -1, -1, -1, 1, -1, 1, -1, 1, 1, -1, 1, -1, 1, 1, -1, 1, -1, 1, -1, -1, -1, -1, -1,
    ],
    [
        -1, -1, -1, -1, -1, 1, 3, 3, 3, 3, -1, -1, -1, -1, 1, 7, 7, 7, 7, 1, -1, -1, -1, -1, -1,
    ],
    [
        -1, -1, -1, -1, -1, -1, 1, -1, 1, -1, 7, 1, 7, 1, 3, 1, -1, 1, -1, 1, -1, -1, -1, -1, -1,
    ],
];

#[derive(Clone, Debug)]
pub struct Settings {
    pub simon: bool,
    pub align: bool,
    pub arrows: bool,
    pub completion_alert: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            simon: true,
            align: true,
            arrows: true,
            completion_alert: true,
        }
    }
}
impl Settings {
    pub fn load(v: &Value) -> Self {
        Self {
            simon: v["simon_says"].as_bool().unwrap_or(true),
            align: v["arrow_align"].as_bool().unwrap_or(true),
            arrows: v["arrows_device"].as_bool().unwrap_or(true),
            completion_alert: v["completion_alert"].as_bool().unwrap_or(true),
        }
    }
}
#[derive(Clone)]
struct Update {
    level: LevelRef,
    at: Instant,
    pos: Pos,
    old: String,
    new: String,
}
#[derive(Default)]
struct Inbox {
    updates: VecDeque<Update>,
    overflow: bool,
    level: Option<LevelRef>,
    states: Vec<(Pos, String)>,
}
static INBOX: Mutex<Inbox> = Mutex::new(Inbox {
    updates: VecDeque::new(),
    overflow: false,
    level: None,
    states: Vec::new(),
});
impl Inbox {
    fn previous(&mut self, pos: Pos, local_old: String, new: &str) -> Option<String> {
        if let Some((_, previous)) = self.states.iter_mut().find(|(p, _)| *p == pos) {
            if previous == new {
                return None;
            }
            return Some(std::mem::replace(previous, new.to_owned()));
        }
        self.states.push((pos, new.to_owned()));
        Some(local_old)
    }
}
type Frames = (LevelRef, Instant, Vec<(Pos, i8)>);
static FRAMES: Mutex<Option<Frames>> = Mutex::new(None);

/// Called by the pinned remote-block observer, in received packet order.
pub fn device_block_position([x, y, z]: Pos) -> bool {
    (matches!(x, 110 | 111) && (120..=123).contains(&y) && (91..=95).contains(&z))
        || TARGETS.contains(&[x, y, z])
}
pub fn observe_device_block(level: LevelRef, pos: Pos, old: String, new: String) {
    if !device_block_position(pos) {
        return;
    }
    let mut inbox = INBOX.lock().unwrap();
    if inbox.level != Some(level) {
        *inbox = Inbox {
            level: Some(level),
            ..Inbox::default()
        };
    }
    // The local button may already be powered by vanilla prediction.
    // Keep received server states separately so confirmation is not lost.
    let Some(old) = inbox.previous(pos, old, &new) else {
        return;
    };
    if inbox.updates.len() >= 256 {
        inbox.updates.clear();
        inbox.overflow = true;
    }
    inbox.updates.push_back(Update {
        level,
        at: Instant::now(),
        pos,
        old,
        new,
    });
}
pub fn observe_device_frames(level: LevelRef, frames: Vec<(Pos, i8)>) {
    *FRAMES.lock().unwrap() = Some((level, Instant::now(), frames));
}
fn is(state: &str, name: &str) -> bool {
    state.split('[').next() == Some(name)
}
fn button_on(state: &str) -> bool {
    is(state, "minecraft:stone_button") && state.contains("powered=true")
}
fn grid([x, y, z]: Pos) -> bool {
    x == 111 && (120..=123).contains(&y) && (92..=95).contains(&z)
}
fn frame_position(i: usize) -> Pos {
    [-2, 120 + (i % 5) as i32, 75 + (i / 5) as i32]
}

#[derive(Default)]
struct Simon {
    order: Vec<Pos>,
    next: usize,
    first: bool,
    ready: bool,
    last_light: Option<Instant>,
}
impl Simon {
    fn reset(&mut self, first: bool) {
        *self = Self {
            first,
            ..Self::default()
        };
    }
    fn update(&mut self, pos: Pos, old: &str, new: &str, at: Instant) {
        if pos == START && button_on(new) {
            self.reset(true);
            return;
        }
        if grid(pos)
            && is(old, "minecraft:sea_lantern")
            && is(new, "minecraft:obsidian")
            && !self.order.contains(&pos)
        {
            self.order.push(pos);
            self.last_light = Some(at);
            self.ready = false;
            // Odin's special initial sequence: swap the first two signals,
            // then remove the repeated start when the third arrives.
            if self.first {
                if self.order.len() == 2 {
                    self.order.reverse();
                } else if self.order.len() == 3 {
                    self.order.remove(1);
                }
            }
        }
        let lamp = [111, pos[1], pos[2]];
        if pos[0] == 110 && grid(lamp) && button_on(new) {
            if let Some(index) = self.order.iter().position(|p| *p == lamp) {
                self.next = index + 1;
                if self.next >= self.order.len() {
                    self.reset(false);
                }
            }
        }
    }
}
/// Shape matching uses missing frame positions as part of the puzzle identity.
/// A partially received board does not match an arbitrary layout.
fn align_clicks(rotations: &[i8; 25]) -> Vec<(usize, u8)> {
    let candidates = ALIGN
        .iter()
        .filter(|pattern| {
            pattern
                .iter()
                .zip(rotations)
                .all(|(target, current)| (*target == -1) == (*current == -1))
        })
        .collect::<Vec<_>>();
    if candidates.len() != 1 {
        return vec![];
    }
    candidates[0]
        .iter()
        .zip(rotations)
        .enumerate()
        .filter_map(|(i, (target, current))| {
            if *target < 0 {
                return None;
            }
            let n = (*target - *current).rem_euclid(8) as u8;
            (n > 0).then_some((i, n))
        })
        .collect()
}

#[derive(Default)]
pub struct Devices {
    level: Option<LevelRef>,
    pub phase: bool,
    simon: Simon,
    marked: HashSet<Pos>,
    target: Option<Pos>,
    align: Vec<(usize, u8)>,
    near_simon: bool,
    near_arrows: bool,
    completed: bool,
    notification: Option<&'static str>,
}
impl Devices {
    pub fn completion_chat(&mut self, host: &dyn ClientHost, line: &str) {
        let Some(name) = completion_player(line) else {
            return;
        };
        if crate::client_local_name(host).as_deref() == Some(name) {
            self.complete(host, "Chat");
        }
    }

    fn complete(&mut self, host: &dyn ClientHost, method: &'static str) {
        if let Some(at) = host.local_player().and_then(|p| p.entity().position(host)) {
            self.complete_at(at, method);
        }
    }

    fn complete_at(&mut self, at: [f64; 3], method: &'static str) {
        if self.phase && !self.completed && in_arrow_room(at) {
            self.completed = true;
            self.marked.clear();
            self.target = None;
            self.notification = Some(method);
        }
    }

    pub fn flush_notification(&mut self, host: &mut dyn ClientHost, s: &Settings) {
        let Some(method) = self.notification.take() else {
            return;
        };
        if !s.arrows || !s.completion_alert {
            return;
        }
        let _ = host.chat_line(mod_api::Text::literal(format!(
            "§3Odin §8»§r §aSharp shooter device complete §7({method})"
        )));
        COMPLETION_TITLE.store(true, Ordering::Relaxed);
        let _ = host.play_local_sound(
            &mod_api::SoundPlay::ui("minecraft:block.note_block.pling"),
            0,
        );
    }
    pub fn chat(&mut self, line: &str) {
        match line {
            "[BOSS] Goldor: Who dares trespass into my domain?" => {
                self.clear();
                self.phase = true;
                self.simon.reset(true);
            }
            "The Core entrance is opening!"
            | "[BOSS] Necron: You went further than any human before, congratulations." => {
                self.clear()
            }
            _ => {}
        }
    }
    fn clear(&mut self) {
        self.phase = false;
        self.simon.reset(true);
        self.marked.clear();
        self.target = None;
        self.align.clear();
        self.near_simon = false;
        self.near_arrows = false;
        self.completed = false;
        self.notification = None;
        COMPLETION_TITLE.store(false, Ordering::Relaxed);
    }
    pub fn tick(&mut self, host: &dyn ClientHost, in_dungeon: bool, s: &Settings) {
        let level = host.local_player().and_then(|p| p.level(host));
        if level != self.level || !in_dungeon {
            self.clear();
            self.level = level;
        }
        let mut inbox = INBOX.lock().unwrap();
        if inbox.overflow {
            self.clear();
            inbox.overflow = false;
        }
        let updates = inbox.updates.drain(..).collect::<Vec<_>>();
        drop(inbox);
        if !self.phase {
            return;
        }
        let Some(level) = level else {
            return;
        };
        let active = ACTIVE_NAME.lock().unwrap().take();
        if s.arrows
            && active
                .is_some_and(|(scope, at)| scope == level && at.elapsed() < Duration::from_secs(2))
        {
            self.complete(host, "Entity");
        }
        for u in updates
            .into_iter()
            .filter(|u| u.level == level && u.at.elapsed() < Duration::from_secs(2))
        {
            if s.simon {
                self.simon.update(u.pos, &u.old, &u.new, u.at);
            }
            if s.arrows && TARGETS.contains(&u.pos) {
                if is(&u.old, "minecraft:emerald_block") && is(&u.new, "minecraft:blue_terracotta")
                {
                    self.marked.insert(u.pos);
                    if self.target == Some(u.pos) {
                        self.target = None;
                    }
                } else if is(&u.old, "minecraft:blue_terracotta")
                    && is(&u.new, "minecraft:emerald_block")
                {
                    self.marked.remove(&u.pos);
                    self.target = Some(u.pos);
                }
            }
        }
        let pos = host
            .local_player()
            .and_then(|p| p.entity().position(host))
            .unwrap_or([f64::INFINITY; 3]);
        let distance = |target: [f64; 3]| {
            pos.iter()
                .zip(target)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
        };
        self.near_simon = distance([110.0, 121.0, 93.0]) < 400.0;
        self.near_arrows = distance([66.0, 128.0, 50.0]) < 1024.0;
        if s.simon && self.near_simon {
            // A sequence is actionable only once the server restores buttons.
            let buttons = (120..=123)
                .flat_map(|y| (92..=95).map(move |z| [110, y, z]))
                .filter(|p| {
                    level
                        .block_state(host, *p)
                        .and_then(|b| host.block_state_string(b))
                        .is_some_and(|b| is(&b, "minecraft:stone_button"))
                })
                .count();
            if buttons > 8
                && self
                    .simon
                    .last_light
                    .is_some_and(|at| at.elapsed() > Duration::from_millis(550))
            {
                self.simon.first = false;
                self.simon.ready = true;
            } else if buttons == 0 && self.simon.ready {
                self.simon.reset(false);
            }
        }
        self.align.clear();
        if s.align && distance([0.0, 120.0, 77.0]) <= 200.0 {
            let frames = FRAMES.lock().unwrap();
            if let Some((scope, at, frames)) = &*frames {
                if *scope == level && at.elapsed() < Duration::from_secs(1) {
                    let mut rotations = [-1; 25];
                    for (i, current) in rotations.iter_mut().enumerate() {
                        let matches = frames
                            .iter()
                            .filter(|(p, _)| *p == frame_position(i))
                            .collect::<Vec<_>>();
                        if matches.len() > 1 {
                            rotations = [-1; 25];
                            break;
                        }
                        if let Some((_, rotation)) = matches.first() {
                            *current = rotation.rem_euclid(8);
                        }
                    }
                    self.align = align_clicks(&rotations);
                }
            }
        }
    }
    pub fn render(
        &self,
        _host: &dyn ClientHost,
        event: &mut RenderLevelStageEvent<'_>,
        s: &Settings,
        lines: &mut Vec<WorldLine>,
        quads: &mut Vec<WorldQuad>,
    ) {
        if !self.phase {
            return;
        }
        // Odin renders observed signals immediately, including while the
        // sequence is being shown; it does not wait for buttons to reappear.
        if s.simon {
            for (i, [x, y, z]) in self.simon.order.iter().skip(self.simon.next).enumerate() {
                let color = match i {
                    0 => 0xff55ff55,
                    1 => 0xffffaa00,
                    _ => 0xffff5555,
                };
                device_box(
                    lines,
                    quads,
                    [*x as f64 - 0.15, *y as f64 + 0.37, *z as f64 + 0.3],
                    [*x as f64 + 0.05, *y as f64 + 0.63, *z as f64 + 0.7],
                    color & 0x00ffffff | 0x7f000000,
                    true,
                    WorldDepth::Tested,
                );
            }
        }
        if s.arrows {
            for [x, y, z] in &self.marked {
                device_box(
                    lines,
                    quads,
                    [*x as f64, *y as f64, *z as f64],
                    [*x as f64 + 1.0, *y as f64 + 1.0, *z as f64 + 1.0],
                    0x7f55ffff,
                    false,
                    WorldDepth::Tested,
                );
            }
            if let Some([x, y, z]) = self.target {
                device_box(
                    lines,
                    quads,
                    [x as f64, y as f64, z as f64],
                    [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0],
                    0x7fff55ff,
                    false,
                    WorldDepth::Tested,
                );
            }
        }
        if s.align {
            for (i, n) in &self.align {
                let [x, y, z] = frame_position(*i);
                let color = if *n < 3 {
                    0xff55ff55
                } else if *n < 5 {
                    0xffffaa00
                } else {
                    0xffff5555
                };
                let _ = event.draw.text(&WorldText::new(
                    [x as f64 + 0.2, y as f64 + 0.6, z as f64 + 0.5],
                    n.to_string(),
                    color,
                    WorldDepth::ThroughWalls,
                ));
            }
        }
    }
}

fn in_arrow_room([x, y, z]: [f64; 3]) -> bool {
    (20.0..89.0).contains(&x) && (100.0..151.0).contains(&y) && (30.0..51.0).contains(&z)
}
fn completion_player(line: &str) -> Option<&str> {
    let (name, suffix) = line.split_once(" completed a device! (")?;
    let bytes = suffix.as_bytes();
    ((!name.is_empty() && name.len() <= 16)
        && bytes.len() == 4
        && bytes[0].is_ascii_digit()
        && bytes[1] == b'/'
        && bytes[2].is_ascii_digit()
        && bytes[3] == b')')
        .then_some(name)
}

// RenderUtils.drawStyledBox FILLED_OUTLINE halves fill alpha and inflates
// the fill by 5e-5; its outline retains the configured alpha and is 3px wide.
// ArrowsDevice uses drawFilledBox, with no outline at all.
fn device_box(
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
    min: [f64; 3],
    max: [f64; 3],
    color: u32,
    outline: bool,
    depth: WorldDepth,
) {
    let c = |min: [f64; 3], max: [f64; 3]| {
        [
            [min[0], min[1], min[2]],
            [min[0], max[1], min[2]],
            [max[0], max[1], min[2]],
            [max[0], min[1], min[2]],
            [min[0], min[1], max[2]],
            [min[0], max[1], max[2]],
            [max[0], max[1], max[2]],
            [max[0], min[1], max[2]],
        ]
    };
    let inflation = if outline { 0.00005 } else { 0.0 };
    let corners = c(min.map(|v| v - inflation), max.map(|v| v + inflation));
    let fill = if outline {
        ((color >> 24) / 2) << 24 | color & 0xffffff
    } else {
        color
    };
    for [a, b, c, d] in [
        [0, 1, 2, 3],
        [4, 7, 6, 5],
        [0, 4, 5, 1],
        [3, 2, 6, 7],
        [0, 3, 7, 4],
        [1, 5, 6, 2],
    ] {
        quads.push(WorldQuad::new(
            [corners[a], corners[b], corners[c], corners[d]],
            fill,
            depth,
        ));
    }
    if outline {
        let corners = c(min, max);
        for (a, b) in [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ] {
            lines.push(WorldLine::new(corners[a], corners[b], color, 3.0, depth));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn i4_completion_is_room_phase_and_once_scoped_and_resets_the_overlay() {
        assert_eq!(
            completion_player("Alice completed a device! (1/7)"),
            Some("Alice")
        );
        assert_eq!(completion_player("Alice completed a device! (10/7)"), None);
        assert_eq!(
            completion_player("Alice completed a device! (1/7) extra"),
            None
        );
        let mut d = Devices::default();
        d.marked.insert(TARGETS[0]);
        d.target = Some(TARGETS[1]);
        d.complete_at([66.0, 128.0, 50.0], "Chat");
        assert!(!d.completed);
        d.phase = true;
        d.complete_at([66.0, 128.0, 51.0], "Chat");
        assert!(!d.completed);
        d.complete_at([66.0, 128.0, 50.0], "Chat");
        assert!(d.completed && d.marked.is_empty() && d.target.is_none());
        assert_eq!(d.notification, Some("Chat"));
        d.notification = None;
        d.complete_at([66.0, 128.0, 50.0], "Entity");
        assert!(d.notification.is_none());
    }
    #[test]
    fn device_rendering_keeps_odin_fill_alpha_and_outline_style() {
        let (mut lines, mut quads) = (Vec::new(), Vec::new());
        device_box(
            &mut lines,
            &mut quads,
            [68.0, 130.0, 50.0],
            [69.0, 131.0, 51.0],
            0x7f55ffff,
            false,
            WorldDepth::Tested,
        );
        assert!(lines.is_empty());
        assert_eq!(quads.len(), 6);
        assert!(
            quads
                .iter()
                .all(|q| q.color == 0x7f55ffff && q.depth == WorldDepth::Tested)
        );
        quads.clear();
        device_box(
            &mut lines,
            &mut quads,
            [110.85, 121.37, 92.3],
            [111.05, 121.63, 92.7],
            0x7f55ff55,
            true,
            WorldDepth::Tested,
        );
        assert_eq!(lines.len(), 12);
        assert!(
            lines
                .iter()
                .all(|l| l.color == 0x7f55ff55 && l.width == 3.0)
        );
        assert!(quads.iter().all(|q| q.color == 0x3f55ff55));
    }
    #[test]
    fn server_button_confirmation_is_not_lost_to_local_prediction_or_duplicated() {
        let mut inbox = Inbox::default();
        let pos = [110, 121, 92];
        let on = "minecraft:stone_button[powered=true]";
        let mut simon = Simon {
            order: vec![[111, 121, 92], [111, 122, 93]],
            ..Simon::default()
        };
        // A first received confirmation can equal the already-predicted state.
        let old = inbox.previous(pos, on.into(), on).unwrap();
        simon.update(pos, &old, on, Instant::now());
        assert_eq!(simon.next, 1);
        assert!(inbox.previous(pos, on.into(), on).is_none());
        let off = "minecraft:stone_button[powered=false]";
        assert_eq!(inbox.previous(pos, on.into(), off).as_deref(), Some(on));
        assert_eq!(inbox.previous(pos, on.into(), on).as_deref(), Some(off));
    }
    #[test]
    fn arrow_align_recognizes_all_nine_shapes_and_modulo_click_counts() {
        for target in ALIGN {
            let mut board = target;
            for r in &mut board {
                if *r >= 0 {
                    *r = (*r + 3) % 8;
                }
            }
            let result = align_clicks(&board);
            assert_eq!(result.len(), target.iter().filter(|r| **r >= 0).count());
            assert!(result.iter().all(|(_, n)| *n == 5));
            assert!(align_clicks(&target).is_empty());
        }
        assert!(align_clicks(&[-1; 25]).is_empty());
        let mut partial = ALIGN[0];
        partial[0] = -1;
        assert!(align_clicks(&partial).is_empty());
    }
    #[test]
    fn simon_consumes_only_server_signals_and_server_button_acknowledgements() {
        let mut simon = Simon::default();
        let t = Instant::now();
        for pos in [[111, 120, 92], [111, 121, 94]] {
            simon.update(pos, "minecraft:sea_lantern", "minecraft:obsidian", t);
        }
        assert_eq!(simon.order, vec![[111, 120, 92], [111, 121, 94]]);
        simon.update(
            [110, 120, 92],
            "minecraft:stone_button[powered=false]",
            "minecraft:stone_button[powered=true]",
            t,
        );
        assert_eq!(simon.next, 1);
        simon.update(
            [110, 121, 94],
            "minecraft:stone_button[powered=false]",
            "minecraft:stone_button[powered=true]",
            t,
        );
        assert!(simon.order.is_empty());
        simon.update(
            START,
            "minecraft:stone_button[powered=false]",
            "minecraft:stone_button[powered=true]",
            t,
        );
        assert!(simon.first);
    }
    #[test]
    fn simon_initial_phase_matches_odins_reverse_skip_rule() {
        let mut s = Simon {
            first: true,
            ..Simon::default()
        };
        for z in [92, 93, 94] {
            s.update(
                [111, 120, z],
                "minecraft:sea_lantern",
                "minecraft:obsidian",
                Instant::now(),
            );
        }
        assert_eq!(s.order, vec![[111, 120, 93], [111, 120, 94]]);
    }
    #[test]
    fn device_phase_is_only_started_by_exact_boss_line_and_cleared_on_exit() {
        let mut d = Devices::default();
        d.chat("Player: [BOSS] Goldor: Who dares trespass into my domain?");
        assert!(!d.phase);
        d.chat("[BOSS] Goldor: Who dares trespass into my domain?");
        assert!(d.phase);
        d.marked.insert(TARGETS[0]);
        d.chat("The Core entrance is opening!");
        assert!(!d.phase);
        assert!(d.marked.is_empty());
    }
}
