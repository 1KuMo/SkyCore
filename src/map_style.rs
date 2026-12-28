//! Skyblocker DungeonMap / DungeonMapLabels / DungeonMapTexture visual rules.
use super::*;
use mod_api::{
    DrawContext, GuiDraw,
    client::hud_layout::{Blend, PoseOp},
};

#[derive(Clone)]
struct MapPlayer {
    name: String,
    color: u32,
    alive: bool,
    entity: Option<u32>,
    skin: Option<String>,
}
pub(super) struct LeapHead {
    pub name: String,
    pub at: [f32; 2],
    pub yaw: f32,
    pub color: u32,
    pub skin: Option<String>,
}

#[derive(Default)]
pub(super) struct MapHudContext {
    level: Option<mod_api::LevelRef>,
    entrance: Option<[i32; 2]>,
    rooms: HashMap<String, RoomProjection>,
    secrets: HashMap<String, (u32, u32)>,
    players: Vec<MapPlayer>,
    room_progress: Option<(String, RoomProgress)>,
    clear_alert: Option<(RoomProgress, Instant)>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RoomProgress {
    Unchecked,
    Cleared,
    Complete,
}

#[derive(Clone)]
pub(super) struct RoomLabel {
    at: [f32; 2],
    lines: Vec<Text>,
    color: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Calibration {
    physical: [i32; 2],
    map: [i32; 2],
    size: i32,
}

impl Calibration {
    fn project(self, x: f64, z: f64) -> [f32; 2] {
        [
            ((x - f64::from(self.physical[0])) / 32.0 * f64::from(self.size + 4)
                + f64::from(self.map[0])) as f32,
            ((z - f64::from(self.physical[1])) / 32.0 * f64::from(self.size + 4)
                + f64::from(self.map[1])) as f32,
        ]
    }

    fn tile(self, (x, z): (i32, i32)) -> [i32; 2] {
        [
            (dungeon_origin(x) - self.physical[0]) / 32 * (self.size + 4) + self.map[0],
            (dungeon_origin(z) - self.physical[1]) / 32 * (self.size + 4) + self.map[1],
        ]
    }
}

fn room_label_position(room: &RoomProjection, size: i32, is_l: bool) -> [i32; 2] {
    let tiles = &room.tiles;
    let south = matches!(room.rotation, 2 | 3);
    let mut positions = tiles.iter().copied();
    let (first_x, first_z) = positions.next().expect("room with a label has tiles");
    if tiles.len() == 1 {
        return [
            dungeon_origin(first_x) + size - 2 - if size == 18 { 2 } else { 0 },
            (f64::from(dungeon_origin(first_z) + size) - 9.0 / 2.0 + 1.0) as i32 - 4,
        ];
    }
    if is_l {
        let [(ax, az), (bx, bz)] = std::array::from_fn(|_| positions.next().unwrap());
        let mut xs = [first_x, ax, bx].map(dungeon_origin);
        let mut zs = [first_z, az, bz].map(dungeon_origin);
        xs.sort_unstable();
        zs.sort_unstable();
        return [
            if south {
                xs[1] - 2
            } else {
                xs[2] - size / 4 + 2
            },
            zs[1] + size - 2 - 4,
        ];
    }
    let [min_x, max_x, min_z, max_z] = positions
        .fold(
            [first_x, first_x, first_z, first_z],
            |[min_x, max_x, min_z, max_z], (x, z)| {
                [min_x.min(x), max_x.max(x), min_z.min(z), max_z.max(z)]
            },
        )
        .map(dungeon_origin);
    [
        (min_x + max_x + size) / 2 + if south { size / 2 } else { size / 4 + 1 },
        (min_z + max_z + size) / 2 + size / 3 + 2 - 4,
    ]
}

fn pixel(pixels: &[u8], x: i32, y: i32) -> Option<u8> {
    if !(0..128).contains(&x) || !(0..128).contains(&y) {
        return None;
    }
    pixels.get((x + y * 128) as usize).copied()
}

fn checkmark(pixels: &[u8], calibration: Calibration, tile: (i32, i32)) -> Option<(u8, [i32; 2])> {
    let [x, y] = calibration.tile(tile);
    let center = calibration.size / 2;
    (0..center).find_map(|offset| {
        let at = [x + center, y + center + offset];
        let color = pixel(pixels, at[0], at[1])?;
        matches!(color, 34 | 30 | 18).then_some((color, at))
    })
}

fn hide_checkmark(source: &[u8], display: &mut [u8], start: [i32; 2], room_color: u8) {
    if source.len() != 16384 || display.len() != 16384 {
        return;
    }
    let mut queue = VecDeque::from([start]);
    let mut visited = HashSet::new();
    while let Some([x, y]) = queue.pop_front() {
        if !visited.insert([x, y]) || !matches!(pixel(source, x, y), Some(34 | 30 | 18)) {
            continue;
        }
        display[(x + y * 128) as usize] = room_color;
        for at in [[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]] {
            queue.push_back(at);
        }
    }
}

pub(super) fn entrance_on_map(pixels: &[u8]) -> Option<([i32; 2], i32)> {
    // PLANT/HIGH = 30. A green checkmark is the same color but cannot
    // supply a complete 16/18-pixel entrance-room top edge.
    for y in 0..128 {
        for x in 0..128 {
            if pixel(pixels, x, y) != Some(30)
                || pixel(pixels, x - 1, y) == Some(30)
                || pixel(pixels, x, y - 1) == Some(30)
            {
                continue;
            }
            let size = (x..128)
                .take_while(|&xx| pixel(pixels, xx, y) == Some(30))
                .count() as i32;
            if matches!(size, 16 | 18)
                && (y..y + size).all(|yy| {
                    pixel(pixels, x, yy) == Some(30) && pixel(pixels, x + size - 1, yy) == Some(30)
                })
            {
                return Some(([x, y], size));
            }
        }
    }
    None
}

pub(super) fn score_marks(pixels: &[u8], ([x, y], size): ([i32; 2], i32)) -> (bool, u32) {
    let step = (size + 4) as usize;
    let mut blood_clear = false;
    let mut unfinished_puzzles = 0;
    for z in (y.rem_euclid(step as i32)..128).step_by(step) {
        for x in (x.rem_euclid(step as i32)..128).step_by(step) {
            let center = pixel(pixels, x + size / 2 - 1, z + size / 2 + 1);
            let room = pixel(pixels, x + size / 2 + 5, z + size / 2 + 5);
            match room {
                Some(18) => blood_clear |= center == Some(30),
                Some(66) if !matches!(center, Some(30 | 34)) => unfinished_puzzles += 1,
                _ => {}
            }
        }
    }
    (blood_clear, unfinished_puzzles)
}

fn party_line(line: &str) -> Option<(String, u32, bool)> {
    let (level, rest) = line.strip_prefix('[')?.split_once(']')?;
    if level.is_empty() || !level.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let rest = rest.trim_start();
    let rest = if rest.starts_with('[') {
        rest.split_once(']')?.1.trim_start()
    } else {
        rest
    };
    let name = rest.split_whitespace().next()?;
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return None;
    }
    let class = rest
        .rsplit_once('(')?
        .1
        .trim_end_matches(')')
        .split_whitespace()
        .next()?;
    let color = match class {
        "Healer" => 8_523_217,
        "Mage" => 3_589_859,
        "Berserk" => 16_407_318,
        "Archer" => 15_541_262,
        "Tank" => 1_279_767,
        _ => 0,
    };
    Some((name.to_owned(), 0xff000000 | color, color != 0))
}

impl MapHudContext {
    pub(super) fn player_skin(&self, name: &str) -> Option<String> {
        self.players
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .and_then(|p| p.skin.clone())
    }
    pub(super) fn leap_heads(
        &self,
        host: &dyn ClientHost,
        image: &DungeonMapImage,
    ) -> Vec<LeapHead> {
        if self.level != dungeon_map_level(host) {
            return vec![];
        }
        let local = client_local_name(host).unwrap_or_default();
        if self
            .players
            .first()
            .is_none_or(|p| !p.name.eq_ignore_ascii_case(&local))
        {
            return vec![];
        }
        // Same tab order/dead-player skipping as Skyblocker. Only use the
        // decoration fallback when a complete one-to-one roster is observed.
        let other_count = image
            .markers
            .iter()
            .filter(|m| m.sprite != "map/decorations/frame")
            .count();
        let complete = other_count == self.players.iter().skip(1).filter(|p| p.alive).count();
        let calibration = self.calibration(image.entrance);
        let mut next = 1;
        let mut result = Vec::new();
        for marker in &image.markers {
            let own = marker.sprite == "map/decorations/frame";
            let player = if own {
                self.players.first()
            } else {
                while self.players.get(next).is_some_and(|p| !p.alive) {
                    next += 1;
                }
                let player = self.players.get(next);
                next += 1;
                player
            };
            let Some(player) = player else {
                continue;
            };
            let entity = player
                .entity
                .and_then(|id| host.entity(id))
                .filter(|entity| {
                    entity.level(host) == self.level
                        && entity
                            .name(host)
                            .is_some_and(|n| n.eq_ignore_ascii_case(&player.name))
                });
            let projected = entity
                .and_then(|entity| entity.position(host))
                .zip(calibration)
                .map(|(p, c)| c.project(p[0], p[2]));
            if projected.is_none() && !complete {
                continue;
            }
            let at = projected.unwrap_or([
                f32::from(marker.x) / 2. + 64.,
                f32::from(marker.z) / 2. + 64.,
            ]);
            if !at.iter().all(|v| v.is_finite() && (0.0..128.0).contains(v)) {
                continue;
            }
            let yaw = entity
                .and_then(|e| e.rotation(host))
                .map(|[yaw, _]| yaw)
                .unwrap_or(f32::from(marker.rotation) * 360. / 16.);
            result.push(LeapHead {
                name: player.name.clone(),
                at,
                yaw,
                color: player.color,
                skin: player.skin.clone(),
            });
        }
        result
    }
    pub(super) fn observe_world(&mut self, host: &dyn ClientHost, entities: &[mod_api::EntityRef]) {
        let level = dungeon_map_level(host);
        if self.level != level {
            *self = Self {
                level,
                ..Self::default()
            };
        }
        if self.entrance.is_none() {
            self.entrance = entities.iter().find_map(|entity| {
                (entity.kind(host)?.id(host) == "minecraft:armor_stand"
                    && entity.name(host)?.contains("Mort"))
                .then_some(())?;
                let at = entity.position(host)?;
                Some([
                    dungeon_origin(dungeon_tile(at[0])),
                    dungeon_origin(dungeon_tile(at[2])),
                ])
            });
        }
        let Some(tab) = host.client_session().client_tab_list() else {
            return;
        };
        let local = host.local_player().map(|player| player.entity());
        let mut next = Vec::with_capacity(5);
        // DungeonPlayerManager.getPlayerFromTab: indices 1,5,9,13,17.
        for entry in tab.entries.iter().skip(1).step_by(4).take(5) {
            let Some((name, mut color, alive)) =
                party_line(&clean_zone_text(&entry.display.plain()))
            else {
                continue;
            };
            let previous = self.players.iter().find(|player| player.name == name);
            if color == 0xff000000
                && let Some(previous) = previous
            {
                color = previous.color;
            }
            next.push(MapPlayer {
                name,
                color,
                alive,
                entity: None,
                skin: None,
            });
        }
        if !next.is_empty() {
            for entity in entities.iter().copied().chain(local) {
                if entity
                    .kind(host)
                    .is_none_or(|kind| kind.id(host) != "minecraft:player")
                {
                    continue;
                }
                if let Some(name) = entity.name(host) {
                    for player in next
                        .iter_mut()
                        .filter(|player| player.entity.is_none() && player.name == name)
                    {
                        player.entity = Some(entity.id());
                    }
                }
            }
        }
        let maps = CLIENT_MAPS.get().map(|maps| maps.lock().unwrap());
        for player in &mut next {
            let previous = self.players.iter().find(|old| old.name == player.name);
            player.entity = player
                .entity
                .or_else(|| previous.and_then(|old| old.entity));
            player.skin = player
                .entity
                .and_then(|id| {
                    maps.as_ref()
                        .filter(|maps| maps.level == level)?
                        .skins
                        .get(&id)
                        .cloned()
                })
                .or_else(|| previous.and_then(|old| old.skin.clone()));
        }
        self.players = next;
    }

    pub(super) fn observe_room(&mut self, room: &RoomProjection) {
        if room.room == "Entrance"
            && self.entrance.is_none()
            && let Some(&(x, z)) = room.tiles.iter().next()
        {
            self.entrance = Some([dungeon_origin(x), dungeon_origin(z)]);
        }
        if room.terracotta_found {
            self.rooms.insert(room.room.clone(), room.clone());
        }
    }

    pub(super) fn observe_actionbar(&mut self, room: &str, line: &str) {
        let Some((before, after)) = line.split_once("Secrets") else {
            return;
        };
        // Hypixel uses "1/5 Secrets"; accept "Secrets: 1/5" too, without
        // accidentally taking health/mana numbers elsewhere in the actionbar.
        let fraction = before
            .split_whitespace()
            .next_back()
            .filter(|part| part.contains('/'))
            .or_else(|| {
                after
                    .trim_start_matches([' ', ':'])
                    .split_whitespace()
                    .next()
            });
        if let Some((found, total)) = fraction.and_then(|part| part.split_once('/'))
            && let (Ok(found), Ok(total)) = (found.parse::<u32>(), total.parse::<u32>())
            && found <= total
            && total <= 20
        {
            self.secrets.insert(room.to_owned(), (found, total));
        }
    }

    fn calibration(&self, entrance: Option<([i32; 2], i32)>) -> Option<Calibration> {
        let (map, size) = entrance?;
        Some(Calibration {
            physical: self.entrance?,
            map,
            size,
        })
    }

    fn secrets_complete(&self, room: &str) -> bool {
        self.secrets
            .get(room)
            .is_some_and(|(found, total)| *total > 0 && found == total)
    }

    pub(super) fn observe_room_progress(
        &mut self,
        pixels: &[u8],
        entrance: Option<([i32; 2], i32)>,
        current: Option<&RoomProjection>,
        enabled: bool,
    ) -> bool {
        let Some((room, calibration)) = current
            .filter(|room| !matches!(room.room.as_str(), "Entrance" | "Fairy" | "Blood"))
            .zip(self.calibration(entrance))
            .filter(|_| enabled)
        else {
            self.room_progress = None;
            self.clear_alert = None;
            return false;
        };
        let mut next = RoomProgress::Unchecked;
        for &tile in &room.tiles {
            let [x, y] = calibration.tile(tile);
            if !matches!(pixel(pixels, x, y), Some(63 | 62 | 66 | 82 | 74)) {
                continue;
            }
            match checkmark(pixels, calibration, tile).map(|(color, _)| color) {
                Some(30) => next = RoomProgress::Complete,
                Some(34) if self.secrets_complete(&room.room) => next = RoomProgress::Complete,
                Some(34) => next = next.max(RoomProgress::Cleared),
                _ => {}
            }
        }
        if let Some((name, previous)) = &mut self.room_progress
            && *name == room.room
        {
            if next <= *previous {
                return false;
            }
            *previous = next;
            self.clear_alert = Some((next, Instant::now()));
            return true;
        }
        self.room_progress = Some((room.room.clone(), next));
        self.clear_alert = None;
        false
    }

    pub(super) fn draw_room_alert(&self, draw: &mut dyn DrawContext) {
        let Some((progress, started)) = self.clear_alert else {
            return;
        };
        let alpha = ((1.25 - started.elapsed().as_secs_f32()) / 0.25).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let (label, rgb) = if progress == RoomProgress::Complete {
            ("Room Complete!", 0x55ff55)
        } else {
            ("Room Cleared!", 0xffffff)
        };
        let [w, h] = draw.size();
        let x = -draw.text_width(label) / 2.0;
        let color = (alpha * 255.0) as u32 * 0x1000000 | rgb;
        let _ = draw.gui_paint(&[
            GuiDraw::Push(vec![
                PoseOp::Translate(w / 2.0, h / 2.0),
                PoseOp::Scale(4.0, 4.0),
            ]),
            GuiDraw::Text {
                text: Text::literal(label),
                x: x as i32,
                y: -10,
                color,
                shadow: true,
            },
            GuiDraw::Pop,
        ]);
    }

    pub(super) fn render_pixels_and_labels(
        &self,
        host: &dyn ClientHost,
        pixels: &[u8],
        entrance: Option<([i32; 2], i32)>,
        style: &DungeonMapStyle,
    ) -> (Vec<u8>, Vec<RoomLabel>) {
        let mut display = pixels.to_vec();
        let mut labels = Vec::new();
        if !style.show_room_labels {
            return (display, labels);
        }
        let Some(calibration) = self.calibration(entrance) else {
            return (display, labels);
        };
        let metadata: &serde_json::Value = ROOM_SECRETS.get_or_init(|| {
            serde_json::from_str(include_str!(
                "../data/skyblock_core/skyblocker_room_secrets.json"
            ))
            .expect("bundled Skyblocker room metadata")
        });
        for room in self.rooms.values() {
            if room.tiles.is_empty() || matches!(room.room.as_str(), "Blood" | "Fairy") {
                continue;
            }
            let size = calibration.size;
            let is_l = room.tiles.len() == 3 && room.width > 1 && room.height > 1;
            // DungeonMapLabels.getPosForLabel, including its integer truncation.
            let [x, z] = room_label_position(room, size, is_l);
            let mut check = None;
            let mut room_color = None;
            for &tile in &room.tiles {
                let [left, top] = calibration.tile(tile);
                room_color = room_color.or_else(|| pixel(pixels, left, top));
                check = checkmark(pixels, calibration, tile);
                if check.is_some() {
                    break;
                }
            }
            let color = match check.map(|(color, _)| color) {
                Some(30) => 0xff00ff00,
                Some(34) if self.secrets_complete(&room.room) => 0xff00ff00,
                Some(34) => 0xffffffff,
                Some(18) => 0xffff0000,
                _ => 0xff808080,
            };
            let name = metadata
                .as_object()
                .and_then(|object| {
                    object
                        .keys()
                        .find(|name| room_key(name) == room_key(&room.room))
                })
                .map(String::as_str)
                .unwrap_or(&room.room);
            let total = metadata.get(name).and_then(serde_json::Value::as_u64);
            let label = if let Some(total) = total {
                let found = if check.is_some_and(|(color, _)| color == 30) {
                    total.to_string()
                } else {
                    self.secrets
                        .get(&room.room)
                        .filter(|(_, observed_total)| u64::from(*observed_total) == total)
                        .map(|(found, _)| found.to_string())
                        .unwrap_or_else(|| "?".to_owned())
                };
                format!("{name}\n{found}/{total}")
            } else {
                name.to_owned()
            };
            let max_width = if room.tiles.len() == 1 {
                size + if size == 16 && total.is_some() { 2 } else { 0 }
            } else if is_l || room.tiles.len() == 4 && room.width == 2 && room.height == 2 {
                size * 2
            } else if room.rotation == 1 {
                size
            } else {
                size * 3
            };
            let width = ((max_width as f32 * 1.5) as i32 as f32 / 0.55) as i32;
            let Ok(lines) = host.text_split(&Text::literal(&label), width) else {
                continue;
            };
            labels.push(RoomLabel {
                at: calibration.project(f64::from(x), f64::from(z)),
                lines,
                color,
            });
            if style.hide_checkmarks
                && room.room != "Entrance"
                && let (Some((_, start)), Some(color @ (63 | 62 | 66 | 82 | 74))) =
                    (check, room_color)
            {
                // DungeonMapTexture.hideCheckmarks: four-connected fill of
                // the checkmark colors only, never the received source buffer.
                hide_checkmark(pixels, &mut display, start, color);
            }
        }
        (display, labels)
    }

    pub(super) fn overlays(
        &self,
        host: &dyn ClientHost,
        image: &DungeonMapImage,
        style: &DungeonMapStyle,
    ) -> Vec<GuiDraw> {
        let mut draws = Vec::new();
        for label in &image.labels {
            draws.push(GuiDraw::Push(vec![
                PoseOp::Translate(label.at[0] as i32 as f32, label.at[1] as i32 as f32),
                PoseOp::Scale(0.55, 0.55),
            ]));
            let y0 = -4 * label.lines.len().saturating_sub(1) as i32;
            for (index, line) in label.lines.iter().enumerate() {
                let x = -host.text_width(line).unwrap_or(0) / 2;
                let y = y0 + index as i32 * 9;
                for [dx, dy] in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
                    draws.push(GuiDraw::Text {
                        text: line.clone(),
                        x: x + dx,
                        y: y + dy,
                        color: 0xff000000,
                        shadow: false,
                    });
                }
                draws.push(GuiDraw::Text {
                    text: line.clone(),
                    x,
                    y,
                    color: label.color,
                    shadow: false,
                });
            }
            draws.push(GuiDraw::Pop);
        }
        if !style.fancy {
            return draws;
        }
        let calibration = self.calibration(image.entrance);
        let mut other = 1;
        for marker in &image.markers {
            let own = marker.sprite == "map/decorations/frame";
            let player = if own {
                if !style.show_self_head {
                    continue;
                }
                self.players.first()
            } else {
                while self.players.get(other).is_some_and(|player| !player.alive) {
                    other += 1;
                }
                let player = self.players.get(other);
                other += 1;
                player
            };
            let Some(player) = player else { continue };
            let Some(skin) = &player.skin else { continue };
            let entity = player.entity.and_then(|id| host.entity(id));
            let at = entity
                .and_then(|entity| entity.position(host))
                .zip(calibration)
                .map(|(at, calibration)| calibration.project(at[0], at[2]))
                .unwrap_or([
                    f32::from(marker.x) / 2.0 + 64.0,
                    f32::from(marker.z) / 2.0 + 64.0,
                ]);
            let yaw = entity
                .and_then(|entity| entity.rotation(host))
                .map(|[yaw, _]| yaw)
                .unwrap_or(f32::from(marker.rotation) * 360.0 / 16.0);
            draws.push(GuiDraw::Push(vec![
                PoseOp::Translate(at[0], at[1]),
                PoseOp::Rotate((yaw + 180.0).to_radians()),
            ]));
            for uv in [[8.0, 8.0], [40.0, 8.0]] {
                draws.push(GuiDraw::Blit {
                    texture: skin.clone().into(),
                    blend: Blend::Textured,
                    x: -4,
                    y: -4,
                    w: 8,
                    h: 8,
                    uv,
                    src: [8, 8],
                    tex: [64, 64],
                    color: 0xffffffff,
                });
            }
            for [x0, y0, x1, y1] in [
                [-5, -5, 5, -4],
                [-5, 4, 5, 5],
                [-5, -4, -4, 4],
                [4, -4, 5, 4],
            ] {
                draws.push(GuiDraw::Fill {
                    x0,
                    y0,
                    x1,
                    y1,
                    color: player.color,
                });
            }
            draws.push(GuiDraw::Pop);
        }
        draws
    }
}

static ROOM_SECRETS: OnceLock<serde_json::Value> = OnceLock::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_label_positions_preserve_integer_offsets_and_l_rotation() {
        let mut room = RoomProjection {
            room: "Test".into(),
            origin_x: -200,
            origin_z: -200,
            rotation: 0,
            width: 2,
            height: 2,
            pivot_x: 0,
            pivot_z: 0,
            terracotta: [0; 3],
            terracotta_found: false,
            pivot_from_chests: false,
            tiles: HashSet::from([(0, 0)]),
        };
        assert_eq!(room_label_position(&room, 18, false), [-186, -189]);
        room.tiles.extend([(0, 1), (1, 1)]);
        assert_eq!(room_label_position(&room, 18, true), [-170, -156]);
        room.rotation = 2;
        assert_eq!(room_label_position(&room, 18, true), [-202, -156]);
        room.rotation = 0;
        room.tiles.insert((1, 0));
        assert_eq!(room_label_position(&room, 18, false), [-170, -171]);
    }

    #[test]
    fn skyblocker_party_line_preserves_name_class_and_ghost_state() {
        assert_eq!(
            party_line("[263] [MVP] Toad_123 (Mage XXV)"),
            Some(("Toad_123".to_owned(), 0xff36c6e3, true))
        );
        assert_eq!(
            party_line("[263] Toad_123 (DEAD)"),
            Some(("Toad_123".to_owned(), 0xff000000, false))
        );
        assert!(party_line("Secrets Found: 80%").is_none());
    }

    #[test]
    fn entrance_calibration_rejects_checkmarks_and_uses_skyblocker_spacing() {
        let mut pixels = vec![0; 16384];
        for y in 10..14 {
            for x in 10..14 {
                pixels[y * 128 + x] = 30;
            }
        }
        assert!(entrance_on_map(&pixels).is_none());
        for y in 20..38 {
            for x in 50..68 {
                pixels[y * 128 + x] = 30;
            }
        }
        assert_eq!(entrance_on_map(&pixels), Some(([50, 20], 18)));
        let calibration = Calibration {
            physical: [-200, -168],
            map: [50, 20],
            size: 18,
        };
        assert_eq!(calibration.project(-168.0, -136.0), [72.0, 42.0]);
        assert_eq!(calibration.tile((0, 1)), [50, 20]);
    }

    #[test]
    fn actionbar_secrets_are_room_scoped_and_do_not_read_health_as_a_secret() {
        let mut context = MapHudContext::default();
        context.observe_actionbar("Doors", "2,000/2,000❤   1/5 Secrets   300/300✎");
        context.observe_actionbar("Gold", "Secrets: 1/1");
        context.observe_actionbar("Doors", "2,000/2,000❤   Secrets   300/300✎");
        assert_eq!(context.secrets.get("Doors"), Some(&(1, 5)));
        assert_eq!(context.secrets.get("Gold"), Some(&(1, 1)));
    }

    #[test]
    fn room_alerts_follow_the_white_and_green_transitions_once() {
        let room = RoomProjection {
            room: "Test".into(),
            origin_x: -168,
            origin_z: -200,
            rotation: 0,
            width: 1,
            height: 1,
            pivot_x: 0,
            pivot_z: 0,
            terracotta: [0; 3],
            terracotta_found: true,
            pivot_from_chests: false,
            tiles: HashSet::from([(1, 0)]),
        };
        let entrance = Some(([20, 20], 16));
        let mut context = MapHudContext {
            entrance: Some([-200, -200]),
            ..Default::default()
        };
        let mut pixels = vec![63; 128 * 128];
        let center = 48 + 28 * 128;
        assert!(!context.observe_room_progress(&pixels, entrance, Some(&room), true));
        pixels[center] = 34;
        assert!(context.observe_room_progress(&pixels, entrance, Some(&room), true));
        assert!(matches!(
            context.clear_alert,
            Some((RoomProgress::Cleared, _))
        ));
        assert!(!context.observe_room_progress(&pixels, entrance, Some(&room), true));
        context.observe_actionbar("Another Room", "1/1 Secrets");
        assert!(!context.observe_room_progress(&pixels, entrance, Some(&room), true));
        context.observe_actionbar("Test", "1/1 Secrets");
        assert!(context.observe_room_progress(&pixels, entrance, Some(&room), true));
        assert!(matches!(
            context.clear_alert,
            Some((RoomProgress::Complete, _))
        ));
        pixels[center] = 30;
        assert!(!context.observe_room_progress(&pixels, entrance, Some(&room), true));
        assert!(!context.observe_room_progress(&pixels, entrance, Some(&room), false));
        assert!(context.clear_alert.is_none());
        assert!(!context.observe_room_progress(&pixels, entrance, Some(&room), true));
    }

    #[test]
    fn skyblocker_hides_only_connected_checkmark_colors_on_the_display_copy() {
        let mut source = vec![63; 16384];
        source[0] = 34;
        source[1] = 30;
        source[128] = 18;
        source[129] = 34;
        source[131] = 30; // separate checkmark, not reached
        let original = source.clone();
        let mut display = source.clone();
        hide_checkmark(&source, &mut display, [0, 0], 63);
        assert_eq!(&display[..2], &[63, 63]);
        assert_eq!(&display[128..130], &[63, 63]);
        assert_eq!(display[131], 30);
        assert_eq!(source, original);
    }

    #[test]
    fn skyblocker_map_uses_saved_pose_and_vanilla_decorations_without_background() {
        let mut pixels = vec![0; 16384];
        pixels[129] = 18;
        let image = DungeonMapImage {
            runs: dungeon_map_runs(&pixels),
            entrance: entrance_on_map(&pixels),
            labels: Vec::new(),
            markers: vec![ClientMapMarker {
                sprite: "map/decorations/frame".to_owned(),
                x: -100,
                z: 24,
                rotation: 4,
            }],
        };
        let draws = skyblocker_map_draws(&image, &DungeonMapStyle::default());
        assert_eq!(
            draws[0],
            GuiDraw::Push(vec![PoseOp::Translate(2.0, 2.0), PoseOp::Scale(1.4, 1.4)])
        );
        assert!(draws.iter().any(|draw| matches!(
            draw,
            GuiDraw::Fill {
                x0: 1,
                y0: 1,
                x1: 2,
                y1: 2,
                color: 0xffff0000
            }
        )));
        assert!(!draws.iter().any(|draw| matches!(
            draw,
            GuiDraw::Fill {
                x0: 0,
                y0: 0,
                x1: 128,
                y1: 128,
                ..
            }
        )));
        assert!(draws.iter().any(|draw| matches!(draw,
            GuiDraw::AtlasSprite { sprite, w: 2, h: 2, .. } if sprite == "map/decorations/frame")));
        assert_eq!(draws.last(), Some(&GuiDraw::Pop));
    }
}
