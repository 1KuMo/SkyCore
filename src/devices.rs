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
    pub block_completed_align: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            simon: true,
            align: true,
            arrows: true,
            completion_alert: true,
            block_completed_align: true,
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
            block_completed_align: v["block_completed_arrow"].as_bool().unwrap_or(true),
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

fn frame_rotations(frames: &[(Pos, i8)]) -> Option<[i8; 25]> {
    let mut rotations = [-1; 25];
    for &([x, y, z], rotation) in frames {
        if x != -2 || !(120..125).contains(&y) || !(75..80).contains(&z) {
            continue;
        }
        let index = ((z - 75) * 5 + y - 120) as usize;
        if rotations[index] != -1 {
            return None;
        }
        rotations[index] = rotation.rem_euclid(8);
    }
    Some(rotations)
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
    align_remaining(rotations)
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect()
}
fn align_remaining(rotations: &[i8; 25]) -> Vec<(usize, u8)> {
    if rotations.iter().any(|r| !(-1..=7).contains(r)) {
        return vec![];
    }
    let mut candidates = ALIGN.iter().filter(|pattern| {
        pattern
            .iter()
            .zip(rotations)
            .all(|(target, current)| (*target == -1) == (*current == -1))
    });
    let Some(pattern) = candidates.next() else {
        return vec![];
    };
    if candidates.next().is_some() {
        return vec![];
    }
    pattern
        .iter()
        .zip(rotations)
        .enumerate()
        .filter_map(|(i, (target, current))| {
            if *target < 0 {
                return None;
            }
            let n = (*target - *current).rem_euclid(8) as u8;
            Some((i, n))
        })
        .collect()
}

#[derive(Default)]
struct AlignGuard {
    level: Option<LevelRef>,
    enabled: bool,
    pending_turns: [Option<PendingTurns>; 25],
}
#[derive(Clone, Copy)]
struct PendingTurns {
    rotation: i8,
    count: u8,
    at: Instant,
}
static ALIGN_GUARD: Mutex<AlignGuard> = Mutex::new(AlignGuard {
    level: None,
    enabled: false,
    pending_turns: [None; 25],
});
impl AlignGuard {
    fn block(&mut self, pos: Pos, rotations: &[i8; 25], sneaking: bool, now: Instant) -> bool {
        let Some((index, remaining)) = align_remaining(rotations)
            .into_iter()
            .find(|(i, _)| frame_position(*i) == pos)
        else {
            return false;
        };
        let rotation = rotations[index];
        let pending = self.pending_turns[index].get_or_insert(PendingTurns {
            rotation,
            count: 0,
            at: now,
        });
        if pending.rotation != rotation {
            // Consume confirmed turns, including batched server updates.
            // Any additional turns made by a teammate clear our outstanding
            // count instead of leaving a sticky completed/last-click lock.
            let confirmed = (rotation - pending.rotation).rem_euclid(8) as u8;
            pending.count = pending.count.saturating_sub(confirmed);
            pending.rotation = rotation;
            pending.at = now;
        } else if now.saturating_duration_since(pending.at) >= Duration::from_millis(750) {
            // Lost/rejected interactions can be retried; blocked spam does
            // not refresh this timeout.
            pending.count = 0;
        }
        // Account for ALL accepted manual turns still in flight, not only
        // clicks made while the server already showed one turn remaining.
        // No frame is changed and no interaction is generated here.
        if !sneaking && pending.count >= remaining {
            return true;
        }
        // Keep tracking intentional turns while crouching. Releasing Sneak
        // before the server replies must not permit an extra standing click.
        pending.count = pending.count.saturating_add(1);
        pending.at = now;
        false
    }
}
/// Called immediately before native remote_use_entity, using live received
/// frames, never a remembered "completed" flag or the Goldor phase.
pub fn block_completed_arrow(
    level: Option<LevelRef>,
    pos: Pos,
    frames: &[(Pos, i8)],
    sneaking: bool,
) -> bool {
    let mut guard = ALIGN_GUARD.lock().unwrap();
    if !guard.enabled || level.is_none() || guard.level != level {
        return false;
    }
    let mut rotations = [-1; 25];
    for (i, current) in rotations.iter_mut().enumerate() {
        let mut matches = frames.iter().filter(|(p, _)| *p == frame_position(i));
        if let Some((_, rotation)) = matches.next() {
            if matches.next().is_some() || !(0..=7).contains(rotation) {
                return false;
            }
            *current = *rotation;
        }
    }
    guard.block(pos, &rotations, sneaking, Instant::now())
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
        let floor7 = level
            .and_then(crate::dungeon_splits::observed_floor)
            .is_some_and(|floor| matches!(floor.as_str(), "F7" | "M7"));
        {
            let mut guard = ALIGN_GUARD.lock().unwrap();
            let enabled = in_dungeon && floor7 && s.block_completed_align;
            if guard.level != level || !enabled {
                guard.pending_turns = [None; 25];
            }
            guard.level = level;
            guard.enabled = enabled;
        }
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
        if !in_dungeon {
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
            if self.phase && s.simon {
                self.simon.update(u.pos, &u.old, &u.new, u.at);
            }
            if self.phase && s.arrows && TARGETS.contains(&u.pos) {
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
        if self.phase && s.simon && self.near_simon {
            // A sequence is actionable only once the server restores buttons.
            let buttons = (120..=123)
                .flat_map(|y| (92..=95).map(move |z| [110, y, z]))
                .filter(|p| {
                    level
                        .block(host, *p)
                        .and_then(mod_api::__private::block_key_id)
                        == Some("minecraft:stone_button")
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
        if floor7 && s.align && distance([0.0, 120.0, 77.0]) <= 200.0 {
            let frames = FRAMES.lock().unwrap();
            if let Some((scope, at, frames)) = &*frames {
                if *scope == level && at.elapsed() < Duration::from_secs(1) {
                    if let Some(rotations) = frame_rotations(frames) {
                        self.align = align_clicks(&rotations);
                    }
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
        // Odin renders observed signals immediately, including while the
        // sequence is being shown; it does not wait for buttons to reappear.
        if self.phase && s.simon {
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
        if self.phase && s.arrows {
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
pub(super) fn device_box(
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
    fn frame_snapshot_ignores_outside_cells_and_rejects_duplicate_cells() {
        let frame = (frame_position(24), -1);
        let rotations = frame_rotations(&[([0, 124, 79], 2), frame]).unwrap();
        assert_eq!(rotations[0], -1);
        assert_eq!(rotations[24], 7);
        assert_eq!(frame_rotations(&[frame, frame]), None);
    }
    #[test]
    fn fast_bursts_never_send_more_manual_turns_than_needed_before_any_server_ack() {
        let now = Instant::now();
        for needed in 1i8..=7 {
            let mut board = ALIGN[0];
            board[0] = (7 - needed).rem_euclid(8);
            let mut guard = AlignGuard::default();
            let pos = frame_position(0);
            for click in 0..needed {
                assert!(
                    !guard.block(
                        pos,
                        &board,
                        false,
                        now + Duration::from_millis(click as u64)
                    ),
                    "manual turn {click} of {needed} must be permitted"
                );
            }
            for extra in 0..20 {
                assert!(
                    guard.block(pos, &board, false, now + Duration::from_millis(10 + extra)),
                    "turn beyond {needed} must be blocked before server acknowledgment"
                );
            }
        }
    }
    #[test]
    fn partial_and_batched_acks_preserve_pending_count_and_teammate_overclick_unlocks() {
        let now = Instant::now();
        let pos = frame_position(0);
        let mut board = ALIGN[0];
        board[0] = 0;
        let mut guard = AlignGuard::default();
        for n in 0..7 {
            assert!(!guard.block(pos, &board, false, now + Duration::from_millis(n)));
        }
        // Server confirms three of our seven manual turns. Four are still
        // in flight, so the apparent four remaining turns are already spent.
        board[0] = 3;
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(100)));
        board[0] = 6;
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(120)));
        board[0] = 7;
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(140)));
        // A teammate rotates it past solved: all seven new turns are usable.
        board[0] = 0;
        for n in 0..7 {
            assert!(!guard.block(pos, &board, false, now + Duration::from_millis(160 + n)));
        }
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(180)));
    }
    #[test]
    fn finished_arrow_blocks_but_another_players_overclick_immediately_unlocks_it() {
        let now = Instant::now();
        let mut guard = AlignGuard::default();
        let mut board = ALIGN[0];
        let pos = frame_position(0);
        assert!(guard.block(pos, &board, false, now));
        // The server reports another player's one-turn overclick: seven left.
        board[0] = 0;
        assert!(!guard.block(pos, &board, false, now));
        // Still seven: no sticky completed flag and no global board lock.
        assert!(!guard.block(pos, &board, false, now));
        board[0] = 7;
        assert!(guard.block(pos, &board, false, now));
    }
    #[test]
    fn final_click_is_allowed_once_and_a_real_changed_rotation_releases_the_wait() {
        let now = Instant::now();
        let mut guard = AlignGuard::default();
        let mut board = ALIGN[0];
        board[0] = 6;
        let pos = frame_position(0);
        assert!(!guard.block(pos, &board, false, now));
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(20)));
        board[0] = 7;
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(40)));
        board[0] = 0;
        assert!(!guard.block(pos, &board, false, now + Duration::from_millis(60)));
        // A dropped final-click packet may be retried after the bounded wait.
        board[0] = 6;
        assert!(!guard.block(pos, &board, false, now + Duration::from_secs(1)));
        assert!(!guard.block(pos, &board, false, now + Duration::from_secs(2)));
        // Unknown/partial layouts never authorize blocking.
        assert!(!guard.block(pos, &[-1; 25], false, now));
    }
    #[test]
    fn sneak_can_leave_a_solved_arrow_one_turn_short_without_breaking_the_guard() {
        let now = Instant::now();
        let pos = frame_position(0);
        let other_pos = frame_position(1);
        let mut board = ALIGN[0];
        let mut guard = AlignGuard::default();
        assert!(guard.block(pos, &board, false, now));
        for i in 0..7 {
            assert!(!guard.block(pos, &board, true, now + Duration::from_millis(i)));
        }
        assert!(guard.block(other_pos, &board, false, now));
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(20)));
        // A batched acknowledgment leaves precisely one real click available.
        board[0] = (board[0] + 7) % 8;
        assert_eq!(align_clicks(&board), vec![(0, 1)]);
        assert!(!guard.block(pos, &board, false, now + Duration::from_millis(40)));
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(60)));
        board[0] = ALIGN[0][0];
        assert!(guard.block(pos, &board, false, now + Duration::from_millis(80)));
    }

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
