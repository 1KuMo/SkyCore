//! Dungeon room recognition, projection, doors and waypoint geometry.

use super::*;

pub(super) fn load_rooms(host: &dyn ClientHost, aliases: &HashMap<i32, String>) -> Vec<RoomInfo> {
    let Some(value) = read_json(host, ROOMS_PATH, Some("skyblock_core/rooms.json")) else {
        return Vec::new();
    };
    let mut rooms = value
        .get("rooms")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|room| {
            let name = room.get("name")?.as_str()?.to_owned();
            let cores = room
                .get("cores")?
                .as_array()?
                .iter()
                .filter_map(|v| v.as_i64().map(|n| n as i32))
                .collect::<Vec<_>>();
            if cores.is_empty() {
                return None;
            }
            let shape = room
                .get("shape")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("1x1");
            let mut dims = shape.split('x').filter_map(|v| v.parse::<i32>().ok());
            let (width, height) = if shape == "L" {
                (64, 64)
            } else {
                (dims.next().unwrap_or(1) * 32, dims.next().unwrap_or(1) * 32)
            };
            Some(RoomInfo {
                name,
                cores,
                shape: shape.to_owned(),
                width,
                height,
            })
        })
        .collect::<Vec<_>>();
    apply_core_aliases(&mut rooms, aliases);
    rooms
}

pub(super) fn apply_core_aliases(rooms: &mut [RoomInfo], aliases: &HashMap<i32, String>) {
    for (&hash, name) in aliases {
        // Aliases are explicit, operator-validated extensions only. Never
        // replace a hash already assigned by the imported room dataset.
        if rooms.iter().any(|room| room.cores.contains(&hash)) {
            continue;
        }
        if let Some(room) = rooms.iter_mut().find(|room| &room.name == name) {
            room.cores.push(hash);
        }
    }
}

fn color(value: Option<&serde_json::Value>, fallback: u32) -> u32 {
    value
        .and_then(serde_json::Value::as_str)
        .and_then(|s| {
            u32::from_str_radix(s.trim_start_matches('#').trim_start_matches("0x"), 16).ok()
        })
        .map(|v| if v <= 0x00ff_ffff { 0xff00_0000 | v } else { v })
        .unwrap_or(fallback)
}

pub(super) fn load_points(host: &dyn ClientHost, mode: &str) -> Vec<Point> {
    let mut points = Vec::new();
    let (resource_path, data_path) = if mode == "clear" {
        (
            "skyblock_core:odin_clear_waypoints.json",
            "odin_waypoints/odin_clear_waypoints.json",
        )
    } else {
        (ODIN_PATH, "odin_waypoints/waypoints.json")
    };
    if let Some(value) = read_json(host, resource_path, Some(data_path)) {
        if let Some(rooms) = value.get("rooms").and_then(serde_json::Value::as_array) {
            for room in rooms {
                for wp in room
                    .get("waypoints")
                    .and_then(serde_json::Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let source_category = wp
                        .get("source_category")
                        .and_then(serde_json::Value::as_str);
                    let category = wp.get("category").and_then(serde_json::Value::as_str);
                    points.push(Point {
                        x: wp.get("x").and_then(serde_json::Value::as_i64).unwrap_or(0) as i32,
                        y: wp.get("y").and_then(serde_json::Value::as_i64).unwrap_or(0) as i32,
                        z: wp.get("z").and_then(serde_json::Value::as_i64).unwrap_or(0) as i32,
                        category: waypoint_category(source_category.or(category)),
                        color: color(wp.get("color"), 0xff00ffff),
                        source: PointSource::Odin,
                        room: room
                            .get("name")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        aabb: wp.get("aabb").and_then(parse_aabb),
                    });
                }
            }
        }
    }
    if mode != "clear" {
        // Skyblocker's imported secret files genuinely contain no entries for
        // some Odin room names. Stella's bundled routes provide a separate,
        // explicitly labelled source for those rooms; never overwrite existing
        // Skyblocker coordinates.
        if let Some(value) = read_json(
            host,
            "skyblock_core:stella_routes.json",
            Some("stella_routes.json"),
        ) {
            if let Some(routes) = value.get("rooms").and_then(serde_json::Value::as_array) {
                for room in routes {
                    let Some(name) = room.get("name").and_then(serde_json::Value::as_str) else {
                        continue;
                    };
                    if points
                        .iter()
                        .any(|point| room_key(&point.room) == room_key(name))
                    {
                        continue;
                    }
                    for wp in room
                        .get("groups")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten()
                        .flat_map(|group| {
                            group
                                .get("waypoints")
                                .and_then(serde_json::Value::as_array)
                                .into_iter()
                                .flatten()
                        })
                    {
                        let Some(category) = wp.get("type").and_then(serde_json::Value::as_str)
                        else {
                            continue;
                        };
                        if !matches!(
                            category,
                            "CHEST"
                                | "ITEM"
                                | "ESSENCE"
                                | "BAT"
                                | "CRYPT"
                                | "REDSTONE_KEY"
                                | "LEVER"
                        ) {
                            continue;
                        }
                        let (Some(x), Some(y), Some(z)) = (
                            wp.get("x").and_then(serde_json::Value::as_i64),
                            wp.get("y").and_then(serde_json::Value::as_i64),
                            wp.get("z").and_then(serde_json::Value::as_i64),
                        ) else {
                            continue;
                        };
                        points.push(Point {
                            x: x as i32,
                            y: y as i32,
                            z: z as i32,
                            category: category.to_owned(),
                            color: 0xff00ffff,
                            source: PointSource::Stella,
                            room: name.to_owned(),
                            aabb: None,
                        });
                    }
                }
            }
        }
    }
    let rooms = load_rooms(host, &load_config(host).core_aliases);
    let known = rooms
        .iter()
        .map(|r| room_key(&r.name))
        .collect::<HashSet<_>>();
    let loaded = points
        .iter()
        .map(|p| room_key(&p.room))
        .collect::<HashSet<_>>();
    let mut unmatched = points
        .iter()
        .map(|p| p.room.as_str())
        .filter(|name| !known.contains(&room_key(name)))
        .collect::<Vec<_>>();
    unmatched.sort_unstable();
    unmatched.dedup();
    let mut without = rooms
        .iter()
        .map(|r| r.name.as_str())
        .filter(|name| !loaded.contains(&room_key(name)))
        .collect::<Vec<_>>();
    without.sort_unstable();
    eprintln!(
        "skyblock_core: waypoint table: {} rooms, {} points; unmatched waypoint keys={unmatched:?}; rooms without points={without:?}",
        loaded.len(),
        points.len()
    );
    points
}

fn room_key_chars(name: &str) -> impl Iterator<Item = char> + '_ {
    name.chars()
        .filter(|ch| !matches!(ch, ' ' | '-' | '_'))
        .flat_map(char::to_lowercase)
}

pub(super) fn room_key(name: &str) -> String {
    room_key_chars(name).collect()
}

pub(super) fn point_room_matches(point: &Point, room: &str) -> bool {
    point.room == room || room_key_chars(&point.room).eq(room_key_chars(room))
}

fn waypoint_category(raw: Option<&str>) -> String {
    match raw.unwrap_or("").to_ascii_lowercase().as_str() {
        "chest" => "CHEST".to_owned(),
        "item" => "ITEM".to_owned(),
        "wither" | "essence" => "ESSENCE".to_owned(),
        "bat" => "BAT".to_owned(),
        "crypt" => "CRYPT".to_owned(),
        "prince" => "PRINCE".to_owned(),
        "key" | "redstone_key" => "REDSTONE_KEY".to_owned(),
        "etherwarp" => "ETHERWARP".to_owned(),
        other => other.to_ascii_uppercase(),
    }
}

pub(super) fn waypoint_key(point: &Point) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        point.room, point.x, point.y, point.z, point.category
    )
}

pub(super) fn hide_secret_near(
    points: &[Point],
    projection: &RoomProjection,
    hidden: &mut HashSet<String>,
    position: [f64; 3],
    category: &str,
) {
    let radius_squared = 3.5 * 3.5;
    if let Some(point) = points
        .iter()
        .filter(|point| point_room_matches(point, &projection.room) && point.category == category)
        .filter_map(|point| {
            let at = projected_point(point, projection);
            if !point_in_room_bounds(at, projection) {
                return None;
            }
            let distance = (at[0] - position[0]).powi(2)
                + (at[1] - position[1]).powi(2)
                + (at[2] - position[2]).powi(2);
            (distance <= radius_squared).then_some((distance, point))
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, point)| point)
    {
        hidden.insert(waypoint_key(point));
    }
}

pub(super) fn hide_chest_or_essence_near(
    points: &[Point],
    projection: &RoomProjection,
    hidden: &mut HashSet<String>,
    position: [f64; 3],
    radius: f64,
) {
    let radius_squared = radius * radius;
    if let Some(point) = points
        .iter()
        .filter(|point| {
            point_room_matches(point, &projection.room)
                && matches!(point.category.as_str(), "CHEST" | "ESSENCE")
        })
        .filter_map(|point| {
            let at = projected_point(point, projection);
            if !point_in_room_bounds(at, projection) {
                return None;
            }
            let distance = (at[0] - position[0]).powi(2)
                + (at[1] - position[1]).powi(2)
                + (at[2] - position[2]).powi(2);
            (distance <= radius_squared).then_some((distance, point))
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, point)| point)
    {
        hidden.insert(waypoint_key(point));
    }
}

pub(super) fn entity_in_projection(position: [f64; 3], projection: &RoomProjection) -> bool {
    projection.tiles.iter().any(|(room_x, room_z)| {
        position[0] >= dungeon_origin(*room_x) as f64
            && position[0] < dungeon_origin(*room_x) as f64 + 32.0
            && position[2] >= dungeon_origin(*room_z) as f64
            && position[2] < dungeon_origin(*room_z) as f64 + 32.0
    })
}

pub(super) fn projection_entity_bounds(projection: &RoomProjection) -> ([f64; 3], [f64; 3]) {
    let min_x = projection.tiles.iter().map(|(x, _)| *x).min().unwrap_or(0);
    let max_x = projection.tiles.iter().map(|(x, _)| *x).max().unwrap_or(0);
    let min_z = projection.tiles.iter().map(|(_, z)| *z).min().unwrap_or(0);
    let max_z = projection.tiles.iter().map(|(_, z)| *z).max().unwrap_or(0);
    (
        [
            dungeon_origin(min_x) as f64,
            0.0,
            dungeon_origin(min_z) as f64,
        ],
        [
            dungeon_origin(max_x) as f64 + 32.0,
            256.0,
            dungeon_origin(max_z) as f64 + 32.0,
        ],
    )
}

pub(super) fn refresh_projection_terracotta(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    projection: &mut RoomProjection,
    rooms: &[RoomInfo],
    points: &[Point],
) {
    let Some(room) = rooms.iter().find(|room| room.name == projection.room) else {
        return;
    };
    if let Some((_, terracotta)) = room_clay_probe(host, level, &projection.tiles, room) {
        projection.terracotta = terracotta;
        projection.terracotta_found = true;
        projection.pivot_from_chests = false;
        projection.rotation = physical_corner(projection, terracotta);
        set_physical_corner(projection);
    } else if let Some((rotation, ox, oz, width, height)) =
        verified_chest_pivot(host, level, room, &projection.tiles, points)
    {
        projection.origin_x = ox;
        projection.origin_z = oz;
        projection.width = width;
        projection.height = height;
        projection.rotation = rotation;
        projection.terracotta_found = true;
        projection.pivot_from_chests = true;
        set_physical_corner(projection);
    }
}

// Slime's waypoint origin is opposite the blue clay. A loaded chest proved
// this in the NE-clay layout; the same layout can have no matching chest.
pub(super) fn slime_clay_rotation(projection: &RoomProjection) -> Option<u8> {
    (projection.room == "Slime" && projection.tiles.len() == 3 && projection.terracotta_found)
        .then(|| (physical_corner(projection, projection.terracotta) + 2) % 4)
}

pub(super) fn refresh_slime_pivot(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    projection: &mut RoomProjection,
    rooms: &[RoomInfo],
    points: &[Point],
) {
    if projection.room != "Slime" {
        return;
    }
    let Some(room) = rooms.iter().find(|room| room.name == projection.room) else {
        return;
    };
    if let Some((rotation, ox, oz, width, height)) =
        verified_chest_pivot(host, level, room, &projection.tiles, points)
    {
        projection.origin_x = ox;
        projection.origin_z = oz;
        projection.width = width;
        projection.height = height;
        projection.rotation = rotation;
        projection.terracotta_found = true;
        projection.pivot_from_chests = true;
        set_physical_corner(projection);
    } else if !projection.pivot_from_chests
        && let Some(rotation) = slime_clay_rotation(projection)
    {
        projection.rotation = rotation;
        set_physical_corner(projection);
    }
}

// The clay determines which physical corner to choose. The Skyblocker
// waypoint anchor is that room corner, never the clay block itself.
pub(super) fn physical_corner(room: &RoomProjection, clay: [i32; 3]) -> u8 {
    let min_x = room.origin_x;
    let max_x = room.origin_x + room.width - 2;
    let min_z = room.origin_z;
    let max_z = room.origin_z + room.height - 2;
    let east = (clay[0] - max_x).abs() < (clay[0] - min_x).abs();
    let south = (clay[2] - max_z).abs() < (clay[2] - min_z).abs();
    match (east, south) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }
}

pub(super) fn set_physical_corner(room: &mut RoomProjection) {
    let (x, z) = match room.rotation {
        0 => (room.origin_x, room.origin_z),
        1 => (room.origin_x + room.width - 2, room.origin_z),
        2 => (
            room.origin_x + room.width - 2,
            room.origin_z + room.height - 2,
        ),
        3 => (room.origin_x, room.origin_z + room.height - 2),
        _ => unreachable!(),
    };
    room.pivot_x = x;
    room.pivot_z = z;
}

pub(super) fn junction_kind(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    a: (i32, i32),
    b: (i32, i32),
) -> Option<&'static str> {
    let x = (dungeon_center(a.0) + dungeon_center(b.0)) / 2;
    let z = (dungeon_center(a.1) + dungeon_center(b.1)) / 2;
    let mut air = [false; 5];
    for y in 69..=73 {
        let block = level
            .block(host, [x, y, z])
            .and_then(mod_api::__private::block_key_id)?;
        match block {
            "minecraft:coal_block" => return Some("wither"),
            "minecraft:red_terracotta" => return Some("blood"),
            "minecraft:air" | "minecraft:cave_air" => air[(y - 69) as usize] = true,
            _ => {}
        }
    }
    air.windows(2)
        .any(|window| window[0] && window[1])
        .then_some("open")
}

pub(super) fn door_passable(opening: [bool; 3]) -> bool {
    opening.windows(2).any(|pair| pair[0] && pair[1])
}

pub(super) fn scan_doors(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    room: &RoomProjection,
    keys: &DungeonKeys,
) -> HashMap<[i32; 3], &'static str> {
    scan_door_tiles(host, level, room.tiles.iter().copied(), keys)
}

pub(super) fn scan_door_tiles(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    tiles: impl IntoIterator<Item = (i32, i32)>,
    keys: &DungeonKeys,
) -> HashMap<[i32; 3], &'static str> {
    let mut doors = HashMap::new();
    for (x, z) in room_door_columns(tiles) {
        let mut kind = None;
        let mut opening = [false; 3];
        for y in 69..=73 {
            let id = level
                .block(host, [x, y, z])
                .and_then(mod_api::__private::block_key_id);
            if (70..=72).contains(&y) {
                opening[(y - 70) as usize] = matches!(
                    id,
                    Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
                );
            }
            if id == Some("minecraft:coal_block") {
                kind = Some("wither");
            } else if matches!(
                id,
                Some(
                    "minecraft:red_terracotta"
                        | "minecraft:red_stained_hardened_clay"
                        | "minecraft:stained_hardened_clay"
                )
            ) {
                kind = Some("blood");
            }
        }
        // The door's descending animation can leave its upper coal/red
        // blocks visible. Two open eye-level blocks prove a visible
        // passage; bats involved in the animation do not.
        if door_passable(opening) {
            kind = None;
        }
        if let Some(kind) = kind {
            let state = match (kind, keys.wither, keys.blood) {
                ("wither", true, _) => "wither_ready",
                ("blood", _, true) => "blood_ready",
                ("wither", _, _) => "wither_locked",
                ("blood", _, _) => "blood_locked",
                _ => unreachable!(),
            };
            // One column is enough: render the whole five-block-high door
            // rather than five overlapping boxes.
            doors.insert([x, 69, z], state);
        }
    }
    doors
}

pub(super) fn room_door_columns(
    tiles: impl IntoIterator<Item = (i32, i32)>,
) -> HashSet<(i32, i32)> {
    let tiles: HashSet<_> = tiles.into_iter().collect();
    tiles
        .iter()
        .flat_map(|&(x, z)| {
            [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
                .into_iter()
                .filter(|next| !tiles.contains(next))
                .map(move |next| {
                    (
                        (dungeon_center(x) + dungeon_center(next.0)) / 2,
                        (dungeon_center(z) + dungeon_center(next.1)) / 2,
                    )
                })
        })
        .collect()
}

pub(super) fn door_color(state: &str) -> u32 {
    match state {
        "wither_ready" | "blood_ready" => 0xff00ff00,
        _ => 0xffff0000,
    }
}

pub(super) fn door_bounds([x, y, z]: [i32; 3]) -> ([f64; 3], [f64; 3]) {
    // Stella's door outline is 3 blocks across and 4 blocks tall.
    (
        [(x - 1) as f64, y as f64, (z - 1) as f64],
        [(x + 2) as f64, (y + 4) as f64, (z + 2) as f64],
    )
}

pub(super) fn fairy_entry_door(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    current: (i32, i32),
    tiles: impl IntoIterator<Item = (i32, i32)>,
    rooms: &[RoomInfo],
    doors: &HashMap<[i32; 3], &'static str>,
) -> Option<[i32; 3]> {
    let fairy = rooms.iter().find(|room| room.name == "Fairy")?;
    let is_fairy = |(x, z)| {
        scan_core(host, level, dungeon_center(x), dungeon_center(z)).is_some_and(|scan| {
            fairy.cores.contains(&scan.hash) || fairy.cores.contains(&scan.legacy_hash)
        })
    };
    if is_fairy(current) {
        return None;
    }
    let is_air = |at| {
        level
            .block(host, at)
            .and_then(mod_api::__private::block_key_id)
            .is_some_and(|id| {
                matches!(
                    id,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                )
            })
    };
    for (tile_x, tile_z) in tiles {
        for next in [
            (tile_x + 1, tile_z),
            (tile_x - 1, tile_z),
            (tile_x, tile_z + 1),
            (tile_x, tile_z - 1),
        ] {
            let door = [
                (dungeon_center(tile_x) + dungeon_center(next.0)) / 2,
                69,
                (dungeon_center(tile_z) + dungeon_center(next.1)) / 2,
            ];
            let [x, y, z] = door;
            // The Fairy connection can be a regular, already-open passage.
            if !doors.contains_key(&door)
                && !(is_air([x, y + 1, z])
                    && is_air([x, y + 2, z])
                    && level.block(host, [x, y - 1, z]).is_some()
                    && !is_air([x, y - 1, z]))
            {
                continue;
            }
            if is_fairy(next) {
                return Some(door);
            }
        }
    }
    None
}

pub(super) fn refresh_projection_tiles(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    projection: &mut RoomProjection,
    rooms: &[RoomInfo],
) {
    let _timer = PhaseTimer::start(2);
    let Some(room) = rooms.iter().find(|room| room.name == projection.room) else {
        return;
    };
    let expected = room_tile_count(room);
    if projection.tiles.len() >= expected {
        return;
    }
    let previous_count = projection.tiles.len();
    let mut frontier: Vec<_> = projection.tiles.iter().copied().collect();
    frontier.sort_unstable();
    let mut added = 0;
    'budget: while let Some((tile_x, tile_z)) = frontier.pop() {
        if projection.tiles.len() >= expected {
            break;
        }
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let tile = (tile_x + dx, tile_z + dz);
            if projection.tiles.contains(&tile) {
                continue;
            }
            // Odin WorldScan groups tiles by RoomData resolved from their
            // cores; an air junction is not proof of room membership.
            if scan_core(host, level, dungeon_center(tile.0), dungeon_center(tile.1))
                .is_some_and(|scan| room_tile_matches(room, scan.hash, scan.legacy_hash))
            {
                let mut candidate = projection.tiles.clone();
                candidate.insert(tile);
                if possible_missing_tiles(room, &candidate).is_empty() {
                    continue;
                }
                projection.tiles.insert(tile);
                frontier.push(tile);
                added += 1;
                // Bound expensive core scans on room entry; continue next
                // refresh tick if more loaded segments exist.
                if added >= 2 {
                    break 'budget;
                }
            }
        }
    }
    let min_x = projection.tiles.iter().map(|(x, _)| *x).min().unwrap_or(0);
    let max_x = projection.tiles.iter().map(|(x, _)| *x).max().unwrap_or(0);
    let min_z = projection.tiles.iter().map(|(_, z)| *z).min().unwrap_or(0);
    let max_z = projection.tiles.iter().map(|(_, z)| *z).max().unwrap_or(0);
    if projection.tiles.len() != previous_count || !projection.pivot_from_chests {
        projection.origin_x = dungeon_origin(min_x);
        projection.origin_z = dungeon_origin(min_z);
        projection.width = (max_x - min_x + 1) * 32;
        projection.height = (max_z - min_z + 1) * 32;
    }
    if expected > 1 && projection.tiles.len() != previous_count {
        // The layout changed; recompute Odin's geometry from the full tile set.
        projection.terracotta_found = false;
        projection.pivot_from_chests = false;
    }
}

pub(super) fn room_tile_matches(room: &RoomInfo, hash: i32, legacy_hash: i32) -> bool {
    room.cores
        .iter()
        .any(|known| *known == hash || *known == legacy_hash)
}

// Without Odin's map pixels an incomplete shape can have several placements.
// Return every placement consistent with the currently scanned tile set.
pub(super) fn possible_missing_tiles(
    room: &RoomInfo,
    found: &HashSet<(i32, i32)>,
) -> Vec<Vec<(i32, i32)>> {
    let Some(&(min_x, _)) = found.iter().min_by_key(|(x, _)| *x) else {
        return Vec::new();
    };
    let min_z = found.iter().map(|(_, z)| *z).min().unwrap();
    let length = room_tile_count(room) as i32;
    let patterns = match room.shape.as_str() {
        "L" => (0..2)
            .flat_map(|x| (0..2).map(move |z| (x, z)))
            .collect::<Vec<_>>(),
        "2x2" => vec![(0, 0), (0, 1), (1, 0), (1, 1)],
        _ => Vec::new(),
    };
    let shapes = if room.shape == "L" {
        patterns
            .iter()
            .map(|&omit| {
                patterns
                    .iter()
                    .copied()
                    .filter(|&tile| tile != omit)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    } else if room.shape == "2x2" {
        vec![patterns]
    } else if length >= 1 && length <= 4 {
        vec![
            (0..length).map(|offset| (offset, 0)).collect(),
            (0..length).map(|offset| (0, offset)).collect(),
        ]
    } else {
        return Vec::new();
    };
    let mut alternatives = Vec::new();
    for pattern in shapes {
        for x in (min_x - length + 1)..=min_x {
            for z in (min_z - length + 1)..=min_z {
                let tiles = pattern
                    .iter()
                    .map(|(dx, dz)| (x + dx, z + dz))
                    .collect::<HashSet<_>>();
                if found.is_subset(&tiles) {
                    let mut missing = tiles.difference(found).copied().collect::<Vec<_>>();
                    missing.sort_unstable();
                    if !alternatives.contains(&missing) {
                        alternatives.push(missing);
                    }
                }
            }
        }
    }
    alternatives.sort();
    alternatives
}

pub(super) fn room_tile_count(room: &RoomInfo) -> usize {
    if room.shape == "L" {
        3
    } else {
        (room.width / 32 * room.height / 32) as usize
    }
}

// On Horizon's client `host.living` only resolves the local player (API 382).

pub(super) fn projection_complete(projection: &RoomProjection, rooms: &[RoomInfo]) -> bool {
    projection.terracotta_found
        && rooms
            .iter()
            .find(|room| room.name == projection.room)
            .is_some_and(|room| {
                projection.tiles.len() >= room_tile_count(room)
                    || (room.name != "Slime"
                        && room_tile_count(room) > 1
                        && !projection.tiles.is_empty())
            })
}

pub(super) fn needs_tile_refresh(projection: &RoomProjection, rooms: &[RoomInfo]) -> bool {
    rooms
        .iter()
        .find(|room| room.name == projection.room)
        .is_some_and(|room| {
            !projection.terracotta_found
                || projection.tiles.len() < room_tile_count(room)
                // Slime keeps a clay fallback until a chest proves its facing;
                // retry at the refresh interval so the verified pivot wins as
                // soon as the chest is loaded.
                || (room.name == "Slime" && !projection.pivot_from_chests)
        })
}

fn active_points(points: &[Point], categories: &[String], zone: &str) -> usize {
    points
        .iter()
        .filter(|point| {
            categories
                .iter()
                .any(|category| category == &point.category)
                && point_is_in_zone(point.source, zone)
        })
        .count()
}

pub(super) fn java_hash(text: &str) -> i32 {
    text.bytes().fold(0_i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as i32)
    })
}

pub(super) fn room_signature_hash(signature: &str) -> i32 {
    // Ice Fill may have an invisible barrier above its ice. Only accept this
    // normalization when it yields a known Ice Fill core; other rooms keep
    // their original signature.
    if signature.contains("Block{minecraft:barrier}") {
        let normalized = signature.replace("Block{minecraft:barrier}", "Block{minecraft:air}");
        let hash = java_hash(&normalized);
        if matches!(hash, -1871216735 | 72131612 | -1404774853) {
            return hash;
        }
    }
    java_hash(signature)
}

#[derive(Clone, Debug)]
pub(super) struct CoreScan {
    pub(super) hash: i32,
    pub(super) legacy_hash: i32,
    pub(super) highest: i32,
    pub(super) non_air: Vec<(i32, String)>,
    pub(super) raw_hash_string: String,
}

fn block_state_text(serialized: &str) -> String {
    if let Some((block, properties)) = serialized.split_once('[') {
        format!("Block{{{block}}}[{properties}")
    } else {
        format!("Block{{{serialized}}}")
    }
}

pub(super) fn scan_core(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    x: i32,
    z: i32,
) -> Option<CoreScan> {
    let _timer = PhaseTimer::start(0);
    let mut started = false;
    let mut highest = 0;
    let mut bedrock_run = 0;
    let mut signature = String::new();
    let mut non_air = Vec::new();
    for y in (11..=140).rev() {
        let pos = [x, y, z];
        let id = level
            .block(host, pos)
            .and_then(mod_api::__private::block_key_id)?;
        let air = id == "minecraft:air";
        let read_state = || host.block_state_string(level.block_state(host, pos)?);
        let mut serialized = None;
        if !air && non_air.len() < 15 {
            let state = read_state()?;
            non_air.push((y, block_state_text(&state)));
            serialized = Some(state);
        }
        let ignored = air || id == "minecraft:gold_block";
        if !started {
            if !ignored {
                started = true;
                highest = y;
            } else {
                signature.push('0');
            }
        }
        if !started {
            continue;
        }
        if air && bedrock_run >= 2 && (11..69).contains(&y) {
            signature.extend(std::iter::repeat_n('0', (y - 11) as usize));
            break;
        }
        if id == "minecraft:bedrock" {
            bedrock_run += 1;
        } else {
            bedrock_run = 0;
        }
        if !matches!(
            id,
            "minecraft:oak_planks" | "minecraft:chest" | "minecraft:trapped_chest"
        ) {
            let serialized = serialized.or_else(read_state)?;
            let block = serialized
                .split_once('[')
                .map_or(serialized.as_str(), |(name, _)| name);
            signature.push_str("Block{");
            signature.push_str(block);
            signature.push('}');
        }
    }
    let hash = room_signature_hash(&signature);
    let legacy_hash = if signature.contains("minecraft:short_grass") {
        room_signature_hash(&signature.replace("minecraft:short_grass", "minecraft:grass"))
    } else {
        hash
    };
    Some(CoreScan {
        hash,
        legacy_hash,
        highest,
        non_air,
        raw_hash_string: signature,
    })
}

fn room_core(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    x: i32,
    z: i32,
) -> Option<(i32, i32)> {
    scan_core(host, level, x, z).map(|scan| (scan.hash, scan.highest))
}

pub(super) fn dungeon_tile(value: f64) -> i32 {
    ((value + 200.0).floor() as i32).div_euclid(32)
}

pub(super) fn dungeon_center(tile: i32) -> i32 {
    dungeon_origin(tile) + 15
}

pub(super) fn dungeon_origin(tile: i32) -> i32 {
    -200 + tile * 32
}

fn rotation_probe_detail(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    center_x: i32,
    center_z: i32,
) -> Option<(u8, [i32; 3])> {
    let _timer = PhaseTimer::start(1);
    // Odin WorldScan passes the highest non-air, non-gold block of the
    // *center* column to DungeonRoom.clayProbePos for all four candidates.
    let height = scan_core(host, level, center_x, center_z)?.highest;
    if height == 0 {
        return None;
    }
    [
        // Odin RoomRotation: NORTH, SOUTH, WEST, EAST.
        (0_u8, 15, 15),
        (1_u8, -15, -15),
        (2_u8, 15, -15),
        (3_u8, -15, 15),
    ]
    .into_iter()
    .find_map(|(rotation, dx, dz)| {
        let x = center_x + dx;
        let z = center_z + dz;
        (level
            .block(host, [x, height, z])
            .and_then(mod_api::__private::block_key_id)
            == Some("minecraft:blue_terracotta"))
        .then_some((rotation, [x, height, z]))
    })
}

fn rotation_probe_tiles(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    tiles: &HashSet<(i32, i32)>,
    shape: &str,
) -> Option<(u8, [i32; 3])> {
    let _timer = PhaseTimer::start(1);
    if tiles.len() == 1 {
        let &(tx, tz) = tiles.iter().next()?;
        return rotation_probe_detail(host, level, dungeon_center(tx), dungeon_center(tz));
    }
    let ordered = odin_clay_candidates(tiles, shape)?;
    for (rotation, tile, x, z) in ordered {
        // Odin's highestBlock comes from its room core at the first tile;
        // use the top-left core so all geometry candidates share one Y.
        let height =
            scan_core(host, level, dungeon_center(tile.0), dungeon_center(tile.1))?.highest;
        if height > 0
            && level
                .block(host, [x, height, z])
                .and_then(mod_api::__private::block_key_id)
                == Some("minecraft:blue_terracotta")
        {
            return Some((rotation, [x, height, z]));
        }
    }
    None
}

pub(super) fn room_clay_probe(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    tiles: &HashSet<(i32, i32)>,
    room: &RoomInfo,
) -> Option<(u8, [i32; 3])> {
    let _timer = PhaseTimer::start(1);
    if tiles.len() >= room_tile_count(room) {
        return rotation_probe_tiles(host, level, tiles, &room.shape);
    }
    if tiles.len() == 1 {
        let &(x, z) = tiles.iter().next()?;
        return rotation_probe_detail(host, level, dungeon_center(x), dungeon_center(z));
    }
    // Odin's shape geometry can already be decisive for a partial straight
    // room (for example WEST on a vertical column).
    if let Some(probe) = rotation_probe_tiles(host, level, tiles, &room.shape) {
        return Some(probe);
    }
    // Provisional orientation: a real blue block in a known tile only.
    // Recomputed from Odin's shape geometry once all segments are known.
    let mut known = tiles.iter().copied().collect::<Vec<_>>();
    known.sort_unstable();
    known
        .into_iter()
        .find_map(|(x, z)| rotation_probe_detail(host, level, dungeon_center(x), dungeon_center(z)))
}

// A 2x2 square (and many partial L shapes) has no intrinsic facing. Use
// existing room-relative chest coordinates as a read-only orientation
// fingerprint only when one complete shape/rotation wins uniquely. Do not
// guess from door positions: an open door does not encode the secret origin.
fn verified_chest_pivot(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    room: &RoomInfo,
    known: &HashSet<(i32, i32)>,
    points: &[Point],
) -> Option<(u8, i32, i32, i32, i32)> {
    chest_pivot_from_blocks(room, known, points, |at| {
        level
            .block(host, at)
            .and_then(mod_api::__private::block_key_id)
            .map(|id| matches!(id, "minecraft:chest" | "minecraft:trapped_chest"))
    })
}
pub(super) fn chest_pivot_from_blocks(
    room: &RoomInfo,
    known: &HashSet<(i32, i32)>,
    points: &[Point],
    mut loaded_chest: impl FnMut([i32; 3]) -> Option<bool>,
) -> Option<(u8, i32, i32, i32, i32)> {
    let chests = points
        .iter()
        .filter(|p| point_room_matches(p, &room.name) && p.category == "CHEST")
        .take(6)
        .collect::<Vec<_>>();
    if chests.is_empty() {
        return None;
    }
    let placements = possible_missing_tiles(room, known);
    if placements.len() > 4 {
        return None; // Wait for additional cores instead of a large main-thread scan.
    }
    let mut scores = HashMap::<(u8, i32, i32, i32, i32), (usize, usize)>::new();
    for missing in placements {
        let all = known.iter().copied().chain(missing).collect::<Vec<_>>();
        let (min_x, max_x) = (
            all.iter().map(|t| t.0).min()?,
            all.iter().map(|t| t.0).max()?,
        );
        let (min_z, max_z) = (
            all.iter().map(|t| t.1).min()?,
            all.iter().map(|t| t.1).max()?,
        );
        let ox = dungeon_origin(min_x);
        let oz = dungeon_origin(min_z);
        let width = (max_x - min_x + 1) * 32;
        let height = (max_z - min_z + 1) * 32;
        for rotation in 0..4 {
            let (px, pz) = match rotation {
                0 => (ox, oz),
                1 => (ox + width - 2, oz),
                2 => (ox + width - 2, oz + height - 2),
                _ => (ox, oz + height - 2),
            };
            let (mut hits, mut checked) = (0, 0);
            for chest in &chests {
                let (x, z) = relative_to_actual(chest.x as f64, chest.z as f64, rotation, px, pz);
                let (x, z) = (x as i32, z as i32);
                if let Some(chest) = loaded_chest([x, chest.y, z]) {
                    checked += 1;
                    if chest {
                        hits += 1;
                    }
                }
            }
            scores.insert((rotation, ox, oz, width, height), (hits, checked));
        }
    }
    let best = scores.values().map(|(hits, _)| *hits).max()?;
    if best == 0
        || scores.values().filter(|(hits, _)| *hits == best).count() != 1
        || scores.values().any(|(_, checked)| *checked == 0)
    {
        return None;
    }
    scores
        .into_iter()
        .find(|(_, (hits, _))| *hits == best)
        .map(|((rot, ox, oz, width, height), _)| (rot, ox, oz, width, height))
}

// Odin IVec2.getSortKey is x*1000+z; for dungeon tile ranges sorting by
// (x,z) is equivalent. Enum ordinals: NORTH=0 SOUTH=1 WEST=2 EAST=3.
pub(super) fn odin_clay_candidates(
    tiles: &HashSet<(i32, i32)>,
    shape: &str,
) -> Option<Vec<(u8, (i32, i32), i32, i32)>> {
    let top_left = *tiles.iter().min_by_key(|&&(x, z)| x * 1000 + z)?;
    let bottom_right = *tiles.iter().max_by_key(|&&(x, z)| x * 1000 + z)?;
    let (tl_x, tl_z) = (dungeon_center(top_left.0), dungeon_center(top_left.1));
    let (br_x, br_z) = (
        dungeon_center(bottom_right.0),
        dungeon_center(bottom_right.1),
    );
    if tiles.len() == 1 {
        return Some(
            [(0, 15, 15), (1, -15, -15), (2, 15, -15), (3, -15, 15)]
                .into_iter()
                .map(|(rot, dx, dz)| (rot, top_left, tl_x + dx, tl_z + dz))
                .collect(),
        );
    }
    if shape == "L" {
        let other = *tiles
            .iter()
            .find(|&&tile| tile != top_left && tile != bottom_right)?;
        let ot_x = dungeon_center(other.0);
        let rotation = if top_left.0 == bottom_right.0 {
            3 // EAST
        } else if top_left.1 == bottom_right.1 {
            2 // WEST
        } else if other.0 == top_left.0 {
            1 // SOUTH
        } else {
            0 // NORTH
        };
        let (x, z) = match rotation {
            3 => (ot_x - 15, tl_z + 15), // EAST
            2 => (br_x + 15, br_z - 15), // WEST
            1 => (tl_x - 15, tl_z - 15), // SOUTH
            _ => (br_x + 15, br_z + 15), // NORTH
        };
        Some(vec![(rotation, top_left, x, z)])
    } else {
        let rotation = if top_left.0 == bottom_right.0 {
            2 // WEST
        } else {
            1 // SOUTH
        };
        let x = tl_x + if rotation == 2 { 15 } else { -15 };
        Some(vec![(rotation, top_left, x, tl_z - 15)])
    }
}

pub(super) fn detect_projection(
    host: &dyn ClientHost,
    position: [f64; 3],
    rooms: &[RoomInfo],
    points: &[Point],
) -> RoomDetection {
    let _timer = PhaseTimer::start(3);
    let Some(level) = host.level("minecraft:overworld") else {
        return RoomDetection::default();
    };
    let tile_x = dungeon_tile(position[0]);
    let tile_z = dungeon_tile(position[2]);
    let center_x = dungeon_center(tile_x);
    let center_z = dungeon_center(tile_z);
    let Some(scan) = scan_core(host, level, center_x, center_z) else {
        return RoomDetection::default();
    };
    let core = scan.hash;
    let mut room = rooms
        .iter()
        .find(|room| room_tile_matches(room, scan.hash, scan.legacy_hash));
    if room.is_none() {
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let neighbor_x = dungeon_center(tile_x + dx);
            let neighbor_z = dungeon_center(tile_z + dz);
            let Some(neighbor) = scan_core(host, level, neighbor_x, neighbor_z) else {
                continue;
            };
            if let Some(found) = rooms
                .iter()
                .find(|candidate| room_tile_matches(candidate, neighbor.hash, neighbor.legacy_hash))
            {
                room = Some(found);
                break;
            }
        }
    }
    let Some(room) = room else {
        return RoomDetection {
            core: Some(core),
            ..RoomDetection::default()
        };
    };
    let mut tiles = HashSet::new();
    let matching = |x: i32, z: i32| {
        scan_core(host, level, dungeon_center(x), dungeon_center(z))
            .is_some_and(|cell| room_tile_matches(room, cell.hash, cell.legacy_hash))
    };
    if matching(tile_x, tile_z) {
        tiles.insert((tile_x, tile_z));
    } else {
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            if matching(tile_x + dx, tile_z + dz) {
                tiles.insert((tile_x + dx, tile_z + dz));
                break;
            }
        }
    }
    if tiles.is_empty() {
        return RoomDetection {
            room: Some(room.name.clone()),
            core: Some(core),
            ..RoomDetection::default()
        };
    }
    let mut initial = RoomProjection {
        room: room.name.clone(),
        origin_x: dungeon_origin(tile_x),
        origin_z: dungeon_origin(tile_z),
        rotation: 0,
        width: 32,
        height: 32,
        pivot_x: 0,
        pivot_z: 0,
        terracotta: [0; 3],
        terracotta_found: false,
        pivot_from_chests: false,
        tiles,
    };
    refresh_projection_tiles(host, level, &mut initial, rooms);
    let tiles = initial.tiles;
    let min_tile_x = tiles.iter().map(|(x, _)| *x).min().unwrap_or(tile_x);
    let min_tile_z = tiles.iter().map(|(_, z)| *z).min().unwrap_or(tile_z);
    let max_tile_x = tiles.iter().map(|(x, _)| *x).max().unwrap_or(tile_x);
    let max_tile_z = tiles.iter().map(|(_, z)| *z).max().unwrap_or(tile_z);

    let probe = room_clay_probe(host, level, &tiles, room);
    let terracotta = probe.map(|(_, clay)| clay).unwrap_or([0; 3]);
    let mut projection = RoomProjection {
        room: room.name.clone(),
        origin_x: dungeon_origin(min_tile_x),
        origin_z: dungeon_origin(min_tile_z),
        rotation: 0,
        width: (max_tile_x - min_tile_x + 1) * 32,
        height: (max_tile_z - min_tile_z + 1) * 32,
        pivot_x: 0,
        pivot_z: 0,
        terracotta,
        terracotta_found: probe.is_some(),
        pivot_from_chests: false,
        tiles,
    };
    if projection.terracotta_found {
        projection.rotation = physical_corner(&projection, terracotta);
        set_physical_corner(&mut projection);
    } else {
        refresh_projection_terracotta(host, level, &mut projection, rooms, points);
    }
    refresh_slime_pivot(host, level, &mut projection, rooms, points);
    RoomDetection {
        room: Some(room.name.clone()),
        core: Some(core),
        rotation: projection.terracotta_found.then_some(projection.rotation),
        projection: Some(projection),
    }
}

pub(super) fn projected_point(point: &Point, projection: &RoomProjection) -> [f64; 3] {
    let (x, z) = project_room_coords(point.x as f64, point.z as f64, projection);
    [x + 0.5, point.y as f64 + 0.5, z + 0.5]
}

pub(super) fn point_in_room_bounds(at: [f64; 3], room: &RoomProjection) -> bool {
    room.terracotta_found
        && at.iter().all(|coordinate| coordinate.is_finite())
        && (room.origin_x as f64..(room.origin_x + room.width) as f64).contains(&at[0])
        && (room.origin_z as f64..(room.origin_z + room.height) as f64).contains(&at[2])
}

pub(super) fn waypoint_in_projection(at: [f64; 3], room: &RoomProjection) -> bool {
    point_in_room_bounds(at, room) && entity_in_projection(at, room)
}

// Skyblocker DungeonMapUtils.relativeToActual anchors room-local points
// at getPhysicalCornerPos, never at Odin's blue clay.
pub(super) fn project_room_coords(x: f64, z: f64, room: &RoomProjection) -> (f64, f64) {
    if !room.terracotta_found {
        // Never leak invalid coordinates into debug data or renderer buffers.
        return (room.origin_x as f64 + x, room.origin_z as f64 + z);
    }
    relative_to_actual(x, z, room.rotation, room.pivot_x, room.pivot_z)
}

pub(super) fn relative_to_actual(
    x: f64,
    z: f64,
    rotation: u8,
    pivot_x: i32,
    pivot_z: i32,
) -> (f64, f64) {
    // Skyblocker DungeonMapUtils.relativeToActual: NW, NE, SE, SW.
    let anchor_x = pivot_x as f64;
    let anchor_z = pivot_z as f64;
    match rotation {
        0 => (x + anchor_x, z + anchor_z),
        1 => (-z + anchor_x, x + anchor_z),
        2 => (-x + anchor_x, -z + anchor_z),
        3 => (z + anchor_x, -x + anchor_z),
        _ => (x + anchor_x, z + anchor_z),
    }
}

pub(super) fn projected_aabb(point: &Point, projection: &RoomProjection) -> ([f64; 3], [f64; 3]) {
    let aabb = point.aabb.unwrap_or(Aabb {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    });
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for x in [aabb.min[0], aabb.max[0]] {
        for y in [aabb.min[1], aabb.max[1]] {
            for z in [aabb.min[2], aabb.max[2]] {
                let local_x = point.x as f64 + x - 0.5;
                let local_z = point.z as f64 + z - 0.5;
                let (rot_x, rot_z) = project_room_coords(local_x, local_z, projection);
                let world = [rot_x + 0.5, point.y as f64 + y, rot_z + 0.5];
                for axis in 0..3 {
                    min[axis] = min[axis].min(world[axis]);
                    max[axis] = max[axis].max(world[axis]);
                }
            }
        }
    }
    (min, max)
}
