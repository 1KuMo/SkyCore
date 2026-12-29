//! World overlays from current dungeon state and observations.

use super::*;

impl State {
    pub(super) fn draw_dungeon_world(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderLevelStageEvent<'_>,
    ) {
        if event.stage != RenderLevelStage::AfterLevel {
            return;
        }
        let _timer = PhaseTimer::start(6);
        let config = self.config.get_or_init(|| load_config(host));
        let waypoints_visible = *self.visible.lock().unwrap();
        let points = self
            .points
            .get_or_init(|| load_points(host, &config.waypoints.mode));
        let Some(player) = host.local_player() else {
            return;
        };
        let Some(pos) = player.entity().position(host) else {
            return;
        };
        let (zone, in_catacombs) = {
            let zone_state = self.zone.lock().unwrap();
            (zone_state.name.clone(), zone_state.in_catacombs)
        };
        let projection = self.projection.lock().unwrap().clone();
        let detected_room = self.room_detection.lock().unwrap().room.clone();
        let current_room = projection
            .as_ref()
            .map(|projection| projection.room.clone())
            .or(detected_room);
        let projection_ready = projection.as_ref().is_some_and(|projection| {
            let rooms = self
                .rooms
                .get_or_init(|| load_rooms(host, &config.core_aliases));
            projection_complete(projection, rooms)
        });
        let r2 = config.waypoints.radius * config.waypoints.radius;
        let mut lines = Vec::new();
        let mut quads = Vec::new();
        if self.in_skyblock.load(Ordering::Relaxed) {
            ability_overlays::draw(host, &config.ability_overlays, &mut quads);
        }
        if in_catacombs {
            if config.boss_overlays.hud.terracottas
                && terracotta_timer::in_arena(pos)
                && let Some(level) = player.level(host)
            {
                terracotta_timer::draw(level, event.draw);
            }
            blood_camp::render(host, event, &mut lines);
            self.devices.lock().unwrap().render(
                host,
                event,
                &config.devices,
                &mut lines,
                &mut quads,
            );
            if config.dragons.enabled && dragons::in_arena(pos) {
                dragons::render(
                    &self.dragons.lock().unwrap(),
                    host,
                    &config.dragons,
                    &mut lines,
                    event.draw,
                );
            }
            if let Some(level) = player.level(host) {
                let (floor, in_boss) = {
                    let splits = self.dungeon_splits.lock().unwrap();
                    (splits.floor_number(), splits.in_boss())
                };
                let candidates = self.boss_candidates.lock().unwrap();
                if floor == 5 && in_boss && config.boss_overlays.hud.livid.enabled {
                    livid_helper::render(
                        host,
                        level,
                        &config.boss_overlays.hud.livid,
                        &candidates,
                        &mut lines,
                        &mut quads,
                    );
                }
                boss_overlays::render(
                    host,
                    level,
                    floor,
                    &candidates,
                    pos,
                    &config.boss_overlays,
                    &mut lines,
                    &mut quads,
                    event.draw,
                );
            }
        }
        if in_catacombs && config.puzzle_blaze {
            if let Some(projection) = projection.as_ref().filter(|projection| {
                !projection.tiles.is_empty()
                    && matches!(projection.room.as_str(), "Lower Blaze" | "Higher Blaze")
            }) && let Some(level) = host.level("minecraft:overworld")
            {
                let blazes = blaze_stands(host, level, projection);
                let positions = blazes
                    .iter()
                    .take(2)
                    .filter_map(|stand| stand.position(host))
                    .collect::<Vec<_>>();
                for (index, at) in positions.iter().enumerate() {
                    add_box(
                        &mut lines,
                        &mut quads,
                        [at[0] - 0.8, at[1] - 2.0, at[2] - 0.8],
                        [at[0] + 0.8, at[1] + 0.4, at[2] + 0.8],
                        if index == 0 { 0xff00e676 } else { 0xffffd600 },
                        WorldDepth::ThroughWalls,
                    );
                }
                if let (Some(first), Some(second)) = (positions.first(), positions.get(1)) {
                    lines.push(WorldLine::new(
                        [first[0], first[1] + 0.8, first[2]],
                        [second[0], second[1] + 0.8, second[2]],
                        0xffffd600,
                        2.0,
                        WorldDepth::ThroughWalls,
                    ));
                }
            }
        }
        if in_catacombs
            && config.puzzle_three_weirdos
            && current_room.as_deref() == Some("Three Weirdos")
        {
            let weirdos = self.weirdos.lock().unwrap();
            let scope_matches = match projection.as_ref().and_then(projection_scope) {
                Some(scope) => weirdos.scope == Some(scope),
                None => true,
            };
            if weirdos.status == SolverStatus::Suggested && scope_matches {
                if let Some([x, y, z]) = weirdos.correct {
                    add_box(
                        &mut lines,
                        &mut quads,
                        [x as f64, y as f64, z as f64],
                        [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0],
                        0xff00e676,
                        WorldDepth::ThroughWalls,
                    );
                }
                for [x, y, z] in &weirdos.wrong {
                    add_box(
                        &mut lines,
                        &mut quads,
                        [*x as f64, *y as f64, *z as f64],
                        [*x as f64 + 1.0, *y as f64 + 1.0, *z as f64 + 1.0],
                        0xffff1744,
                        WorldDepth::ThroughWalls,
                    );
                }
            }
        }
        if in_catacombs && config.puzzle_boulder && current_room.as_deref() == Some("Boulder") {
            let boulder = self.boulder.lock().unwrap();
            let scope_matches = match projection.as_ref().and_then(projection_scope) {
                Some(scope) => boulder.scope == Some(scope),
                None => false,
            };
            if scope_matches && let Some(step) = boulder_render_step(&boulder) {
                let [x, y, z] = step.render;
                add_box(
                    &mut lines,
                    &mut quads,
                    [x as f64, y as f64, z as f64],
                    [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0],
                    0xff55ff55,
                    WorldDepth::ThroughWalls,
                );
            }
        }
        if in_catacombs
            && config.puzzle_creeper_beams
            && current_room.as_deref() == Some("Creeper Beams")
        {
            let beams = self.beams.lock().unwrap();
            let scope_matches = match projection.as_ref().and_then(projection_scope) {
                Some(scope) => beams.scope == Some(scope),
                None => false,
            };
            if scope_matches && let Some(pairs) = beams_render_pairs(&beams) {
                for pair in pairs {
                    let [x1, y1, z1] = pair.first;
                    let [x2, y2, z2] = pair.second;
                    add_box(
                        &mut lines,
                        &mut quads,
                        [x1 as f64, y1 as f64, z1 as f64],
                        [x1 as f64 + 1.0, y1 as f64 + 1.0, z1 as f64 + 1.0],
                        pair.color,
                        WorldDepth::ThroughWalls,
                    );
                    add_box(
                        &mut lines,
                        &mut quads,
                        [x2 as f64, y2 as f64, z2 as f64],
                        [x2 as f64 + 1.0, y2 as f64 + 1.0, z2 as f64 + 1.0],
                        pair.color,
                        WorldDepth::ThroughWalls,
                    );
                    lines.push(WorldLine::new(
                        [x1 as f64 + 0.5, y1 as f64 + 0.5, z1 as f64 + 0.5],
                        [x2 as f64 + 0.5, y2 as f64 + 0.5, z2 as f64 + 0.5],
                        pair.color,
                        2.0,
                        WorldDepth::ThroughWalls,
                    ));
                }
            }
        }
        if in_catacombs
            && config.puzzle_quiz
            && let Some(projection) = projection.as_ref()
            && projection
                .tiles
                .contains(&(dungeon_tile(pos[0]), dungeon_tile(pos[2])))
            && let Some(positions) = puzzle_quiz::quiz_choice_positions(projection)
            && let Some(level) = player.level(host)
            && let Some((index, _)) = self.quiz.lock().unwrap().answer(level)
        {
            let [x, y, z] = positions[index].map(f64::from);
            add_box(
                &mut lines,
                &mut quads,
                [x, y, z],
                [x + 1.0, y + 1.0, z + 1.0],
                0xff00e676,
                WorldDepth::ThroughWalls,
            );
        }
        if in_catacombs && config.puzzle_ice_fill && current_room.as_deref() == Some("Ice Fill") {
            let ice = self.ice_fill.lock().unwrap();
            if ice.status == SolverStatus::Suggested {
                add_ice_fill_path(&mut lines, &ice.path);
            }
        }
        if in_catacombs
            && config.puzzle_tic_tac_toe
            && current_room.as_deref() == Some("Tic Tac Toe")
        {
            let tic_tac_toe = self.tic_tac_toe.lock().unwrap();
            if tic_tac_toe.status == SolverStatus::Suggested {
                for &[x, y, z] in &tic_tac_toe.best_moves {
                    add_tic_tac_toe_move(&mut lines, &mut quads, [x, y, z]);
                }
            }
        }
        if in_catacombs
            && config.puzzle_teleport_maze
            && current_room.as_deref() == Some("Teleport Maze")
        {
            let maze = self.teleport_maze.lock().unwrap();
            for &pad in &maze.pads {
                let [x, y, z] = pad;
                add_box(
                    &mut lines,
                    &mut quads,
                    [x as f64, y as f64, z as f64],
                    [x as f64 + 1.0, y as f64 + 0.15, z as f64 + 1.0],
                    if maze.visited.contains(&pad) {
                        0xffff1744
                    } else {
                        0xff00e676
                    },
                    WorldDepth::ThroughWalls,
                );
            }
        }
        if in_catacombs
            && config.puzzle_water_board
            && current_room.as_deref() == Some("Water Board")
            && let (Some(projection), Some(level)) =
                (projection.as_ref(), host.level("minecraft:overworld"))
        {
            // Only inspect the five reference gate markers. The old
            // room-wide 20-layer scan did ~20k reads *per rendered frame*.
            for offset in 0..=4 {
                let [x, y, z] = project_room_block(projection, water_room_local([0, 56, offset]));
                if let Some(color) = level
                    .block(host, [x, y, z])
                    .and_then(mod_api::__private::block_key_id)
                    .and_then(water_board_color)
                {
                    add_box(
                        &mut lines,
                        &mut quads,
                        [x as f64, y as f64, z as f64],
                        [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0],
                        color,
                        WorldDepth::ThroughWalls,
                    );
                }
            }
            let (current, next, started_at) = {
                let water = self.water_board.lock().unwrap();
                let mut pending =
                    water_pending(&water).take(if water.status == SolverStatus::Suggested {
                        2
                    } else {
                        0
                    });
                (pending.next(), pending.next(), water.started_at)
            };
            if let Some((index, delay, [x, y, z])) = current {
                add_box(
                    &mut lines,
                    &mut quads,
                    [x as f64 - 0.2, y as f64 - 0.2, z as f64 - 0.2],
                    [x as f64 + 1.2, y as f64 + 1.2, z as f64 + 1.2],
                    0xff00e676,
                    WorldDepth::ThroughWalls,
                );
                if let Some((_, _, next)) = next {
                    lines.push(WorldLine::new(
                        [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5],
                        [
                            next[0] as f64 + 0.5,
                            next[1] as f64 + 0.5,
                            next[2] as f64 + 0.5,
                        ],
                        0xffffff33,
                        2.0,
                        WorldDepth::ThroughWalls,
                    ));
                }
                let remaining = started_at.map_or(delay, |at| delay - at.elapsed().as_secs_f64());
                let key = water_lever_key(index);
                let label = if remaining <= 0.0 {
                    format!("{key}: CLICK")
                } else if started_at.is_none() {
                    format!("{key}: après eau +{delay:.1}s")
                } else {
                    format!("{key}: attendre {remaining:.1}s")
                };
                let _ = event.draw.text(&WorldText::new(
                    [x as f64 + 0.5, y as f64 + 1.35, z as f64 + 0.5],
                    label,
                    0xff00e676,
                    WorldDepth::ThroughWalls,
                ));
            }
        }
        if in_catacombs
            && !self.dungeon_keys.lock().unwrap().blood_open
            && !self.dungeon_splits.lock().unwrap().in_boss()
            && projection.as_ref().is_some_and(|room| {
                room.tiles
                    .contains(&(dungeon_tile(pos[0]), dungeon_tile(pos[2])))
            })
        {
            let doors = self.dungeon_doors.lock().unwrap();
            let fairy = *self.fairy_entry.lock().unwrap();
            if let Some(door) = fairy.filter(|_| config.fairy_entrance.enabled) {
                let (min, max) = door_bounds(door);
                outline_edges(
                    &mut lines,
                    box_corners(min, max),
                    config.fairy_entrance.color,
                    WorldDepth::ThroughWalls,
                    3.0,
                );
            } else {
                for (&door, &kind) in doors.iter() {
                    let (min, max) = door_bounds(door);
                    outline_edges(
                        &mut lines,
                        box_corners(min, max),
                        door_color(kind),
                        WorldDepth::ThroughWalls,
                        3.0,
                    );
                }
            }
        }
        if in_catacombs && config.star_mobs && config.dungeon_star_scan {
            for id in self.starred_entity_ids.lock().unwrap().iter().copied() {
                if id == player.entity().id() {
                    continue;
                }
                if let Some(entity) = host.entity(id) {
                    if entity.position(host).is_some() {
                        let bounds = entity.bounding_box(host).or_else(|| {
                            entity.position(host).map(|at| {
                                [
                                    [at[0] - 0.35, at[1], at[2] - 0.35],
                                    [at[0] + 0.35, at[1] + 1.8, at[2] + 0.35],
                                ]
                            })
                        });
                        if let Some([min, max]) = bounds {
                            add_box(
                                &mut lines,
                                &mut quads,
                                min,
                                max,
                                0xff00ffff,
                                WorldDepth::ThroughWalls,
                            );
                        }
                    }
                }
            }
        }
        if waypoints_visible
            && config.dungeon_secrets
            && config.waypoints.enabled
            && config.waypoints.test_at_spawn
        {
            let at = [pos[0], pos[1], pos[2]];
            lines.push(WorldLine::new(
                [at[0] - 0.75, at[1], at[2] - 0.75],
                [at[0] + 0.75, at[1] + 1.5, at[2] + 0.75],
                0xff00ff00,
                3.0,
                WorldDepth::ThroughWalls,
            ));
            quads.push(WorldQuad::new(
                [
                    [at[0] - 0.5, at[1], at[2] - 0.5],
                    [at[0] - 0.5, at[1] + 1.0, at[2] - 0.5],
                    [at[0] + 0.5, at[1] + 1.0, at[2] + 0.5],
                    [at[0] + 0.5, at[1], at[2] + 0.5],
                ],
                0x6600ff00,
                WorldDepth::ThroughWalls,
            ));
            let _ = event.draw.text(&WorldText::new(
                [at[0], at[1] + 2.0, at[2]],
                format!("SkyblockCore TEST ({})", points.len()),
                0xff00ff00,
                WorldDepth::ThroughWalls,
            ));
        }
        if waypoints_visible
            && config.dungeon_secrets
            && config.waypoints.enabled
            && (!config.waypoints.only_in_valid_zones
                || (in_catacombs && point_is_in_zone(PointSource::Odin, &zone)))
            && let Some(projection) = projection.as_ref().filter(|_| projection_ready)
        {
            let hidden = self.hidden_waypoints.lock().unwrap();
            let by_room = self.points_by_room.get_or_init(|| {
                let mut index = HashMap::<_, Vec<_>>::new();
                for (i, point) in points.iter().enumerate() {
                    if matches!(point.source, PointSource::Odin | PointSource::Stella) {
                        index
                            .entry(dungeon_rooms::room_key(&point.room))
                            .or_default()
                            .push(i);
                    }
                }
                index
            });
            let room_points = by_room.get(&dungeon_rooms::room_key(&projection.room));
            for p in room_points
                .into_iter()
                .flatten()
                .map(|&i| &points[i])
                .filter(|p| config.waypoints.categories.iter().any(|c| c == &p.category))
            {
                let at = projected_point(p, projection);
                if !waypoint_in_projection(at, projection) {
                    continue;
                }
                let d = [at[0] - pos[0], at[1] - pos[1], at[2] - pos[2]];
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > r2 {
                    continue;
                }
                if !hidden.is_empty() && hidden.contains(&waypoint_key(p)) {
                    continue;
                }
                let depth = if config.waypoints.through_walls {
                    WorldDepth::ThroughWalls
                } else {
                    WorldDepth::Tested
                };
                let color = waypoint_color(&p.category);
                let (min, max) = projected_aabb(p, projection);
                outline_edges(&mut lines, box_corners(min, max), color, depth, 3.0);
                if let Some(label) = waypoint_label(&p.category) {
                    let _ = event.draw.text(
                        &WorldText::new(
                            [at[0], f64::from(p.y) + 0.5, at[2]],
                            label,
                            u32::MAX,
                            depth,
                        )
                        .scale_with_distance(),
                    );
                }
            }
        }
        let _ = event.draw.lines(&lines);
        let _ = event.draw.quads(&quads);
    }
}
