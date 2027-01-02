// SPDX-License-Identifier: LGPL-3.0-or-later
//! Adapted from Horizon's Game::dragon_geometry at 7ec3f5b46c2c.
//! Keep the stock model and poses, submitting one mesh per resident dragon.

use super::{Dragon, Game, Phase, Vertex, dissolve_color, dissolve_mask, wrap};
use horizon_client::mobs::{anim::Poses, render as mesh};

pub(crate) fn render(
    game: &Game<'_>,
    camera: glam::DVec3,
    alpha: f64,
    out: &mut Vec<Vertex>,
    additive: &mut Vec<Vertex>,
) {
    if game.dragon.is_none() {
        return;
    }
    let Some(model) = game.dragon_model.as_ref() else {
        return;
    };
    let sprite = |name| {
        game.gui
            .atlas
            .sprites
            .get(name)
            .map(|r| [r.u0, r.v0, r.u1, r.v1])
    };
    let (Some(skin), Some(eyes)) = (
        sprite("entity/enderdragon/dragon"),
        sprite("entity/enderdragon/dragon_eyes"),
    ) else {
        return;
    };
    let exploding = sprite("entity/enderdragon/dragon_exploding");
    let glow = game
        .res
        .mob_data()
        .emissive
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .overlay("entity/enderdragon/dragon")
        .and_then(sprite);
    let outline = skyblock_core::observing_m7_dragons();
    for dragon in game.dragon.iter() {
        let a = alpha as f32;
        let p = dragon.previous.lerp(dragon.position, alpha);
        let pos = glam::DVec3::new(p.x, p.y, p.z);
        let h = |delay| dragon.sample_lerp(delay, a);
        let tilt = ((h(5).0 - h(10).0) as f32 * 10.0).to_radians();
        let base = glam::Mat4::from_translation((pos - camera).as_vec3())
            * glam::Mat4::from_rotation_y((-h(7).1).to_radians())
            * glam::Mat4::from_rotation_x(tilt)
            * glam::Mat4::from_translation(glam::Vec3::Z)
            * glam::Mat4::from_scale(glam::Vec3::new(-1.0, -1.0, 1.0))
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.501, 0.0));
        let flap = (dragon.old_flap + (dragon.flap - dragon.old_flap) * a) * std::f32::consts::TAU;
        let bounce = (flap - 1.0).sin() + 1.0;
        let bounce = (bounce * bounce + bounce * 2.0) * 0.05;
        let body = base
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, bounce - 2.0, -3.0))
            * glam::Mat4::from_rotation_x((bounce * 2.0).to_radians());
        let mut poses = Poses::new(model);
        animate(game, dragon, &mut poses, a, flap, bounce);

        let light = game.world.light(
            dragon.position.x.floor() as i32,
            dragon.position.y.floor() as i32,
            dragon.position.z.floor() as i32,
        );
        let light = (u32::from(light >> 4) * 16) | ((u32::from(light & 15) * 16) << 8);
        let death = if dragon.death_time > 0 {
            dragon.death_time as f32 + a
        } else {
            0.0
        };
        let mask = exploding.filter(|_| death > 0.0);
        let (color, overlay) = if mask.is_some() {
            (dissolve_color(death), horizon_client::gfx::DISSOLVE_OVERLAY)
        } else {
            (0xffff_ffff, u32::from(dragon.hurt_time > 0))
        };
        let first = out.len();
        mesh::draw(model, body, &poses, skin, color, light, overlay, out);
        if let Some(mask) = mask {
            dissolve_mask(&mut out[first..], skin, mask);
        }
        if outline
            && let Some(color) = game.entity_outline(dragon.id, "minecraft:ender_dragon", None)
        {
            game.mark_outline(&out[first..], color);
        }
        if let Some(glow) = glow.filter(|_| mask.is_none()) {
            mesh::draw(model, body, &poses, glow, color, mesh::FULL_BRIGHT, 0, out);
        }
        let first_eye = additive.len();
        mesh::draw(
            model,
            body,
            &poses,
            eyes,
            0xffff_ffff,
            240 | 240 << 8,
            0,
            additive,
        );
        for vertex in &mut additive[first_eye..] {
            vertex.layer = 2
                | horizon_client::gfx::OIT_ENTITY
                | u32::from(horizon_client::mesher::BRIGHT) << 16;
            vertex.normal = [0; 4];
        }
        if death > 0.0 {
            let first_ray = additive.len();
            let rays = base * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.0, -2.0));
            game.dragon_rays(rays, death / 200.0, additive);
            for vertex in &mut additive[first_ray..] {
                vertex.layer |= u32::from(horizon_client::mesher::VERY_BRIGHT) << 16;
            }
        }
        if let Some(crystal) = dragon.nearest_crystal.and_then(|i| game.crystals.get(i)) {
            let bob = f64::from(horizon_client::end_crystal::y(crystal.time as f32 + a));
            let to = glam::DVec3::new(
                crystal.position.x,
                crystal.position.y + bob,
                crystal.position.z,
            );
            game.crystal_beam(pos, to - pos, game.visual_ticks() as f32 + a, camera, out);
        }
    }
}

fn animate(
    game: &Game<'_>,
    dragon: &Dragon,
    poses: &mut Poses,
    alpha: f32,
    flap: f32,
    bounce: f32,
) {
    let h = |delay| dragon.sample_lerp(delay, alpha);
    poses.get("jaw")[3] = (flap.sin() + 1.0) * 0.2;
    let sitting = dragon.phase.sitting();
    let landing = matches!(dragon.phase, Phase::Landing { .. } | Phase::Takeoff { .. });
    let egg_dist = {
        let p = game.podium_top();
        ((p.x - dragon.position.x).powi(2)
            + (p.y - dragon.position.y).powi(2)
            + (p.z - dragon.position.z).powi(2))
        .sqrt()
    };
    let head_offset = |part: usize, start: (f64, f32), point: (f64, f32)| {
        if landing {
            part as f32 / (egg_dist / 4.0).max(1.0) as f32
        } else if sitting {
            part as f32
        } else if part == 6 {
            0.0
        } else {
            (point.0 - start.0) as f32
        }
    };
    let start = h(6);
    let rot2y = wrap(h(5).1 - h(10).1);
    let rot = wrap(h(5).1 + rot2y / 2.0);
    let deg = std::f32::consts::PI / 180.0;
    let (mut x, mut y, mut z) = (0.0, 20.0, -12.0);
    for (i, name) in ["neck0", "neck1", "neck2", "neck3", "neck4"]
        .into_iter()
        .enumerate()
    {
        let point = h(5 - i);
        let pose = poses.get(name);
        let rx = (i as f32 * 0.45 + flap).cos() * 0.15 + head_offset(i, start, point) * deg * 7.5;
        let ry = wrap(point.1 - start.1) * deg * 1.5;
        pose[..6].copy_from_slice(&[x, y, z, rx, ry, -wrap(point.1 - rot) * deg * 1.5]);
        x -= ry.sin() * rx.cos() * 10.0;
        y += rx.sin() * 10.0;
        z -= ry.cos() * rx.cos() * 10.0;
    }
    let current = h(0);
    poses.get("head")[..6].copy_from_slice(&[
        x,
        y,
        z,
        wrap(head_offset(6, start, current)) * deg * 7.5,
        wrap(current.1 - start.1) * deg,
        -wrap(current.1 - rot) * deg,
    ]);
    poses.get("body")[5] = -rot2y * 1.5 * deg;
    let wing = [0.125 - flap.cos() * 0.2, -0.25, -(flap.sin() + 0.125) * 0.8];
    let tip = ((flap + 2.0).sin() + 0.5) * 0.75;
    poses.get("left_wing")[3..6].copy_from_slice(&wing);
    poses.get("right_wing")[3..6].copy_from_slice(&[wing[0], -wing[1], -wing[2]]);
    poses.get("left_wing_tip")[5] = tip;
    poses.get("right_wing_tip")[5] = -tip;
    for (names, angle) in [
        (["left_hind_leg", "right_hind_leg"], 1.0),
        (["left_hind_leg_tip", "right_hind_leg_tip"], 0.5),
        (["left_hind_foot", "right_hind_foot"], 0.75),
        (["left_front_leg", "right_front_leg"], 1.3),
        (["left_front_leg_tip", "right_front_leg_tip"], 0.5),
        (["left_front_foot", "right_front_foot"], 0.75),
    ] {
        for name in names {
            poses.get(name)[3] = angle + bounce * 0.1;
        }
    }
    let mut tail_x = 0.0;
    let (mut x, mut y, mut z) = (0.0, 10.0, 60.0);
    let start = h(11);
    for (i, name) in [
        "tail0", "tail1", "tail2", "tail3", "tail4", "tail5", "tail6", "tail7", "tail8", "tail9",
        "tail10", "tail11",
    ]
    .into_iter()
    .enumerate()
    {
        let point = h(12 + i);
        tail_x += (i as f32 * 0.45 + flap).sin() * 0.05;
        let rx = tail_x + (point.0 - start.0) as f32 * deg * 7.5;
        let ry = (wrap(point.1 - start.1) * 1.5 + 180.0) * deg;
        poses.get(name)[..6].copy_from_slice(&[x, y, z, rx, ry, wrap(point.1 - rot) * deg * 1.5]);
        y += rx.sin() * 10.0;
        z -= ry.cos() * rx.cos() * 10.0;
        x -= ry.sin() * rx.cos() * 10.0;
    }
}
