// SPDX-License-Identifier: BSD-3-Clause
//! Odin Fabric 0.3.6 TPMazeSolver: ordered pads and packet-facing ray intersections.
use super::*;

type Pad = [i32; 3];
type Bounds = [[f64; 3]; 2];
const PADS: [(i32, i32); 30] = [
    (4, 12),
    (4, 6),
    (10, 12),
    (10, 6),
    (4, 20),
    (4, 14),
    (10, 20),
    (10, 14),
    (4, 28),
    (4, 22),
    (10, 28),
    (10, 22),
    (12, 28),
    (12, 22),
    (18, 28),
    (18, 22),
    (20, 28),
    (20, 22),
    (26, 28),
    (26, 22),
    (26, 20),
    (26, 14),
    (20, 20),
    (20, 14),
    (26, 12),
    (26, 6),
    (20, 12),
    (20, 6),
    (15, 14),
    (15, 12),
];

struct Teleport {
    level: mod_api::LevelRef,
    player_box: Bounds,
    current: [f64; 3],
    yaw: f32,
    pitch: f32,
    received: Instant,
}

static PACKETS: Mutex<VecDeque<Teleport>> = Mutex::new(VecDeque::new());

pub fn observe(
    level: mod_api::LevelRef,
    player_box: Bounds,
    current: [f64; 3],
    yaw: f32,
    pitch: f32,
) {
    let [x, y, z] = current;
    if y != 69.5 || x % 0.5 != 0.0 || z % 0.5 != 0.0 || !yaw.is_finite() || !pitch.is_finite() {
        return;
    }
    let mut packets = PACKETS.lock().unwrap();
    if packets.len() >= 16 {
        packets.pop_front();
    }
    packets.push_back(Teleport {
        level,
        player_box,
        current,
        yaw,
        pitch,
        received: Instant::now(),
    });
}

pub(super) fn clear_packets() {
    PACKETS.lock().unwrap().clear();
}

#[derive(Default)]
pub(super) struct Maze {
    scope: Option<(mod_api::LevelRef, (i32, i32))>,
    last_scan: Option<Instant>,
    pads: Vec<Pad>,
    visited: HashSet<Pad>,
    candidates: Vec<Pad>,
    best: Option<Pad>,
}

impl Maze {
    pub fn update(
        &mut self,
        host: &dyn ClientHost,
        level: mod_api::LevelRef,
        tile: (i32, i32),
        rotation: Option<u8>,
    ) {
        if self.scope != Some((level, tile)) {
            *self = Self {
                scope: Some((level, tile)),
                ..Self::default()
            };
        }
        let now = Instant::now();
        if self.pads.is_empty()
            && self
                .last_scan
                .is_none_or(|at| now.duration_since(at) >= Duration::from_millis(250))
        {
            self.last_scan = Some(now);
            self.pads = ordered_pads(tile, rotation, |pad| {
                level
                    .block(host, pad)
                    .and_then(mod_api::__private::block_key_id)
                    == Some("minecraft:end_portal_frame")
            })
            .unwrap_or_default();
        }
        if self.pads.is_empty() {
            return;
        }
        let packets = std::mem::take(&mut *PACKETS.lock().unwrap());
        for packet in packets {
            if packet.level == level && packet.received.elapsed() < Duration::from_secs(2) {
                self.teleport(packet.player_box, packet.current, packet.yaw, packet.pitch);
            }
        }
    }

    fn teleport(&mut self, player_box: Bounds, current: [f64; 3], yaw: f32, pitch: f32) {
        let destination = inflate_horizontal(unit_box(current), 1.0);
        let origin = inflate_horizontal(player_box, 1.0);
        self.visited.extend(self.pads.iter().copied().filter(|pad| {
            let bounds = unit_box(pad.map(f64::from));
            intersects(destination, bounds) || intersects(origin, bounds)
        }));
        if self.candidates.is_empty() {
            self.candidates.clone_from(&self.pads);
        }
        self.candidates.retain(|pad| {
            !self.visited.contains(pad)
                && faces_pad(*pad, current, yaw, pitch)
                && !intersects(
                    inflate_horizontal(unit_box(pad.map(f64::from)), 0.5),
                    player_box,
                )
        });
        let Some(index) = self
            .pads
            .iter()
            .position(|pad| intersects(destination, unit_box(pad.map(f64::from))))
        else {
            return;
        };
        self.best = None;
        if index >= 28 {
            return;
        }
        let start = index / 4 * 4;
        let available = || {
            self.pads[start..start + 4]
                .iter()
                .copied()
                .filter(|pad| !self.visited.contains(pad))
        };
        let error = |pad: Pad| {
            let dx = pad[0] as f64 + 0.5 - current[0];
            let dz = pad[2] as f64 + 0.5 - current[2];
            let wrap = |value: f32| (value + 180.0).rem_euclid(360.0) - 180.0;
            (wrap(dz.atan2(dx).to_degrees() as f32 - 90.0) - wrap(yaw)).abs()
        };
        self.best = available()
            .find(|pad| self.candidates.contains(pad))
            .or_else(|| available().min_by(|&a, &b| error(a).total_cmp(&error(b))));
    }

    pub fn draw(
        &self,
        camera: [f64; 3],
        look: Option<[f32; 2]>,
        lines: &mut Vec<WorldLine>,
        quads: &mut Vec<WorldQuad>,
    ) {
        for &pad in &self.pads {
            let [x, y, z] = pad.map(f64::from);
            let (color, depth) = if self.candidates.contains(&pad) {
                (
                    if self.candidates.len() == 1 {
                        0x7f55ff55
                    } else {
                        0x7fffaa00
                    },
                    WorldDepth::ThroughWalls,
                )
            } else if self.visited.contains(&pad) {
                (0x7fff5555, WorldDepth::Tested)
            } else {
                (0x7fffffff, WorldDepth::Tested)
            };
            devices::device_box(
                lines,
                quads,
                [x, y, z],
                [x + 1.0, y + 0.8125, z + 1.0],
                color,
                false,
                depth,
            );
        }
        if let Some([x, y, z]) = self.best
            && let Some([yaw, pitch]) = look
        {
            let direction = look_vector(yaw, pitch);
            lines.push(WorldLine::new(
                std::array::from_fn(|i| camera[i] + direction[i]),
                [x as f64 + 0.5, y as f64 + 0.8, z as f64 + 0.5],
                0xff55ffff,
                3.0,
                WorldDepth::ThroughWalls,
            ));
        }
    }
}

fn ordered_pads(
    tile: (i32, i32),
    rotation: Option<u8>,
    mut is_pad: impl FnMut(Pad) -> bool,
) -> Option<Vec<Pad>> {
    let (x, z) = (dungeon_origin(tile.0), dungeon_origin(tile.1));
    let corners = [(x, z), (x + 30, z), (x + 30, z + 30), (x, z + 30)];
    let mut layouts = corners.into_iter().enumerate().filter_map(|(i, (x, z))| {
        if rotation.is_some_and(|rotation| rotation as usize != i) {
            return None;
        }
        let layout: Vec<_> = PADS
            .iter()
            .map(|&(dx, dz)| {
                let (x, z) = relative_to_actual(dx as f64, dz as f64, i as u8, x, z);
                [x as i32, 69, z as i32]
            })
            .collect();
        layout.iter().copied().all(&mut is_pad).then_some(layout)
    });
    let unique = layouts.next()?;
    layouts.next().is_none().then_some(unique)
}

fn unit_box(min: [f64; 3]) -> Bounds {
    [min, min.map(|v| v + 1.0)]
}

fn inflate_horizontal([mut min, mut max]: Bounds, amount: f64) -> Bounds {
    for axis in [0, 2] {
        min[axis] -= amount;
        max[axis] += amount;
    }
    [min, max]
}

fn intersects([a_min, a_max]: Bounds, [b_min, b_max]: Bounds) -> bool {
    (0..3).all(|axis| a_min[axis] < b_max[axis] && a_max[axis] > b_min[axis])
}

fn look_vector(yaw: f32, pitch: f32) -> [f64; 3] {
    let (sin_yaw, cos_yaw) = yaw.to_radians().sin_cos();
    let (sin_pitch, cos_pitch) = pitch.to_radians().sin_cos();
    [
        (-sin_yaw * cos_pitch).into(),
        (-sin_pitch).into(),
        (cos_yaw * cos_pitch).into(),
    ]
}

fn faces_pad(pad: Pad, origin: [f64; 3], yaw: f32, pitch: f32) -> bool {
    let [min, max] = inflate_horizontal(unit_box(pad.map(f64::from)), 0.75);
    let direction = look_vector(yaw, pitch).map(|d| d * 32.0);
    [(0, 2), (2, 0)].into_iter().any(|(axis, other)| {
        let step = direction[axis];
        step * step >= 1e-8
            && [min[axis], max[axis]].into_iter().any(|edge| {
                let t = (edge - origin[axis]) / step;
                (0.0..=1.0).contains(&t)
                    && (min[other]..=max[other]).contains(&(origin[other] + t * direction[other]))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_layout_and_packet_facing_identify_the_next_portal() {
        let tile = (6, 6);
        let origin = dungeon_origin(6);
        let blocks: HashSet<_> = PADS
            .iter()
            .map(|&(x, z)| [origin + x, 69, origin + z])
            .collect();
        let pads = ordered_pads(tile, None, |pad| blocks.contains(&pad)).unwrap();
        assert_eq!(pads.len(), 30);
        assert!(ordered_pads(tile, Some(1), |pad| blocks.contains(&pad)).is_none());
        let at = |i: usize| [pads[i][0] as f64 + 0.5, 69.5, pads[i][2] as f64 + 0.5];
        let mut maze = Maze {
            pads: pads.clone(),
            ..Maze::default()
        };
        let player_box = |i| {
            let [x, y, z] = at(i);
            [[x - 0.3, y, z - 0.3], [x + 0.3, y + 1.8, z + 0.3]]
        };
        maze.teleport(player_box(9), at(1), 0.0, 0.0);
        assert!(maze.visited.contains(&pads[9]));
        assert!(maze.visited.contains(&pads[1]));
        assert!(maze.candidates.contains(&pads[0]));
        assert!(!maze.candidates.contains(&pads[2]));
        assert_eq!(maze.best, Some(pads[0]));
        maze.teleport(player_box(0), at(28), 0.0, 0.0);
        assert_eq!(maze.best, None);
    }

    #[test]
    fn odin_uses_a_destination_cube_not_a_symmetric_distance() {
        let destination = inflate_horizontal(unit_box([4.5, 69.5, 4.5]), 1.0);
        assert!(intersects(destination, unit_box([6.0, 69.0, 4.0])));
        assert!(!intersects(destination, unit_box([2.0, 69.0, 4.0])));
        assert!(!intersects(destination, unit_box([6.0, 68.0, 4.0])));
    }
}
