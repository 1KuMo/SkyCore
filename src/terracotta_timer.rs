// SPDX-License-Identifier: BSD-3-Clause
//! OdinFabric 0.3.6 TerracottaTimer: one server-tick countdown per flower pot.
use mod_api::{LevelRef, WorldDepth, WorldDrawContext, WorldText};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Floor {
    Normal,
    Master,
}

impl Floor {
    fn seconds(self) -> f32 {
        match self {
            Self::Normal => 15.0,
            Self::Master => 12.0,
        }
    }
}

struct Countdown {
    pos: [i32; 3],
    seconds: f32,
}

impl Countdown {
    fn text(&self) -> WorldText {
        let color = if self.seconds > 5.0 {
            0xff55ff55
        } else if self.seconds > 2.0 {
            0xffffaa00
        } else {
            0xffff5555
        };
        WorldText::new(
            self.pos.map(|axis| f64::from(axis) + 0.5),
            format!("{:.2}s", self.seconds),
            color,
            WorldDepth::ThroughWalls,
        )
        .scale(2.0)
    }
}

#[derive(Default)]
struct Tracker {
    scope: Option<(LevelRef, Floor)>,
    countdowns: Vec<Countdown>,
}

impl Tracker {
    fn observe(&mut self, pos: [i32; 3], floor: Floor, state: &str) {
        let block = state.split('[').next().unwrap_or(state);
        if (block == "minecraft:flower_pot" || block.starts_with("minecraft:potted_"))
            && !self.countdowns.iter().any(|entry| entry.pos == pos)
        {
            self.countdowns.push(Countdown {
                pos,
                seconds: floor.seconds(),
            });
        }
    }

    fn tick(&mut self) {
        self.countdowns.retain_mut(|entry| {
            entry.seconds -= 0.05;
            entry.seconds > 0.0
        });
    }
}

static TRACKER: Mutex<Tracker> = Mutex::new(Tracker {
    scope: None,
    countdowns: Vec::new(),
});
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub(super) fn in_arena([x, _, z]: [f64; 3]) -> bool {
    x > -39.0 && z > -7.0
}

pub(super) fn scope(scope: Option<(LevelRef, Floor)>) {
    let mut tracker = TRACKER.lock().unwrap();
    if tracker.scope != scope {
        tracker.countdowns.clear();
        tracker.scope = scope;
        ACTIVE.store(scope.is_some(), Ordering::Relaxed);
    }
}

pub fn clear_terracotta_timer() {
    scope(None);
}

pub fn observes_terracotta_timer() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn observe_terracotta_pot(level: LevelRef, pos: [i32; 3], state: &str) {
    let mut tracker = TRACKER.lock().unwrap();
    if let Some((source, floor)) = tracker.scope
        && source == level
    {
        tracker.observe(pos, floor, state);
    }
}

pub fn terracotta_server_ping(level: LevelRef, id: i32) {
    if id != 0 && observes_terracotta_timer() {
        let mut tracker = TRACKER.lock().unwrap();
        if tracker.scope.is_some_and(|(source, _)| source == level) {
            tracker.tick();
        }
    }
}

pub(super) fn draw(level: LevelRef, draw: &mut dyn WorldDrawContext) {
    let tracker = TRACKER.lock().unwrap();
    if tracker.scope.is_some_and(|(source, _)| source == level) {
        for entry in &tracker.countdowns {
            let _ = draw.text(&entry.text());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pots_start_independent_odin_countdowns_and_duplicates_do_not_restart_them() {
        let mut tracker = Tracker::default();
        let pos = [27, 74, 34];
        tracker.observe(pos, Floor::Normal, "minecraft:flower_pot");
        tracker.tick();
        tracker.observe(pos, Floor::Normal, "minecraft:potted_fern");
        tracker.observe([28, 74, 34], Floor::Master, "minecraft:potted_fern");
        tracker.observe([29, 74, 34], Floor::Master, "minecraft:air");
        assert_eq!(tracker.countdowns.len(), 2);
        let normal = tracker.countdowns[0].text();
        assert_eq!(normal.text, "14.95s");
        assert_eq!(normal.at, [27.5, 74.5, 34.5]);
        assert_eq!(normal.depth, WorldDepth::ThroughWalls);
        assert_eq!(normal.scale, 2.0);
        assert_eq!(tracker.countdowns[1].text().text, "12.00s");
        for _ in 0..300 {
            tracker.tick();
        }
        assert!(tracker.countdowns.is_empty());
        tracker.observe(pos, Floor::Normal, "minecraft:flower_pot");
        assert_eq!(tracker.countdowns[0].text().text, "15.00s");
    }

    #[test]
    fn odin_color_thresholds_are_strict() {
        let entry = |seconds| {
            Countdown {
                pos: [0; 3],
                seconds,
            }
            .text()
            .color
        };
        assert_eq!(entry(5.05), 0xff55ff55);
        assert_eq!(entry(5.0), 0xffffaa00);
        assert_eq!(entry(2.05), 0xffffaa00);
        assert_eq!(entry(2.0), 0xffff5555);
    }
}
