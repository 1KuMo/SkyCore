//! Room diagnostics and slow-phase reporting.

use super::{dungeon_rooms::slime_clay_rotation, puzzle_water_board::water_board_debug, *};

pub(super) fn write_room_debug(
    host: &dyn ClientHost,
    rooms: &[RoomInfo],
    points: &[Point],
    position: [f64; 3],
    detection: &RoomDetection,
    keys: &DungeonKeys,
    hud: &HudState,
    map_packets_seen: u64,
    map_packets_seen_dungeon: u64,
    splits_debug: &str,
) {
    let Some(level) = host
        .level("minecraft:overworld")
        .or_else(|| dungeon_map_level(host))
    else {
        return;
    };
    let tile_x = dungeon_tile(position[0]);
    let tile_z = dungeon_tile(position[2]);
    let center_x = dungeon_center(tile_x);
    let center_z = dungeon_center(tile_z);
    let corner_x = dungeon_origin(tile_x);
    let corner_z = dungeon_origin(tile_z);
    let mut output = String::new();
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    output.push_str(&format!(
        "\n[unix={epoch} {:02}:{:02}:{:02} UTC] skyblock_core room debug\n",
        (epoch / 3600) % 24,
        (epoch / 60) % 60,
        epoch % 60
    ));
    output.push_str(&dungeon_map_debug(host, level));
    output.push_str(&format!(
        "dungeon_map: map_packets_seen={map_packets_seen} while_in_catacombs={map_packets_seen_dungeon}\n"
    ));
    output.push_str(splits_debug);
    output.push_str(&format!(
        "player=({:.3}, {:.3}, {:.3}) tile=({}, {})\n",
        position[0], position[1], position[2], tile_x, tile_z
    ));
    output.push_str(&format!(
        "center=({}, {}) tile_origin=({}, {})\n",
        center_x, center_z, corner_x, corner_z
    ));
    output.push_str("neighbor centers:\n");
    for (dx, dz) in [
        (-32, 0),
        (32, 0),
        (0, -32),
        (0, 32),
        (-16, 0),
        (16, 0),
        (0, -16),
        (0, 16),
    ] {
        output.push_str(&format!("  ({}, {})\n", center_x + dx, center_z + dz));
    }
    output.push_str("neighbor cores:\n");
    for (label, dx, dz) in [
        ("WEST", -32, 0),
        ("EAST", 32, 0),
        ("NORTH", 0, -32),
        ("SOUTH", 0, 32),
    ] {
        let scan = scan_core(host, level, center_x + dx, center_z + dz);
        output.push_str(&format!(
            "  {} ({}, {}) -> {}\n",
            label,
            center_x + dx,
            center_z + dz,
            scan.as_ref().map_or_else(
                || "UNAVAILABLE".to_owned(),
                |scan| { format!("{} (legacy={})", scan.hash, scan.legacy_hash) }
            )
        ));
    }
    if let Some(scan) = scan_core(host, level, center_x, center_z) {
        output.push_str(&format!(
            "core={} legacy_core={} highest={}\n",
            scan.hash, scan.legacy_hash, scan.highest
        ));
        output.push_str(&format!("raw_hash_string={}\n", scan.raw_hash_string));
        output.push_str("first_non_air:\n");
        for (y, block) in scan.non_air {
            output.push_str(&format!("  y={} -> \"{}\"\n", y, block));
        }
    } else {
        output.push_str("core=UNAVAILABLE (a block read returned None)\n");
    }
    output.push_str("known cores (first 5):\n");
    for (room_index, room) in rooms.iter().enumerate() {
        for (core_index, core) in room.cores.iter().take(5 - room_index.min(5)).enumerate() {
            output.push_str(&format!("  {}[{}] = {}\n", room.name, core_index, core));
            if room_index + core_index >= 4 {
                break;
            }
        }
        if room_index >= 4 {
            break;
        }
    }
    output.push_str("blue_terracotta probes:\n");
    if let Some(projection) = &detection.projection {
        if let Some(room) = rooms.iter().find(|room| room.name == projection.room) {
            output.push_str(&format!(
                "odin_geometry shape={} tiles={} required={} complete_tiles={}\n",
                room.shape,
                projection.tiles.len(),
                room_tile_count(room),
                projection.tiles.len() >= room_tile_count(room)
            ));
            if projection.tiles.len() < room_tile_count(room) {
                output.push_str(
                    "  PARTIAL_ROOM: all known tiles are probed for blue; full Odin geometry deferred\n",
                );
                let probe = room_clay_probe(host, level, &projection.tiles, room);
                output.push_str(&format!(
                    "  partial_probe_result={probe:?} reason={}\n",
                    if probe.is_some() {
                        "ACCEPT_PARTIAL_BLUE_TERRACOTTA"
                    } else {
                        "NO_BLUE_ON_LOADED_KNOWN_TILE"
                    }
                ));
            }
            if let Some(candidates) = odin_clay_candidates(&projection.tiles, &room.shape)
                .filter(|_| projection.tiles.len() >= room_tile_count(room))
            {
                for (rot, source_tile, x, z) in candidates {
                    let y = scan_core(
                        host,
                        level,
                        dungeon_center(source_tile.0),
                        dungeon_center(source_tile.1),
                    )
                    .map(|scan| scan.highest);
                    let block = y.and_then(|height| {
                        level
                            .block(host, [x, height, z])
                            .and_then(mod_api::__private::block_key_id)
                    });
                    let candidate_pivot = y.map(|height| {
                        let clay = [x, height, z];
                        let mut candidate = projection.clone();
                        candidate.rotation = physical_corner(&candidate, clay);
                        set_physical_corner(&mut candidate);
                        (candidate.rotation, candidate.pivot_x, candidate.pivot_z)
                    });
                    let reason = if y.is_none() {
                        "REJECT_CENTER_SCAN_UNAVAILABLE"
                    } else if block.is_none() {
                        "REJECT_PROBE_UNLOADED"
                    } else if block != Some("minecraft:blue_terracotta") {
                        "REJECT_NOT_BLUE_TERRACOTTA"
                    } else {
                        "ACCEPT_BLUE_TERRACOTTA"
                    };
                    output.push_str(&format!(
                        "  odin_rot={rot} source_tile={source_tile:?} probe=({x},{y:?},{z}) block={block:?} skyblocker_rotation_pivot={candidate_pivot:?} reason={reason}\n"
                    ));
                }
            } else if projection.tiles.len() >= room_tile_count(room) {
                output.push_str("  REJECT_GEOMETRY_NO_CANDIDATES\n");
            }
        } else {
            output.push_str("  REJECT_ROOM_METADATA_MISSING\n");
        }
    }
    if let Some(projection) = &detection.projection
        && projection.terracotta_found
    {
        output.push_str(&format!(
            "  retained rotation={} at ({}, {}, {})\n",
            projection.rotation,
            projection.terracotta[0],
            projection.terracotta[1],
            projection.terracotta[2]
        ));
    } else {
        output.push_str(
            "PIVOT_NOT_FOUND: room-relative waypoints disabled; global starred mobs unaffected\n",
        );
    }
    if let Some(projection) = detection
        .projection
        .as_ref()
        .filter(|projection| projection.terracotta_found)
    {
        if projection.room == "Water Board" {
            output.push_str(&water_board_debug(host, projection));
            let state = scan_water_board_state(
                host,
                projection,
                projection_scope(projection).unwrap_or((tile_x, tile_z)),
            );
            if let Some((index, delay, position)) = state.sequence.first() {
                output.push_str(&format!(
                    "water_board_debug: next_lever={} delay={delay:.2} world={position:?}\n",
                    water_lever_key(*index)
                ));
            } else {
                output.push_str("water_board_debug: next_lever=NONE\n");
            }
        } else if projection.room == "Ice Fill" {
            let state = scan_ice_fill_state(
                host,
                projection,
                projection_scope(projection).unwrap_or((tile_x, tile_z)),
                &IceSolverState::default(),
            );
            let altitude = state.path.first().map(|position| position[1]);
            output.push_str(&format!(
                "ice_fill_debug: detected_cells={} altitude={altitude:?} path_cells={} status={:?} {}\n",
                state.detected_cells,
                state.path.len(),
                state.status,
                state.diagnostic
            ));
        } else if projection.room == "Tic Tac Toe" {
            let state = scan_tic_tac_toe_state(
                host,
                Some(projection),
                projection_scope(projection).unwrap_or((tile_x, tile_z)),
            );
            output.push_str(&format!(
                "tic_tac_toe_debug: frames={} board={:?} best_moves={:?} status={:?}\n",
                state.frames.len(),
                state.board,
                state.best_moves,
                state.status
            ));
            if let Some(snapshot) = TIC_TAC_TOE_FRAMES.lock().unwrap().as_ref() {
                let maps = snapshot
                    .frames
                    .iter()
                    .filter(|(p, _)| entity_in_projection(p.map(f64::from), projection))
                    .take(20)
                    .collect::<Vec<_>>();
                output.push_str(&format!(
                    "tic_tac_toe_native: level={:?} age_ms={} map_frames={maps:?}\n",
                    snapshot.level,
                    snapshot.observed.elapsed().as_millis(),
                ));
            }
        }
    }
    let mut probe_tiles = detection
        .projection
        .as_ref()
        .map(|projection| projection.tiles.iter().copied().collect::<Vec<_>>())
        .unwrap_or_else(|| vec![(tile_x, tile_z)]);
    probe_tiles.sort_unstable();
    for (tx, tz) in probe_tiles {
        let cx = dungeon_center(tx);
        let cz = dungeon_center(tz);
        let y = scan_core(host, level, cx, cz).map(|scan| scan.highest);
        output.push_str(&format!(
            "  tile=({tx},{tz}) center=({cx},{cz}) highest_center={y:?} center_loaded={}\n",
            level.block(host, [cx, 99, cz]).is_some()
        ));
        for (label, dx, dz) in [
            ("NORTH", 15, 15),
            ("SOUTH", -15, -15),
            ("WEST", 15, -15),
            ("EAST", -15, 15),
        ] {
            let x = cx + dx;
            let z = cz + dz;
            let at = y.unwrap_or(99);
            let block = level
                .block(host, [x, at, z])
                .and_then(mod_api::__private::block_key_id);
            output.push_str(&format!(
                "  {label} ({x},{at},{z}) block={block:?} loaded={} y99={:?}\n",
                block.is_some(),
                level
                    .block(host, [x, 99, z])
                    .and_then(mod_api::__private::block_key_id)
            ));
        }
    }
    output.push_str(&format!(
        "detected room={} core={} rotation={:?}\n",
        detection.room.as_deref().unwrap_or("INCONNUE"),
        detection
            .core
            .map_or_else(|| "INCONNUE".to_owned(), |core| core.to_string()),
        detection.rotation
    ));
    if let Some(projection) = &detection.projection {
        let mut found = projection.tiles.iter().copied().collect::<Vec<_>>();
        found.sort_unstable();
        output.push_str(&format!("bfs_found_tiles={found:?}\n"));
        if let Some(room) = rooms.iter().find(|room| room.name == projection.room) {
            let alternatives = possible_missing_tiles(room, &projection.tiles);
            output.push_str(&format!(
                "bfs_missing_tile_layout_candidates={alternatives:?} (alternatives, not proven without loaded cores)\n"
            ));
        }
        output.push_str(&format!(
            "pivot={:?} source={} terracotta={:?} bounds_x=[{}..{}) bounds_z=[{}..{}) complete={} tiles={:?}\n",
            projection
                .terracotta_found
                .then_some((projection.pivot_x, projection.pivot_z)),
            if projection.pivot_from_chests { "UNIQUE_CHEST_GEOMETRY" } else if slime_clay_rotation(projection).is_some() { "SLIME_OPPOSITE_CLAY" } else if projection.terracotta_found { "BLUE_TERRACOTTA" } else { "UNKNOWN" },
            (projection.terracotta_found && !projection.pivot_from_chests).then_some(projection.terracotta),
            projection.origin_x,
            projection.origin_x + projection.width,
            projection.origin_z,
            projection.origin_z + projection.height,
            projection_complete(projection, rooms),
            projection.tiles,
        ));
        let doors = scan_doors(host, level, projection, keys);
        output.push_str(&format!(
            "doors keys_wither={} keys_blood={} detected={:?}\n",
            keys.wither, keys.blood, doors
        ));
        let mut open_junctions = 0;
        let mut tested_junctions = 0;
        for &(tile_x, tile_z) in &projection.tiles {
            for next in [
                (tile_x + 1, tile_z),
                (tile_x - 1, tile_z),
                (tile_x, tile_z + 1),
                (tile_x, tile_z - 1),
            ] {
                tested_junctions += 1;
                if junction_kind(host, level, (tile_x, tile_z), next) == Some("open") {
                    open_junctions += 1;
                }
            }
        }
        output.push_str(&format!(
            "bfs tiles={} expected_complete={} junctions_tested={} open_junctions={}\n",
            projection.tiles.len(),
            projection_complete(projection, rooms),
            tested_junctions,
            open_junctions
        ));
        {
            output.push_str(
                "bfs_frontier (core identity decides membership; junction informational only):\n",
            );
            let room = rooms.iter().find(|room| room.name == projection.room);
            for &tile in &found {
                for next in [
                    (tile.0 - 1, tile.1),
                    (tile.0 + 1, tile.1),
                    (tile.0, tile.1 - 1),
                    (tile.0, tile.1 + 1),
                ] {
                    if projection.tiles.contains(&next) {
                        continue;
                    }
                    let junction = junction_kind(host, level, tile, next);
                    let core =
                        scan_core(host, level, dungeon_center(next.0), dungeon_center(next.1));
                    let matching = room.is_some_and(|room| {
                        core.as_ref().is_some_and(|scan| {
                            room.cores
                                .iter()
                                .any(|known| *known == scan.hash || *known == scan.legacy_hash)
                        })
                    });
                    let mut candidate = projection.tiles.clone();
                    candidate.insert(next);
                    let shape_ok = room
                        .is_some_and(|room| !possible_missing_tiles(room, &candidate).is_empty());
                    let reason = if core.is_none() {
                        "CORE_UNAVAILABLE"
                    } else if !matching {
                        "CORE_NOT_CURRENT_ROOM"
                    } else if !shape_ok {
                        "SHAPE_CONFLICT"
                    } else {
                        "ELIGIBLE_CORE_MATCH"
                    };
                    output.push_str(&format!(
                        "  {tile:?}->{next:?} junction={junction:?} core={:?} matching={matching} shape_ok={shape_ok} reason={reason}\n",
                        core.map(|scan| (scan.hash, scan.legacy_hash))
                    ));
                    let mid_x = (dungeon_center(tile.0) + dungeon_center(next.0)) / 2;
                    let mid_z = (dungeon_center(tile.1) + dungeon_center(next.1)) / 2;
                    let column = (69..=73)
                        .map(|y| {
                            (
                                y,
                                level
                                    .block(host, [mid_x, y, mid_z])
                                    .and_then(mod_api::__private::block_key_id),
                            )
                        })
                        .collect::<Vec<_>>();
                    output.push_str(&format!(
                        "    junction_column=({mid_x},{mid_z}) y69..73={column:?}\n"
                    ));
                }
            }
        }
        output.push_str("first_projected_waypoints:\n");
        for point in points
            .iter()
            .filter(|point| {
                point_room_matches(point, &projection.room)
                    && matches!(point.source, PointSource::Odin | PointSource::Stella)
            })
            .take(3)
        {
            let world = projected_point(point, projection);
            output.push_str(&format!(
                "  {} local=({}, {}, {}) -> world=({:.1}, {:.1}, {:.1}) within_tiles={}\n",
                point.category,
                point.x,
                point.y,
                point.z,
                world[0],
                world[1],
                world[2],
                waypoint_in_projection(world, projection)
            ));
        }
        output.push_str("orientation_secret_samples:\n");
        for point in points
            .iter()
            .filter(|point| {
                point_room_matches(point, &projection.room)
                    && matches!(
                        point.category.as_str(),
                        "CHEST" | "ITEM" | "ESSENCE" | "BAT" | "CRYPT" | "PRINCE"
                    )
            })
            .take(2)
        {
            let world = projected_point(point, projection);
            output.push_str(&format!(
                "  relative=({}, {}, {}) -> actual=({:.3}, {:.3}, {:.3})\n",
                point.x, point.y, point.z, world[0], world[1], world[2]
            ));
        }
        if projection.terracotta_found {
            output.push_str("rotation_auto_validation (CHEST waypoints vs loaded chest blocks):\n");
            let min_tx = projection
                .tiles
                .iter()
                .map(|(x, _)| *x)
                .min()
                .unwrap_or(tile_x);
            let max_tx = projection
                .tiles
                .iter()
                .map(|(x, _)| *x)
                .max()
                .unwrap_or(tile_x);
            let min_tz = projection
                .tiles
                .iter()
                .map(|(_, z)| *z)
                .min()
                .unwrap_or(tile_z);
            let max_tz = projection
                .tiles
                .iter()
                .map(|(_, z)| *z)
                .max()
                .unwrap_or(tile_z);
            for (name, rot, ax, az) in [
                ("NW", 0, dungeon_origin(min_tx), dungeon_origin(min_tz)),
                ("NE", 1, dungeon_origin(max_tx) + 30, dungeon_origin(min_tz)),
                (
                    "SE",
                    2,
                    dungeon_origin(max_tx) + 30,
                    dungeon_origin(max_tz) + 30,
                ),
                ("SW", 3, dungeon_origin(min_tx), dungeon_origin(max_tz) + 30),
            ] {
                let mut matches = 0;
                let mut checked = 0;
                let mut unavailable = 0;
                for point in points.iter().filter(|point| {
                    point_room_matches(point, &projection.room) && point.category == "CHEST"
                }) {
                    let (x, z) = relative_to_actual(point.x as f64, point.z as f64, rot, ax, az);
                    let at = [x as i32, point.y, z as i32];
                    match level
                        .block(host, at)
                        .and_then(mod_api::__private::block_key_id)
                    {
                        Some(id) => {
                            checked += 1;
                            if matches!(id, "minecraft:chest" | "minecraft:trapped_chest") {
                                matches += 1;
                            }
                        }
                        None => unavailable += 1,
                    }
                }
                output.push_str(&format!(
                    "  {name} anchor=({ax},{az}) chest_match={matches}/{checked} unreadable={unavailable}\n"
                ));
            }
        } else {
            output.push_str("rotation_auto_validation=SKIPPED PIVOT_NOT_FOUND\n");
        }
    }
    output.push_str("entities_in snapshot (first 10):\n");
    let entity_min = [position[0] - 8.0, 0.0, position[2] - 8.0];
    let entity_max = [position[0] + 8.0, 256.0, position[2] + 8.0];
    if let Some(entities) = level.entities_in(host, entity_min, entity_max) {
        for entity in entities.into_iter().take(10) {
            let kind = entity
                .kind(host)
                .map(|kind| kind.id(host).to_owned())
                .unwrap_or_else(|| "UNKNOWN".to_owned());
            let name = entity.name(host).unwrap_or_else(|| "<none>".to_owned());
            let at = entity.position(host).unwrap_or([f64::NAN; 3]);
            output.push_str(&format!(
                "  id={} kind={} name={:?} pos=({:.3}, {:.3}, {:.3})\n",
                entity.id(),
                kind,
                name,
                at[0],
                at[1],
                at[2]
            ));
        }
    } else {
        output.push_str("  entities_in returned None\n");
    }
    output.push_str(&format!(
        "entity_outline_seen_since_last_debug={}\n",
        ENTITY_OUTLINE_SEEN.swap(false, Ordering::Relaxed)
    ));
    output.push_str("entity_outline_color_contract=Some(0xRRGGBB), no alpha byte\n");
    {
        let (starred_stands, mob_candidates, intersecting_stands, mobs) =
            scan_starred_entities(host, level, position);
        output.push_str(&format!(
            "starred_armor_stands={} mob_kind_candidates={} intersecting_armorstand_candidates={} associated_living_mobs={} associated_ids={:?}\n",
            starred_stands,
            mob_candidates,
            intersecting_stands,
            mobs.len(),
            mobs
        ));
    }
    if let Some(projection) = &detection.projection {
        let (min, max) = projection_entity_bounds(projection);
        if let Some(entities) = level.entities_in(host, min, max) {
            let local_id = host.local_player().map(|player| player.entity().id());
            let stands = entities
                .iter()
                .copied()
                .filter(|entity| {
                    entity
                        .kind(host)
                        .is_some_and(|kind| kind.id(host) == "minecraft:armor_stand")
                })
                .collect::<Vec<_>>();
            let starred_ids = stands
                .iter()
                .copied()
                .filter(|stand| {
                    stand.name(host).is_some_and(|name| name.contains('✯'))
                        && stand
                            .position(host)
                            .is_some_and(|at| entity_in_projection(at, projection))
                })
                .collect::<Vec<_>>();
            output.push_str(&format!(
                "armorstand_counts query_total={} in_tiles_starred={} scan_starred={} first_starred={:?}\n",
                stands.len(),
                starred_ids.len(),
                starred_ids.len(),
                starred_ids.iter().take(6).map(|stand| (stand.id(), stand.name(host))).collect::<Vec<_>>(),
            ));
            for stand in starred_ids.iter().take(8) {
                let Some(at) = stand.position(host) else {
                    continue;
                };
                let nearest = entities
                    .iter()
                    .copied()
                    .filter(|entity| {
                        Some(entity.id()) != local_id
                            && entity
                                .kind(host)
                                .is_some_and(|kind| dungeon_mob_kind(&kind.id(host)))
                    })
                    .filter_map(|mob| {
                        let pos = mob.position(host)?;
                        let dx = pos[0] - at[0];
                        let dy = pos[1] - at[1];
                        let dz = pos[2] - at[2];
                        Some((dx * dx + dz * dz, dy, mob.id(), mob.bounding_box(host)))
                    })
                    .min_by(|a, b| (a.0 + a.1 * a.1).total_cmp(&(b.0 + b.1 * b.1)));
                output.push_str(&format!(
                    "  starred_stand id={} at={at:?} name={:?} nearest_mob_xz2_dy_id_box={nearest:?}\n",
                    stand.id(), stand.name(host)
                ));
            }
            output
                .push_str("nearby_armorstand_codepoints_per_mob (radius=4, client entity kind):\n");
            for mob in entities.iter().copied().filter(|entity| {
                Some(entity.id()) != local_id
                    && entity
                        .kind(host)
                        .is_some_and(|kind| dungeon_mob_kind(&kind.id(host)))
            }) {
                let Some(at) = mob.position(host) else {
                    continue;
                };
                let nearby = stands
                    .iter()
                    .copied()
                    .filter_map(|stand| {
                        let location = stand.position(host)?;
                        let dx = at[0] - location[0];
                        let dy = at[1] - location[1];
                        let dz = at[2] - location[2];
                        (dx * dx + dy * dy + dz * dz < 16.0).then_some((stand, location))
                    })
                    .collect::<Vec<_>>();
                if nearby.is_empty() {
                    continue;
                }
                output.push_str(&format!(
                    "  mob id={} name={:?} at={at:?}\n",
                    mob.id(),
                    mob.name(host)
                ));
                for (stand, location) in nearby {
                    let name = stand.name(host).unwrap_or_default();
                    let codepoints = name
                        .chars()
                        .map(|ch| format!("U+{:04X}", ch as u32))
                        .collect::<Vec<_>>()
                        .join(" ");
                    output.push_str(&format!(
                        "    stand id={} at={location:?} name={name:?} codepoints={codepoints}\n",
                        stand.id()
                    ));
                }
            }
        }
        let blazes = blaze_stands(host, level, projection);
        output.push_str(&format!("blaze_render_candidates={}\n", blazes.len()));
        for (index, blaze) in blazes.into_iter().take(2).enumerate() {
            output.push_str(&format!(
                "  blaze[{}] name={:?} pos={:?}\n",
                index,
                blaze.name(host),
                blaze.position(host)
            ));
        }
    }
    output.push_str(&format!(
        "hud_score={:?} hud_secrets={:?} hud_devices={:?}\n",
        hud.score, hud.secrets, hud.devices
    ));
    output.push_str(&dungeon_score::debug());
    if let Some(room) = detection
        .room
        .as_ref()
        .and_then(|name| rooms.iter().find(|room| &room.name == name))
    {
        output.push_str(&room_verdict_line(
            host,
            room,
            detection.projection.as_ref(),
            points,
        ));
    }
    output.push_str(&take_slow_phases());
    if let Ok(path) = mod_api::ConfigPath::new("skyblock_core/room_debug.log") {
        let files = host.data_files();
        let mut previous = files.read(&path).unwrap_or_default();
        previous.extend_from_slice(output.as_bytes());
        let _ = files.write(&path, &previous);
    }
}

fn room_verdict_line(
    host: &dyn ClientHost,
    room: &RoomInfo,
    projection: Option<&RoomProjection>,
    points: &[Point],
) -> String {
    let _timer = PhaseTimer::start(7);
    let Some(level) = host.level("minecraft:overworld") else {
        return "ROOM_VERDICT reason=LEVEL_UNAVAILABLE\n".to_owned();
    };
    let has_waypoints = points
        .iter()
        .any(|point| point_room_matches(point, &room.name));
    let (found, accepted, reason) = if let Some(projection) = projection {
        let accepted = projection.terracotta_found;
        let reason = if accepted && projection.pivot_from_chests {
            "ACCEPT_UNIQUE_CHEST_GEOMETRY"
        } else if slime_clay_rotation(projection).is_some() {
            "ACCEPT_SLIME_OPPOSITE_CLAY"
        } else if accepted && projection.tiles.len() < room_tile_count(room) {
            "ACCEPT_PARTIAL_BLUE_TERRACOTTA"
        } else if accepted {
            "ACCEPT_BLUE_TERRACOTTA"
        } else if projection.tiles.len() < room_tile_count(room) {
            "REJECT_INCOMPLETE_TILES"
        } else {
            "REJECT_PROBE_MISSING_OR_UNAVAILABLE"
        };
        (projection.tiles.len(), accepted, reason)
    } else {
        (0, false, "REJECT_NO_PROJECTION")
    };
    let chest_winner = projection
        .filter(|projection| projection.terracotta_found)
        .and_then(|projection| {
            let min_tx = projection.tiles.iter().map(|(x, _)| *x).min()?;
            let max_tx = projection.tiles.iter().map(|(x, _)| *x).max()?;
            let min_tz = projection.tiles.iter().map(|(_, z)| *z).min()?;
            let max_tz = projection.tiles.iter().map(|(_, z)| *z).max()?;
            let candidates = [
                ("NW", 0, dungeon_origin(min_tx), dungeon_origin(min_tz)),
                ("NE", 1, dungeon_origin(max_tx) + 30, dungeon_origin(min_tz)),
                (
                    "SE",
                    2,
                    dungeon_origin(max_tx) + 30,
                    dungeon_origin(max_tz) + 30,
                ),
                ("SW", 3, dungeon_origin(min_tx), dungeon_origin(max_tz) + 30),
            ];
            let mut scores = Vec::new();
            for (name, rot, x, z) in candidates {
                let mut hits = 0;
                let mut checked = 0;
                for point in points.iter().filter(|point| {
                    point_room_matches(point, &room.name) && point.category == "CHEST"
                }) {
                    let (px, pz) = relative_to_actual(point.x as f64, point.z as f64, rot, x, z);
                    if let Some(block) = level
                        .block(host, [px as i32, point.y, pz as i32])
                        .and_then(mod_api::__private::block_key_id)
                    {
                        checked += 1;
                        if matches!(block, "minecraft:chest" | "minecraft:trapped_chest") {
                            hits += 1;
                        }
                    }
                }
                scores.push((name, hits, checked));
            }
            let best = scores.iter().map(|(_, hits, _)| *hits).max()?;
            (best > 0 && scores.iter().filter(|(_, hits, _)| *hits == best).count() == 1).then(
                || {
                    let (name, hits, checked) =
                        scores.iter().find(|(_, hits, _)| *hits == best).unwrap();
                    format!("{name}:{hits}/{checked}")
                },
            )
        })
        .unwrap_or_else(|| "UNAVAILABLE_OR_TIE".to_owned());
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!(
        "[unix={timestamp}] ROOM_VERDICT room={:?} tiles={found}/{} pivot={} reason={reason} waypoints={} chest_winner={chest_winner}\n",
        room.name,
        room_tile_count(room),
        if accepted { "ACCEPTED" } else { "REJECTED" },
        if has_waypoints {
            "AVAILABLE"
        } else {
            "NO_WAYPOINTS_FOR_ROOM"
        }
    )
}

fn take_slow_phases() -> String {
    let mut report = String::new();
    for (phase, name) in PHASE_NAMES.iter().enumerate() {
        let count = SLOW_COUNTS[phase].swap(0, Ordering::Relaxed);
        let max_us = SLOW_MAX_US[phase].swap(0, Ordering::Relaxed);
        if count > 0 {
            let epoch = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            report.push_str(&format!(
                "[unix={epoch}] SLOW_PHASE phase={name} count_over_4ms={count} max_ms={:.3}\n",
                max_us as f64 / 1000.0
            ));
        }
    }
    report
}
