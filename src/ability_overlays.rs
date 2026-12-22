//! Passive targeting overlays based on NoammAddons and Odin Fabric.
use crate::{ClientHost, WorldDepth, WorldLine, WorldQuad, box_corners};
use mod_api::{Hand, LevelRef};
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub(super) struct Settings {
    etherwarp: bool,
    show_fail: bool,
    full_block: bool,
    through_walls: bool,
    gyro: bool,
    gyro_cooldown: bool,
    gyro_depth: bool,
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        let flag = |name: &str, default| value[name].as_bool().unwrap_or(default);
        Self {
            etherwarp: flag("etherwarp", true),
            show_fail: flag("etherwarp_show_fail", true),
            full_block: flag("etherwarp_full_block", false),
            through_walls: flag("etherwarp_through_walls", false),
            gyro: flag("gyro", true),
            gyro_cooldown: flag("gyro_cooldown", true),
            gyro_depth: flag("gyro_depth", true),
        }
    }

    pub(super) fn tracks_gyro(&self) -> bool {
        self.gyro && self.gyro_cooldown
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}

#[derive(Default)]
struct Cooldown {
    level: Option<LevelRef>,
    burst: Option<(Instant, f64, u8)>,
    last_use: Option<Instant>,
}

static GYRO: Mutex<Cooldown> = Mutex::new(Cooldown {
    level: None,
    burst: None,
    last_use: None,
});

pub(super) fn scope(level: Option<LevelRef>) {
    let mut gyro = GYRO.lock().unwrap();
    if gyro.level != level {
        *gyro = Cooldown {
            level,
            ..Cooldown::default()
        };
    }
}

pub(super) fn witch_particle(y: f64) {
    let now = Instant::now();
    let mut gyro = GYRO.lock().unwrap();
    if gyro.level.is_none()
        || gyro
            .last_use
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(30))
    {
        return;
    }
    let (start, height, count) = match gyro.burst {
        Some((start, height, count))
            if now.duration_since(start) <= Duration::from_millis(120)
                && (y - height).abs() <= 0.02 =>
        {
            (start, height, count + 1)
        }
        _ => (now, y, 1),
    };
    gyro.burst = (count < 5).then_some((start, height, count));
    if count == 5 {
        gyro.last_use = Some(now);
    }
}

/// Visit the blocks crossed by the ability ray in order, even when the ray
/// passes through the empty part of a non-full voxel (e.g. stairs).
fn target(
    start: [f64; 3],
    direction: [f64; 3],
    distance: f64,
    mut visit: impl FnMut([i32; 3]) -> Option<bool>,
) -> Option<[i32; 3]> {
    if !start.into_iter().chain(direction).all(f64::is_finite) {
        return None;
    }
    let mut pos = start.map(|n| n.floor() as i32);
    let step = direction.map(|n| if n > 0.0 { 1 } else { -1 });
    let delta = direction.map(|n| n.abs().recip());
    let mut edge = std::array::from_fn::<_, 3, _>(|i| {
        if direction[i] == 0.0 {
            f64::INFINITY
        } else {
            (f64::from(pos[i] + step[i].max(0)) - start[i]) / direction[i]
        }
    });
    loop {
        if visit(pos)? {
            return Some(pos);
        }
        let axis = (0..3).min_by(|&a, &b| edge[a].total_cmp(&edge[b]))?;
        if edge[axis] > distance {
            return None;
        }
        pos[axis] += step[axis];
        edge[axis] += delta[axis];
    }
}

fn air(id: &str) -> bool {
    matches!(
        id,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

fn decoration(id: &str) -> bool {
    [
        "_head",
        "_skull",
        "_comparator",
        "_repeater",
        "_flower_pot",
        "_ladder",
    ]
    .iter()
    .any(|suffix| id.ends_with(suffix))
        || matches!(
            id,
            "minecraft:comparator"
                | "minecraft:repeater"
                | "minecraft:flower_pot"
                | "minecraft:ladder"
        )
        || id.starts_with("minecraft:potted_")
}

fn forced_target(id: &str) -> bool {
    ["_sign", "_banner", "_pressure_plate"]
        .iter()
        .any(|suffix| id.ends_with(suffix))
        || id == "minecraft:tripwire_hook"
}

fn block_id(host: &dyn ClientHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    Some(level.block(host, pos)?.id(host))
}

fn ether_target(host: &dyn ClientHost, level: LevelRef, pos: [i32; 3]) -> Option<bool> {
    let id = block_id(host, level, pos)?;
    Some(
        forced_target(&id)
            || (!air(&id)
                && !decoration(&id)
                && !id.ends_with("_button")
                && !matches!(
                    id.as_str(),
                    "minecraft:lever"
                        | "minecraft:piston_head"
                        | "minecraft:bubble_column"
                        | "minecraft:nether_wart"
                        | "minecraft:redstone_torch"
                        | "minecraft:redstone_wall_torch"
                )
                && !host.block_collision(pos).is_empty()),
    )
}

fn clear_landing(
    host: &dyn ClientHost,
    level: LevelRef,
    [x, y, z]: [i32; 3],
    boxes: &[[f64; 6]],
) -> Option<bool> {
    let height = boxes.iter().map(|b| b[4]).fold(1.0, f64::max).ceil() as i32;
    for pos in [[x, y + height, z], [x, y + height + 1, z]] {
        let id = block_id(host, level, pos)?;
        if decoration(&id) || (!forced_target(&id) && ether_target(host, level, pos)?) {
            return Some(false);
        }
    }
    Some(true)
}

pub(super) fn draw(
    host: &dyn ClientHost,
    settings: &Settings,
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
) -> Option<()> {
    if !settings.gyro && !settings.etherwarp {
        return None;
    }
    let stack = host.local_held_stack(Hand::Main)?;
    let tag = crate::economy::custom_tag(&stack)?;
    let mod_api::Tag::Compound(data) = tag else {
        return None;
    };
    let mod_api::Tag::String(id) = data.get(&"id".into())? else {
        return None;
    };
    let id = id.to_string_lossy();
    let gyro = settings.gyro && id == "GYROKINETIC_WAND";
    let conduit = id == "ETHERWARP_CONDUIT";
    let etherwarp = settings.etherwarp
        && (conduit
            || (matches!(id.as_ref(), "ASPECT_OF_THE_VOID" | "ASPECT_OF_THE_END")
                && matches!(data.get(&"ethermerge".into()), Some(mod_api::Tag::Byte(1)))));
    if !gyro && !etherwarp {
        return None;
    }
    let player = host.local_player()?;
    let entity = player.entity();
    let level = player.level(host)?;
    let start = entity.eye_position(host)?;
    let [yaw, pitch] = entity.rotation(host)?.map(|n| f64::from(n).to_radians());
    let direction = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    if gyro {
        let [x, y, z] = target(start, direction, 25.0, |pos| {
            Some(!air(&block_id(host, level, pos)?))
        })?;
        let cooling = settings.gyro_cooldown && {
            let gyro = GYRO.lock().unwrap();
            gyro.level == Some(level)
                && gyro
                    .last_use
                    .is_some_and(|last| last.elapsed() < Duration::from_secs(30))
        };
        let color = if cooling { 0x7fff5555 } else { 0x7faa00aa };
        let depth = if settings.gyro_depth {
            WorldDepth::Tested
        } else {
            WorldDepth::ThroughWalls
        };
        let vertex = |i| {
            let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 64.0).sin_cos();
            [
                f64::from(x) + 0.5 + 10.0 * cos,
                f64::from(y) + 1.0,
                f64::from(z) + 0.5 + 10.0 * sin,
            ]
        };
        for i in 0..64 {
            let a = vertex(i);
            let b = vertex((i + 1) % 64);
            quads.push(WorldQuad::new(
                [a, [a[0], a[1] + 0.3, a[2]], [b[0], b[1] + 0.3, b[2]], b],
                color,
                depth,
            ));
        }
        return Some(());
    }
    if !conduit && !entity.is_shift_key_down(host).unwrap_or(false) {
        return None;
    }
    let tuners = match data.get(&"tuned_transmission".into()) {
        Some(mod_api::Tag::Byte(n)) => (*n).clamp(0, 4),
        _ => 0,
    };
    let pos = target(start, direction, 57.0 + f64::from(tuners), |pos| {
        ether_target(host, level, pos)
    })?;
    let mut boxes = host.block_collision(pos);
    let valid = clear_landing(host, level, pos, &boxes)?;
    if !valid && !settings.show_fail {
        return None;
    }
    if settings.full_block || boxes.is_empty() {
        boxes = vec![[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]];
    }
    let depth = if settings.through_walls {
        WorldDepth::ThroughWalls
    } else {
        WorldDepth::Tested
    };
    let color = if valid { 0xff00_86ff } else { 0xffff0000 };
    for bounds in boxes {
        let min = std::array::from_fn(|i| f64::from(pos[i]) + bounds[i] - 0.0001);
        let max = std::array::from_fn(|i| f64::from(pos[i]) + bounds[i + 3] + 0.0001);
        let corners = box_corners(min, max);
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
            lines.push(WorldLine::new(corners[a], corners[b], color, 1.0, depth));
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voxel_ray_handles_axis_boundaries_reach_and_unloaded_blocks() {
        let hit = |pos| Some(pos == [0, 2, -3]);
        assert_eq!(
            target([0.5, 2.5, 0.0], [0.0, 0.0, -1.0], 2.0, hit),
            Some([0, 2, -3])
        );
        assert_eq!(target([0.5, 2.5, 0.0], [0.0, 0.0, -1.0], 1.9, hit), None);
        assert_eq!(
            target([0.5, 2.5, 0.0], [0.0, 0.0, -1.0], 25.0, |pos| {
                if pos[2] == -2 { None } else { hit(pos) }
            }),
            None
        );
    }
}
