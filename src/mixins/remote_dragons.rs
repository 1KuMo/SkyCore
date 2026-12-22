// SPDX-License-Identifier: LGPL-3.0-or-later
use super::{Dragon, Game, Phase, Vec3, trig, wrap};

pub(crate) fn additional<'g>(game: &'g mut Game<'_>, id: i32) -> Option<&'g mut Dragon> {
    let id = u32::try_from(id).ok()?;
    let owner = game
        .dragon
        .iter()
        .skip(1)
        .find(|dragon| {
            dragon.id == id || (dragon.id != 0 && (1..=8).contains(&id.saturating_sub(dragon.id)))
        })?
        .id;
    game.dragon.get_mut(owner)
}

pub(crate) fn spawn(game: &mut Game<'_>, id: i32, pos: [f64; 3], yaw: f32) {
    remove(game, id as u32);
    let mut dragon = Dragon::new(Vec3::new(pos[0], pos[1], pos[2]), yaw, i64::from(id));
    dragon.id = id as u32;
    dragon.phase = Phase::from_id(10);
    dragon.join = horizon_client::join_seq::JoinSeq::next();
    place_parts(&mut dragon);
    for part in &mut dragon.parts {
        part.1 = part.0;
    }
    game.dragon.push(dragon);
}

pub(crate) fn remove(game: &mut Game<'_>, id: u32) -> bool {
    use crate::game::native_entity_refs::dragon_parts_table::skycore_dragon_removal;
    if !skycore_dragon_removal::remove(&mut game.dragon, id) {
        return false;
    }
    game.forget_entity(id);
    for offset in 1..=8 {
        if let Some(part) = id.checked_add(offset) {
            game.forget_entity(part);
        }
    }
    true
}

// The pinned Horizon part layout, applied to this dragon rather than the
// first resident. The server still owns every part and its hit results.
fn place_parts(dragon: &mut Dragon) {
    let rad = trig::DEG_TO_RAD;
    let sin_cos = |x: f32| (trig::sin(f64::from(x)), trig::cos(f64::from(x)));
    let (st, ct) = sin_cos((dragon.sample(5).0 - dragon.sample(10).0) as f32 * 10.0 * rad);
    let yaw = dragon.yaw * rad;
    let (sin, cos) = sin_cos(yaw);
    let (head_sin, head_cos) = sin_cos(yaw - dragon.yaw_accel * 0.01);
    let offset = if dragon.phase.sitting() {
        -1.0
    } else {
        dragon.sample(5).0 - dragon.sample(0).0
    };
    let pos = dragon.position;
    let set = |dragon: &mut Dragon, i: usize, x: f32, y: f64, z: f32| {
        dragon.parts[i].0 = Vec3::new(pos.x + f64::from(x), pos.y + y, pos.z + f64::from(z));
    };
    set(dragon, 2, sin * 0.5, 0.0, -cos * 0.5);
    set(dragon, 6, cos * 4.5, 2.0, sin * 4.5);
    set(dragon, 7, cos * -4.5, 2.0, sin * -4.5);
    for (i, length) in [6.5, 5.5].into_iter().enumerate() {
        set(
            dragon,
            i,
            head_sin * length * ct,
            offset + f64::from(st * length),
            -head_cos * length * ct,
        );
    }
    let (y, rotation) = dragon.sample(5);
    for i in 0..3 {
        let (old_y, old_yaw) = dragon.sample(12 + i * 2);
        let (tail_sin, tail_cos) = sin_cos(yaw + wrap(old_yaw - rotation) * rad);
        let length = (i as f32 + 1.0) * 2.0;
        set(
            dragon,
            3 + i,
            -(sin * 1.5 + tail_sin * length) * ct,
            old_y - y - f64::from((length + 1.5) * st) + 1.5,
            (cos * 1.5 + tail_cos * length) * ct,
        );
    }
}

pub(crate) fn tick(game: &mut Game<'_>, id: u32, lerp: Option<([f64; 3], Option<f32>, u32)>) {
    let dragon = game.dragon.get_mut(id).unwrap();
    dragon.previous = dragon.position;
    dragon.previous_yaw = dragon.yaw;
    dragon.old_flap = dragon.flap;
    dragon.hurt_time = (dragon.hurt_time - 1).max(0);
    for part in &mut dragon.parts {
        part.1 = part.0;
    }
    if let Some(([x, y, z], yaw, steps)) = lerp {
        let target = Vec3::new(x, y, z);
        dragon.position = dragon.position.lerp(target, 1.0 / f64::from(steps));
        if let Some(yaw) = yaw {
            dragon.yaw = wrap(dragon.yaw + wrap(yaw - dragon.yaw) / steps as f32);
        }
    }
    if dragon.alive() {
        if dragon.no_ai {
            dragon.flap = 0.5;
        } else {
            let speed = dragon.velocity;
            let horizontal = speed.x.hypot(speed.z) as f32;
            dragon.flap += if dragon.phase.sitting() {
                0.1
            } else {
                0.2 * 2f64.powf(speed.y) as f32 / (horizontal * 10.0 + 1.0)
            };
            dragon.record();
        }
    } else {
        dragon.death_time = (dragon.death_time + 1).min(200);
        dragon.position.y += 0.1;
    }
    place_parts(dragon);
}
