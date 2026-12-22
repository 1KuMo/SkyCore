//! Passive targeting overlays based on NoammAddons and Odin Fabric.
use crate::{ClientHost, WorldDepth, WorldQuad, box_corners};
use mod_api::LevelRef;
use serde_json::Value;
use std::cell::Cell;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub(super) struct Settings {
    etherwarp: bool,
    show_fail: bool,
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

#[derive(Clone, Copy, PartialEq, Debug)]
enum HeldAbility {
    Gyro,
    Etherwarp { conduit: bool, tuners: i8 },
}

thread_local! {
    static HELD_ABILITY: Cell<Option<HeldAbility>> = const { Cell::new(None) };
}

fn classify_held(id: &[u16], merged: bool, tuners: i8) -> Option<HeldAbility> {
    let is = |name: &str| id.iter().copied().eq(name.encode_utf16());
    if is("GYROKINETIC_WAND") {
        return Some(HeldAbility::Gyro);
    }
    let conduit = is("ETHERWARP_CONDUIT");
    (conduit || (merged && (is("ASPECT_OF_THE_VOID") || is("ASPECT_OF_THE_END")))).then_some(
        HeldAbility::Etherwarp {
            conduit,
            tuners: tuners.clamp(0, 4),
        },
    )
}

pub fn observe_held_ability(id: Option<&[u16]>, merged: bool, tuners: i8) {
    HELD_ABILITY.set(id.and_then(|id| classify_held(id, merged, tuners)));
}

static GYRO_RING: LazyLock<[[f64; 2]; 64]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let (sin, cos) = (i as f64 * std::f64::consts::TAU / 64.0).sin_cos();
        [10.0 * cos, 10.0 * sin]
    })
});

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
) -> Option<([i32; 3], f64)> {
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
    let mut traveled = 0.0;
    loop {
        if visit(pos)? {
            return Some((pos, traveled));
        }
        let axis = (0..3).min_by(|&a, &b| edge[a].total_cmp(&edge[b]))?;
        if edge[axis] > distance {
            return None;
        }
        pos[axis] += step[axis];
        traveled = edge[axis];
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

fn block_id(host: &dyn ClientHost, level: LevelRef, pos: [i32; 3]) -> Option<&'static str> {
    level
        .block(host, pos)
        .and_then(mod_api::__private::block_key_id)
}

fn ether_target(host: &dyn ClientHost, level: LevelRef, pos: [i32; 3]) -> Option<bool> {
    let id = block_id(host, level, pos)?;
    Some(ether_target_block(host, pos, id))
}

fn ether_target_block(host: &dyn ClientHost, pos: [i32; 3], id: &str) -> bool {
    forced_target(id)
        || (!air(id)
            && !decoration(id)
            && !id.ends_with("_button")
            && !matches!(
                id,
                "minecraft:lever"
                    | "minecraft:piston_head"
                    | "minecraft:bubble_column"
                    | "minecraft:nether_wart"
                    | "minecraft:redstone_torch"
                    | "minecraft:redstone_wall_torch"
            )
            && !host.block_collision(pos).is_empty())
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
        if decoration(id) || (!forced_target(id) && ether_target_block(host, pos, id)) {
            return Some(false);
        }
    }
    Some(true)
}

pub(super) fn draw(
    host: &dyn ClientHost,
    settings: &Settings,
    quads: &mut Vec<WorldQuad>,
) -> Option<()> {
    let ability = HELD_ABILITY.take()?;
    let gyro = match ability {
        HeldAbility::Gyro if settings.gyro => true,
        HeldAbility::Etherwarp { .. } if settings.etherwarp => false,
        _ => return None,
    };
    let player = host.local_player()?;
    let entity = player.entity();
    if let HeldAbility::Etherwarp { conduit: false, .. } = ability
        && !entity.is_shift_key_down(host).unwrap_or(false)
    {
        return None;
    }
    let level = player.level(host)?;
    let start = entity.eye_position(host)?;
    let [yaw, pitch] = entity.rotation(host)?.map(|n| f64::from(n).to_radians());
    let direction = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    if gyro {
        let ([x, y, z], _) = target(start, direction, 25.0, |pos| {
            Some(!air(block_id(host, level, pos)?))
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
        let vertex = |i: usize| {
            let [dx, dz] = GYRO_RING[i];
            [
                f64::from(x) + 0.5 + dx,
                f64::from(y) + 1.0,
                f64::from(z) + 0.5 + dz,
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
    let HeldAbility::Etherwarp { tuners, .. } = ability else {
        return None;
    };
    let reach = 57.0 + f64::from(tuners);
    let (pos, traveled) = target(
        start,
        direction,
        if settings.show_fail { 128.0 } else { reach },
        |pos| ether_target(host, level, pos),
    )?;
    let valid = traveled <= reach && clear_landing(host, level, pos, &host.block_collision(pos))?;
    if !valid && !settings.show_fail {
        return None;
    }
    let depth = if settings.through_walls {
        WorldDepth::ThroughWalls
    } else {
        WorldDepth::Tested
    };
    let color = if valid { 0xb00086ff } else { 0xb0ff2020 };
    let corners = box_corners(
        pos.map(|n| f64::from(n) - 0.001),
        pos.map(|n| f64::from(n) + 1.001),
    );
    for face in [
        [0, 1, 2, 3],
        [4, 7, 6, 5],
        [0, 4, 5, 1],
        [3, 2, 6, 7],
        [0, 3, 7, 4],
        [1, 5, 6, 2],
    ] {
        quads.push(WorldQuad::new(
            face.map(|index| corners[index]),
            color,
            depth,
        ));
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_metadata_requires_the_matching_item_and_ethermerge() {
        let held = |id: &str, merged, tuners| {
            classify_held(&id.encode_utf16().collect::<Vec<_>>(), merged, tuners)
        };
        assert_eq!(held("GYROKINETIC_WAND", false, 0), Some(HeldAbility::Gyro));
        assert_eq!(held("ASPECT_OF_THE_VOID", false, 4), None);
        assert_eq!(held("HYPERION", true, 4), None);
        assert_eq!(
            held("ASPECT_OF_THE_END", true, 9),
            Some(HeldAbility::Etherwarp {
                conduit: false,
                tuners: 4
            })
        );
        assert_eq!(
            held("ETHERWARP_CONDUIT", false, -1),
            Some(HeldAbility::Etherwarp {
                conduit: true,
                tuners: 0
            })
        );
    }

    #[test]
    fn voxel_ray_handles_axis_boundaries_reach_and_unloaded_blocks() {
        let hit = |pos| Some(pos == [0, 2, -3]);
        assert_eq!(
            target([0.5, 2.5, 0.0], [0.0, 0.0, -1.0], 2.0, hit),
            Some(([0, 2, -3], 2.0))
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
