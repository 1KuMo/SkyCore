// SPDX-License-Identifier: LGPL-3.0-or-later
// Horizon 050b304's per-dragon geometry, with an outline on the base mesh.
fn render(
    game: &Game<'_>,
    d: &Dragon,
    camera: glam::DVec3,
    alpha: f64,
    out: &mut Vec<Vertex>,
    additive: &mut Vec<Vertex>,
) {
    let Some(model) = game.dragon_model.as_ref() else {
        return;
    };
    let a = alpha as f32;
    let sprite = |n: &str| {
        game.gui
            .atlas
            .sprites
            .get(n)
            .map(|r| [r.u0, r.v0, r.u1, r.v1])
    };
    let (Some(skin), Some(eyes)) = (
        sprite("entity/enderdragon/dragon"),
        sprite("entity/enderdragon/dragon_eyes"),
    ) else {
        return;
    };
    let p = d.previous.lerp(d.position, alpha);
    let pos = glam::DVec3::new(p.x, p.y, p.z);
    let h = |delay: usize| d.sample_lerp(delay, a);
    let yr = h(7).1;
    let rot2 = (h(5).0 - h(10).0) as f32;
    let mut base = glam::Mat4::from_translation((pos - camera).as_vec3())
        * glam::Mat4::from_rotation_y((-yr).to_radians())
        * glam::Mat4::from_rotation_x((rot2 * 10.0).to_radians())
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 1.0))
        * glam::Mat4::from_scale(glam::Vec3::new(-1.0, -1.0, 1.0))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.501, 0.0));
    let rays_base = base * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.0, -2.0));
    let flap = (d.old_flap + (d.flap - d.old_flap) * a) * std::f32::consts::TAU;
    let mut bounce = (flap - 1.0).sin() + 1.0;
    bounce = (bounce * bounce + bounce * 2.0) * 0.05;
    base *=
        glam::Mat4::from_translation(glam::Vec3::new(0.0, (bounce - 2.0) * 16.0, -48.0) / 16.0)
            * glam::Mat4::from_rotation_x((bounce * 2.0).to_radians());
    let mut poses = horizon_client::mobs::anim::Poses::pooled();
    poses.reset(model);
    poses.get("jaw")[3] = (flap.sin() + 1.0) * 0.2;
    let sitting = d.phase.sitting();
    let landing = ::core::matches!(d.phase, Phase::Landing { .. } | Phase::Takeoff { .. });
    let egg_dist = {
        let p = game.podium_top();
        ((p.x - d.position.x).powi(2)
            + (p.y - d.position.y).powi(2)
            + (p.z - d.position.z).powi(2))
        .sqrt()
    };
    let head_offset = |part: usize, start: (f64, f32), point: (f64, f32)| -> f32 {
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
    let (mut xx, mut yy, mut zz) = (0.0f32, 20.0f32, -12.0f32);
    for i in 0..5 {
        let point = h(5 - i);
        let pose = poses.get(&::std::format!("neck{i}"));
        let neck_x = (i as f32 * 0.45 + flap).cos() * 0.15;
        pose[4] = wrap(point.1 - start.1) * deg * 1.5;
        pose[3] = neck_x + head_offset(i, start, point) * deg * 1.5 * 5.0;
        pose[5] = -wrap(point.1 - rot) * deg * 1.5;
        pose[0] = xx;
        pose[1] = yy;
        pose[2] = zz;
        let (xr, yrr) = (pose[3], pose[4]);
        xx -= yrr.sin() * xr.cos() * 10.0;
        yy += xr.sin() * 10.0;
        zz -= yrr.cos() * xr.cos() * 10.0;
    }
    let current = h(0);
    let head = poses.get("head");
    head[0] = xx;
    head[1] = yy;
    head[2] = zz;
    head[4] = wrap(current.1 - start.1) * deg;
    head[3] = wrap(head_offset(6, start, current)) * deg * 1.5 * 5.0;
    head[5] = -wrap(current.1 - rot) * deg;
    poses.get("body")[5] = -rot2y * 1.5 * deg;
    let lw = [0.125 - flap.cos() * 0.2, -0.25, -(flap.sin() + 0.125) * 0.8];
    let lt = ((flap + 2.0).sin() + 0.5) * 0.75;
    {
        let p = poses.get("left_wing");
        (p[3], p[4], p[5]) = (lw[0], lw[1], lw[2]);
    }
    poses.get("left_wing_tip")[5] = lt;
    {
        let p = poses.get("right_wing");
        (p[3], p[4], p[5]) = (lw[0], -lw[1], -lw[2]);
    }
    poses.get("right_wing_tip")[5] = -lt;
    for side in ["left", "right"] {
        poses.get(&::std::format!("{side}_hind_leg"))[3] = 1.0 + bounce * 0.1;
        poses.get(&::std::format!("{side}_hind_leg_tip"))[3] = 0.5 + bounce * 0.1;
        poses.get(&::std::format!("{side}_hind_foot"))[3] = 0.75 + bounce * 0.1;
        poses.get(&::std::format!("{side}_front_leg"))[3] = 1.3 + bounce * 0.1;
        poses.get(&::std::format!("{side}_front_leg_tip"))[3] = -0.5 - bounce * 0.1;
        poses.get(&::std::format!("{side}_front_foot"))[3] = 0.75 + bounce * 0.1;
    }
    let mut tail_x = 0.0f32;
    let (mut xx, mut yy, mut zz) = (0.0f32, 10.0f32, 60.0f32);
    let start = h(11);
    for i in 0..12 {
        let point = h(12 + i);
        tail_x += (i as f32 * 0.45 + flap).sin() * 0.05;
        let p = poses.get(&::std::format!("tail{i}"));
        p[4] = (wrap(point.1 - start.1) * 1.5 + 180.0) * deg;
        p[3] = tail_x + (point.0 - start.0) as f32 * deg * 1.5 * 5.0;
        p[5] = wrap(point.1 - rot) * deg * 1.5;
        p[0] = xx;
        p[1] = yy;
        p[2] = zz;
        let (xr, yrr) = (p[3], p[4]);
        yy += xr.sin() * 10.0;
        zz -= yrr.cos() * xr.cos() * 10.0;
        xx -= yrr.sin() * xr.cos() * 10.0;
    }
    let [x, y, z] = d.position.components().map(jmath::floor_i32);
    let l = game.world.light(x, y, z);
    let light = (u32::from(l >> 4) * 16) | ((u32::from(l & 15) * 16) << 8);
    let death = if d.death_time > 0 {
        d.death_time as f32 + a
    } else {
        0.0
    };
    let mask = sprite("entity/enderdragon/dragon_exploding").filter(|_| death > 0.0);
    let (color, overlay) = if mask.is_some() {
        (dissolve_color(death), horizon_client::gfx::DISSOLVE_OVERLAY)
    } else {
        (0xFFFF_FFFF, u32::from(d.hurt_time > 0))
    };
    let first = out.len();
    horizon_client::mobs::render::draw(model, base, &poses, skin, color, light, overlay, out);
    if let Some(mask) = mask {
        dissolve_mask(&mut out[first..], skin, mask);
    }
    if skyblock_core::observing_m7_dragons()
        && let Some(color) = game.entity_outline(d.id, "minecraft:ender_dragon", None)
    {
        game.mark_outline(&out[first..], color);
    }
    let glow = game
        .res
        .mob_data()
        .emissive
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .overlay("entity/enderdragon/dragon")
        .and_then(sprite);
    if let Some(glow) = glow.filter(|_| mask.is_none()) {
        let full = horizon_client::mobs::render::FULL_BRIGHT;
        horizon_client::mobs::render::draw(model, base, &poses, glow, color, full, 0, out);
    }
    let eyes_start = additive.len();
    horizon_client::mobs::render::draw(
        model,
        base,
        &poses,
        eyes,
        0xFFFF_FFFF,
        240 | 240 << 8,
        0,
        additive,
    );
    for v in &mut additive[eyes_start..] {
        v.layer =
            2 | horizon_client::gfx::OIT_ENTITY | u32::from(horizon_client::mesher::BRIGHT) << 16;
        v.normal = [0; 4];
    }
    game.lit_entity(first..out.len());
    if death > 0.0 {
        let rays = additive.len();
        game.dragon_rays(rays_base, death / 200.0, additive);
        for v in &mut additive[rays..] {
            v.layer |= u32::from(horizon_client::mesher::VERY_BRIGHT) << 16;
        }
    }
    if let Some(c) = d
        .nearest_crystal
        .and_then(|c| game.crystals.get(game.crystals.locate(c)?))
    {
        let bob = f64::from(horizon_client::end_crystal::y(c.time as f32 + a));
        let to = glam::DVec3::new(c.position.x, c.position.y + bob, c.position.z);
        game.crystal_beam(pos, to - pos, game.visual_ticks() as f32 + a, camera, out);
    }
}
