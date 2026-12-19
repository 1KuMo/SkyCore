//! SkyBlock Core: client-side visual helpers for Horizon.
//! Rust adaptations and modifications for SkyCore; upstream attribution,
//! source versions and data exceptions are documented in THIRD_PARTY.md.
mod bindings;
mod blood_camp;
pub use blood_camp::{
    active as blood_camp_active, head_kind as blood_head_kind, moved as observe_blood_movement,
    ping as blood_server_ping, retain as retain_blood_entities,
    take_title as take_blood_camp_title,
};
mod chest_profit;
mod class_ability;
pub use class_ability::take as take_class_ability;
mod detexturify;
mod devices;
pub use detexturify::{
    head_texture as detexturify_head_texture, model_from_json as detexturify_model,
};
static HIDE_BLOCK_PARTICLES: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
pub fn hide_block_particles() -> bool {
    HIDE_BLOCK_PARTICLES.load(Ordering::Relaxed)
}
mod dungeon_splits;
mod economy;
pub use economy::is_market_cache_file;
mod inventory;
mod item_browser;
mod leap;
mod map_style;
pub use devices::{observe_active_device_name, take_device_completion_title};
pub use terminals::claim_manual_terminal_clone;
pub use terminals::gui_scale_override as terminal_gui_scale_override;
mod protection;
mod terminals;
mod valuation;
#[cfg(test)]
mod visual_filters_tests;
pub use devices::{device_block_position, observe_device_block, observe_device_frames};
pub use protection::WorldDropDecision;

static CLIENT_IDENTITY: Mutex<Option<(mod_api::LevelRef, String)>> = Mutex::new(None);

/// Read from the connected remote profile, not the server-only PlayerRef::name.
pub fn observe_client_identity(level: mod_api::LevelRef, name: String) {
    *CLIENT_IDENTITY.lock().unwrap() = Some((level, name));
}

fn client_local_name(host: &dyn ClientHost) -> Option<String> {
    let player = host.local_player()?;
    if let Some((level, name)) = CLIENT_IDENTITY.lock().unwrap().as_ref() {
        if player.level(host) == Some(*level) {
            return Some(name.clone());
        }
    }
    host.client_session()
        .client_tab_list()?
        .entries
        .into_iter()
        .find(|entry| entry.uuid == player.uuid())
        .map(|entry| entry.name)
}

/// Called only at the actual remote drop action, before prediction or a packet.
pub fn protected_drop_decision(
    level: Option<mod_api::LevelRef>,
    uuid: Option<&str>,
    all: bool,
) -> WorldDropDecision {
    protection::remote_drop_decision(level, uuid, all)
}

static SKYBLOCK_SIDEBAR: Mutex<Option<(mod_api::LevelRef, Instant, bool)>> = Mutex::new(None);

/// Passive scoreboard observer shared by dungeon timers and inventory availability.
pub fn observe_dungeon_sidebar(level: mod_api::LevelRef, lines: &[String]) {
    dungeon_splits::observe_sidebar(level, lines);
    let skyblock = lines.iter().any(|line| {
        clean_zone_text(line)
            .to_ascii_uppercase()
            .contains("SKYBLOCK")
    });
    *SKYBLOCK_SIDEBAR.lock().unwrap() = Some((level, Instant::now(), skyblock));
}

use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::{Hash, Hasher},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use mod_api::{
    self, ClientHost, ClientPacketEvent, ClientParticleAddedEvent, ClientTickPostEvent,
    CommandEvent, EntityOutlineEvent, Flow, GuiLayer, GuiLayerDrawEvent, Hooks, Identifier,
    PackType, RegisterGuiLayersEvent, Registrar, RegistrationContext, RenderLevelStage,
    RenderLevelStageEvent, Text, WorldDepth, WorldLine, WorldQuad, WorldText,
};

const MOD_ID: &str = "skyblock_core";
static ENTITY_OUTLINE_SEEN: AtomicBool = AtomicBool::new(false);
static CORE_TICK_SEEN: AtomicBool = AtomicBool::new(false);
static HIDE_FALLING_BLOCK_MODELS: AtomicBool = AtomicBool::new(false);
static FALLING_MODEL_CALLS: AtomicU64 = AtomicU64::new(0);
static CLIENT_MAPS: OnceLock<Mutex<ClientMapSnapshots>> = OnceLock::new();
static TIC_TAC_TOE_FRAMES: Mutex<Option<TicTacToeFrameSnapshot>> = Mutex::new(None);

struct TicTacToeFrameSnapshot {
    level: mod_api::LevelRef,
    observed: Instant,
    frames: Vec<([i32; 3], Option<u8>)>,
}

/// Read-only snapshot of map-bearing frames, including missing map data.
pub fn observe_tic_tac_toe_frames(level: mod_api::LevelRef, frames: Vec<([i32; 3], Option<u8>)>) {
    *TIC_TAC_TOE_FRAMES.lock().unwrap() = Some(TicTacToeFrameSnapshot {
        level,
        observed: Instant::now(),
        frames,
    });
}

/// Read by the native render helper; never removes an entity or its passengers.
pub fn hide_falling_block_models() -> bool {
    FALLING_MODEL_CALLS.fetch_add(1, Ordering::Relaxed);
    HIDE_FALLING_BLOCK_MODELS.load(Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientMapMarker {
    pub sprite: String,
    pub x: i8,
    pub z: i8,
    pub rotation: u8,
}

impl ClientMapMarker {
    fn hud_position(&self) -> [f32; 2] {
        // MapRenderer's half-pixel, signed-byte decoration coordinates.
        [
            8.0 + 64.0 + f32::from(self.x) / 2.0,
            12.0 + 64.0 + f32::from(self.z) / 2.0,
        ]
    }
}

#[derive(Clone)]
struct ClientMapSnapshot {
    data: mod_api::MapState,
    markers: Vec<ClientMapMarker>,
}

#[derive(Default)]
struct ClientMapSnapshots {
    level: Option<mod_api::LevelRef>,
    maps: HashMap<i32, ClientMapSnapshot>,
    order: VecDeque<i32>,
    updates: u64,
    skins: HashMap<u32, String>,
}

impl ClientMapSnapshots {
    fn observe(&mut self, level: mod_api::LevelRef, id: i32, snapshot: ClientMapSnapshot) {
        if snapshot.data.colors.len() != 128 * 128 {
            return;
        }
        if self.level != Some(level) {
            self.maps.clear();
            self.order.clear();
            self.level = Some(level);
            self.skins.clear();
        }
        if !self.maps.contains_key(&id) {
            if self.order.len() == 64
                && let Some(oldest) = self.order.pop_front()
            {
                self.maps.remove(&oldest);
            }
            self.order.push_back(id);
        }
        self.maps.insert(id, snapshot);
        self.updates += 1;
    }

    fn get(&self, level: mod_api::LevelRef, id: i32) -> Option<&ClientMapSnapshot> {
        (self.level == Some(level))
            .then(|| self.maps.get(&id))
            .flatten()
    }
}

/// Apply a received patch to our COPY, using vanilla's x + y * width indexing.
/// Missing bytes and out-of-map coordinates are ignored like Horizon does.
pub fn apply_client_map_patch(pixels: &mut [u8], [x, y, width, height]: [i32; 4], patch: &[u8]) {
    if pixels.len() != 128 * 128 || width <= 0 || height <= 0 {
        return;
    }
    let columns = (-i64::from(x)).max(0)..i64::from(width).min(128 - i64::from(x));
    let rows = (-i64::from(y)).max(0)..i64::from(height).min(128 - i64::from(y));
    for row in rows {
        for column in columns.clone() {
            let px = i64::from(x) + column;
            let py = i64::from(y) + row;
            let index = column + row * i64::from(width);
            if (0..128).contains(&px)
                && (0..128).contains(&py)
                && let Some(&color) = patch.get(index as usize)
            {
                pixels[(px + py * 128) as usize] = color;
            }
        }
    }
}

/// Passive native observer: copy the held-map store and apply the pending server
/// patch to that copy. The game then handles the unchanged packet normally.
/// No room-derived pixels and no packets cancelled, modified, requested or sent.
pub fn observe_client_map(
    level: mod_api::LevelRef,
    id: i32,
    data: mod_api::MapState,
    markers: Vec<ClientMapMarker>,
    skins: Vec<(u32, String)>,
) {
    let mut maps = CLIENT_MAPS.get_or_init(Default::default).lock().unwrap();
    maps.observe(level, id, ClientMapSnapshot { data, markers });
    maps.skins.extend(skins);
}
const PHASE_NAMES: [&str; 10] = [
    "core_hash",
    "clay_probes",
    "bfs_tiles",
    "room_projection",
    "starred_mobs",
    "entity_outline",
    "world_render",
    "verdict_log",
    "tab_hud",
    "puzzle_scans",
];
static SLOW_MAX_US: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
static SLOW_COUNTS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
struct PhaseTimer {
    phase: usize,
    started: Instant,
}
impl PhaseTimer {
    fn start(phase: usize) -> Self {
        Self {
            phase,
            started: Instant::now(),
        }
    }
}
impl Drop for PhaseTimer {
    fn drop(&mut self) {
        let micros = self.started.elapsed().as_micros().min(u64::MAX as u128) as u64;
        if micros > 4_000 {
            SLOW_MAX_US[self.phase].fetch_max(micros, Ordering::Relaxed);
            SLOW_COUNTS[self.phase].fetch_add(1, Ordering::Relaxed);
        }
    }
}
const CONFIG_PATH: &str = "skyblock_core:config.json";
const ODIN_PATH: &str = "skyblock_core:odin_waypoints.json";
const ODIN_CLEAR_PATH: &str = "skyblock_core:odin_clear_waypoints.json";
const ROOMS_PATH: &str = "skyblock_core:rooms.json";
const PROTECTION_PATH: &str = "skyblock_core:skysoft_protection.json";
const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("shortcut_trades", "key.keyboard.grave.accent", "/trades"),
    ("shortcut_stats", "key.keyboard.caps.lock", "/stats"),
    ("shortcut_loadout", "key.keyboard.z", "/loadout"),
    ("shortcut_setspawn", "key.keyboard.period", "/setspawn"),
    ("shortcut_garden", "key.keyboard.comma", "/warp garden"),
];

#[derive(Clone, Debug)]
struct Filters {
    block_break: bool,
    crop_drop: bool,
    block_drop: bool,
    explosion: bool,
    lightning: bool,
    falling_blocks: bool,
    xp: bool,
    fire: bool,
    dead: bool,
}
impl Default for Filters {
    fn default() -> Self {
        Self {
            block_break: true,
            crop_drop: true,
            block_drop: true,
            explosion: true,
            lightning: true,
            falling_blocks: true,
            xp: true,
            fire: true,
            dead: true,
        }
    }
}

#[derive(Clone, Debug)]
struct WaypointConfig {
    enabled: bool,
    radius: f64,
    categories: Vec<String>,
    test_at_spawn: bool,
    only_in_valid_zones: bool,
    through_walls: bool,
    mode: String,
    auto_hide_found: bool,
}
impl Default for WaypointConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            radius: 64.0,
            categories: [
                "CHEST",
                "ITEM",
                "ESSENCE",
                "BAT",
                "CRYPT",
                "PRINCE",
                "REDSTONE_KEY",
                "ETHERWARP",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            test_at_spawn: false,
            only_in_valid_zones: true,
            through_walls: true,
            mode: "secrets".to_owned(),
            auto_hide_found: true,
        }
    }
}

#[derive(Clone, Debug)]
struct DungeonMapStyle {
    x: f32,
    y: f32,
    scale: f32,
    outline: bool,
    fancy: bool,
    show_self_head: bool,
    show_room_labels: bool,
    hide_checkmarks: bool,
}

#[derive(Clone, Debug)]
struct HudStyle {
    enabled: bool,
    x: f32,
    y: f32,
    scale: f32,
    show_stats: bool,
}

impl Default for HudStyle {
    fn default() -> Self {
        Self {
            enabled: true,
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            show_stats: true,
        }
    }
}

impl Default for DungeonMapStyle {
    fn default() -> Self {
        // SkyBlock Enhanced (Hypixel)/config/skyblocker.json, dungeons.dungeonMap.
        Self {
            x: 2.0,
            y: 2.0,
            scale: 1.4,
            outline: true,
            fancy: true,
            show_self_head: true,
            show_room_labels: true,
            hide_checkmarks: true,
        }
    }
}

#[derive(Clone, Debug)]
struct Config {
    blood_camp: blood_camp::Settings,
    terminals: terminals::Settings,
    devices: devices::Settings,
    economy: economy::Settings,
    leap_menu: bool,
    leap_scale: f32,
    item_protection: bool,
    slot_bindings: bool,
    class_ability: bool,
    filters: Filters,
    waypoints: WaypointConfig,
    star_mobs: bool,
    slayer_bosses: bool,
    player_classes: bool,
    strict_dungeon_stars: bool,
    room_analysis: bool,
    dungeon_star_scan: bool,
    dungeon_secrets: bool,
    puzzle_blaze: bool,
    puzzle_three_weirdos: bool,
    puzzle_tic_tac_toe: bool,
    puzzle_boulder: bool,
    puzzle_creeper_beams: bool,
    puzzle_quiz: bool,
    puzzle_ice_fill: bool,
    puzzle_ice_path: bool,
    // Reserved until Horizon exposes the missing client-side evidence.
    #[allow(dead_code)]
    puzzle_water_board: bool,
    #[allow(dead_code)]
    puzzle_teleport_maze: bool,
    terminal_solvers: bool,
    dungeon_alerts: bool,
    run_timers: bool,
    splits_style: dungeon_splits::Style,
    highlight_secret_bats: bool,
    highlight_hidden_mobs: bool,
    dungeon_minimap: bool,
    map_style: DungeonMapStyle,
    health_mana: HudStyle,
    speed_hud: bool,
    held_item_hud: bool,
    armor_hud: bool,
    equipment_hud: bool,
    professor_timers: bool,
    professor_health: bool,
    livid_colors: bool,
    goldor_waypoints: bool,
    dragon_timer: bool,
    dragon_boxes: bool,
    dragon_tracer: bool,
    dragon_health: bool,
    room_prediction: bool,
    teammate_missing_alert: bool,
    core_aliases: HashMap<i32, String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            terminals: terminals::Settings::default(),
            blood_camp: blood_camp::Settings::default(),
            devices: devices::Settings::default(),
            economy: economy::Settings::default(),
            leap_menu: true,
            leap_scale: 1.0,
            item_protection: true,
            slot_bindings: true,
            class_ability: true,
            filters: Filters::default(),
            waypoints: WaypointConfig::default(),
            star_mobs: false,
            slayer_bosses: false,
            player_classes: false,
            strict_dungeon_stars: false,
            room_analysis: true,
            dungeon_star_scan: true,
            dungeon_secrets: true,
            puzzle_blaze: true,
            puzzle_three_weirdos: true,
            puzzle_tic_tac_toe: true,
            puzzle_boulder: true,
            puzzle_creeper_beams: true,
            puzzle_quiz: true,
            puzzle_ice_fill: true,
            puzzle_ice_path: false,
            puzzle_water_board: true,
            puzzle_teleport_maze: true,
            terminal_solvers: true,
            dungeon_alerts: true,
            run_timers: true,
            splits_style: dungeon_splits::Style::default(),
            highlight_secret_bats: true,
            highlight_hidden_mobs: true,
            dungeon_minimap: true,
            map_style: DungeonMapStyle::default(),
            health_mana: HudStyle::default(),
            speed_hud: true,
            held_item_hud: true,
            armor_hud: true,
            equipment_hud: false,
            professor_timers: true,
            professor_health: true,
            livid_colors: true,
            goldor_waypoints: true,
            dragon_timer: true,
            dragon_boxes: true,
            dragon_tracer: true,
            dragon_health: true,
            room_prediction: true,
            teammate_missing_alert: true,
            core_aliases: HashMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum PointSource {
    Odin,
    Stella,
}

#[derive(Clone, Debug)]
struct Point {
    x: i32,
    y: i32,
    z: i32,
    category: String,
    color: u32,
    source: PointSource,
    room: String,
    aabb: Option<Aabb>,
}

#[derive(Clone, Copy, Debug)]
struct Aabb {
    min: [f64; 3],
    max: [f64; 3],
}

#[derive(Clone, Debug)]
struct RoomInfo {
    name: String,
    cores: Vec<i32>,
    shape: String,
    width: i32,
    height: i32,
}

#[derive(Clone, Debug)]
struct RoomProjection {
    room: String,
    origin_x: i32,
    origin_z: i32,
    rotation: u8,
    width: i32,
    height: i32,
    pivot_x: i32,
    pivot_z: i32,
    terracotta: [i32; 3],
    terracotta_found: bool,
    pivot_from_chests: bool,
    tiles: HashSet<(i32, i32)>,
}

#[derive(Clone, Debug, Default)]
struct RoomDetection {
    projection: Option<RoomProjection>,
    room: Option<String>,
    core: Option<i32>,
    rotation: Option<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SolverStatus {
    #[default]
    Unknown,
    InsufficientEvidence,
    Suggested,
}

#[derive(Clone, Debug, Default)]
struct WeirdosState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    correct: Option<[i32; 3]>,
    wrong: HashSet<[i32; 3]>,
    conflict: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BoulderStep {
    render: [i32; 3],
    click: [i32; 3],
}

#[derive(Clone, Debug, Default)]
struct BoulderState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    #[allow(dead_code)]
    grid: String,
    steps: Vec<BoulderStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BeamPair {
    first: [i32; 3],
    second: [i32; 3],
    color: u32,
}

#[derive(Clone, Debug, Default)]
struct BeamsState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    pairs: Vec<BeamPair>,
    chest_found: bool,
}

#[derive(Clone, Debug, Default)]
struct TicTacToeState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    frames: Vec<[i32; 3]>,
    board: [u8; 9],
    best_moves: Vec<[i32; 3]>,
}

#[derive(Clone, Debug, Default)]
struct IceSolverState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    path: Vec<[i32; 3]>,
    grid_key: Option<u64>,
    detected_cells: usize,
    diagnostic: String,
}

#[derive(Clone, Debug, Default)]
struct QuizState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    question: Option<String>,
    choices: [Option<[i32; 3]>; 3],
    answer: Option<char>,
    chat_answers: [Option<String>; 3],
}

#[derive(Clone, Debug, Default)]
struct TeleportMazeState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    pads: Vec<[i32; 3]>,
    visited: HashSet<[i32; 3]>,
}

#[derive(Clone, Debug, Default)]
struct WaterBoardState {
    scope: Option<(i32, i32)>,
    status: SolverStatus,
    pattern: Option<usize>,
    gates: String,
    sequence: Vec<(usize, f64, [i32; 3])>,
    clicks: [usize; 7],
    started_at: Option<Instant>,
}

#[derive(Default)]
struct ZoneState {
    name: String,
    in_catacombs: bool,
}

#[derive(Clone, Copy)]
struct MapPixelRun {
    rect: [f32; 4],
    color: u32,
}

struct DungeonMapImage {
    pixels: Vec<u8>,
    runs: Vec<MapPixelRun>,
    markers: Vec<ClientMapMarker>,
    labels: Vec<map_style::RoomLabel>,
}

// Horizon's map renderer uses MapColor.getColorFromPackedId with these
// vanilla MapColor.col entries (horizon-items/src/blocks.rs, ids 0..61).
const MAP_COLORS: [u32; 62] = [
    0, 8368696, 16247203, 13092807, 16711680, 10526975, 10987431, 31744, 16777215, 10791096,
    9923917, 7368816, 4210943, 9402184, 16776437, 14188339, 11685080, 6724056, 15066419, 8375321,
    15892389, 5000268, 10066329, 5013401, 8339378, 3361970, 6704179, 6717235, 10040115, 1644825,
    16445005, 6085589, 4882687, 55610, 8476209, 7340544, 13742497, 10441252, 9787244, 7367818,
    12223780, 6780213, 10505550, 3746083, 8874850, 5725276, 8014168, 4996700, 4993571, 5001770,
    9321518, 2430480, 12398641, 9715553, 6035741, 1474182, 3837580, 5647422, 1356933, 6579300,
    14200723, 8365974,
];

fn packed_map_color(packed: u8) -> u32 {
    let id = (packed >> 2) as usize;
    if id == 0 || id >= MAP_COLORS.len() {
        return 0;
    }
    let modifier = [180u32, 220, 255, 135][(packed & 3) as usize];
    let base = MAP_COLORS[id];
    let channel = |shift: u32| ((base >> shift) & 255_u32) * modifier / 255;
    0xff00_0000_u32 | channel(16) << 16 | channel(8) << 8 | channel(0)
}

fn dungeon_map_runs(pixels: &[u8]) -> Vec<MapPixelRun> {
    if pixels.len() != 128 * 128 {
        return Vec::new();
    }
    let mut runs = Vec::new();
    for row in 0..128 {
        let mut start = 0;
        while start < 128 {
            let color = packed_map_color(pixels[row * 128 + start]);
            let mut end = start + 1;
            while end < 128 && packed_map_color(pixels[row * 128 + end]) == color {
                end += 1;
            }
            if color != 0 {
                runs.push(MapPixelRun {
                    rect: [
                        8.0 + start as f32,
                        12.0 + row as f32,
                        (end - start) as f32,
                        1.0,
                    ],
                    color,
                });
            }
            start = end;
        }
    }
    runs
}

fn skyblocker_map_draws(
    image: &DungeonMapImage,
    style: &DungeonMapStyle,
    hide_player_markers: bool,
) -> Vec<mod_api::GuiDraw> {
    use mod_api::{GuiDraw, client::hud_layout::PoseOp};
    let mut draws = vec![GuiDraw::Push(vec![
        PoseOp::Translate(style.x, style.y),
        PoseOp::Scale(style.scale, style.scale),
    ])];
    if style.outline {
        for [x0, y0, x1, y1] in [
            [0, 0, 128, 1],
            [0, 127, 128, 128],
            [0, 1, 1, 127],
            [127, 1, 128, 127],
        ] {
            draws.push(GuiDraw::Fill {
                x0,
                y0,
                x1,
                y1,
                color: 0xffa0a0a0,
            });
        }
    }
    // Skyblocker's backgroundBlur=false draws no opaque replacement for the
    // transparent pixels. The caller's world stays visible through them.
    for run in &image.runs {
        let [x, y, width, height] = run.rect;
        draws.push(GuiDraw::Fill {
            x0: x as i32 - 8,
            y0: y as i32 - 12,
            x1: (x + width) as i32 - 8,
            y1: (y + height) as i32 - 12,
            color: run.color,
        });
    }
    for marker in &image.markers {
        if hide_player_markers
            && (marker.sprite.contains("/player") || marker.sprite.contains("/frame"))
        {
            continue;
        }
        let [x, y] = marker.hud_position();
        draws.push(GuiDraw::Push(vec![
            PoseOp::Translate(x - 8.0, y - 12.0),
            PoseOp::Rotate(f32::from(marker.rotation & 15) * std::f32::consts::TAU / 16.0),
            PoseOp::Scale(4.0, 4.0),
            PoseOp::Translate(-0.125, 0.125),
        ]));
        draws.push(GuiDraw::AtlasSprite {
            sprite: marker.sprite.clone().into(),
            x: -1,
            y: -1,
            w: 2,
            h: 2,
            color: 0xffffffff,
        });
        draws.push(GuiDraw::Pop);
    }
    draws.push(GuiDraw::Pop);
    draws
}

fn map_id_from_stack(stack: &mod_api::ItemStack, host: &dyn ClientHost) -> Option<i32> {
    if stack.item().id(host) != "minecraft:filled_map" {
        return None;
    }
    stack
        .components()?
        .as_nbt()
        .iter()
        .find_map(|(key, value)| {
            (key.to_string_lossy() == "minecraft:map_id")
                .then(|| match value {
                    mod_api::Tag::Int(id) => Some(*id),
                    _ => None,
                })
                .flatten()
        })
}

fn dungeon_map_id(host: &dyn ClientHost) -> i32 {
    let Some(player) = host.local_player() else {
        return 1024;
    };
    // The prebuild only offers non-empty inventory stacks, without slot
    // numbers. Unlike Skyblocker we cannot inspect slot 8 exactly. Prefer
    // its default id, or a single unambiguous filled map; never choose
    // arbitrarily among multiple maps.
    let mut ids = player
        .inventory(host)
        .unwrap_or_default()
        .iter()
        .filter_map(|stack| map_id_from_stack(stack, host))
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids.dedup();
    if ids.contains(&1024) {
        1024
    } else if ids.len() == 1 {
        ids[0]
    } else {
        1024
    }
}

fn dungeon_map_level(host: &dyn ClientHost) -> Option<mod_api::LevelRef> {
    // Map reads reject handles outside the client's current level. Resolve
    // the local player's level afresh, rather than assuming "overworld".
    host.local_player().and_then(|player| player.level(host))
}

fn received_dungeon_map(host: &dyn ClientHost, id: i32) -> Option<ClientMapSnapshot> {
    let level = dungeon_map_level(host)?;
    if let Some(snapshot) = CLIENT_MAPS
        .get()
        .and_then(|maps| maps.lock().unwrap().get(level, id).cloned())
    {
        return Some(snapshot);
    }
    // Keep the API route for builds where client reads have been fixed.
    level.map_data(host, id).map(|data| ClientMapSnapshot {
        data,
        markers: Vec::new(),
    })
}

fn dungeon_map_debug(host: &dyn ClientHost, level: mod_api::LevelRef) -> String {
    let Some(player) = host.local_player() else {
        return "dungeon_map: local_player=NONE\n".to_owned();
    };
    let inventory = player.inventory(host);
    let filled_maps = inventory.as_ref().map(|stacks| {
        stacks
            .iter()
            .filter(|stack| stack.item().id(host) == "minecraft:filled_map")
            .map(|stack| map_id_from_stack(stack, host))
            .collect::<Vec<_>>()
    });
    let selected = dungeon_map_id(host);
    let selected_data = level.map_data(host, selected);
    let player_level = dungeon_map_level(host);
    let current_level = host.level(host.dimension());
    let player_data = player_level.and_then(|level| level.map_data(host, selected));
    let current_data = current_level.and_then(|level| level.map_data(host, selected));
    let received = received_dungeon_map(host, selected);
    let (native_updates, native_ids) = CLIENT_MAPS
        .get()
        .map(|maps| {
            let maps = maps.lock().unwrap();
            let mut ids = maps.maps.keys().copied().collect::<Vec<_>>();
            ids.sort_unstable();
            (maps.updates, ids)
        })
        .unwrap_or_default();
    let default_data = (selected != 1024)
        .then(|| level.map_data(host, 1024))
        .flatten();
    // The packet hook does not expose map IDs. On an explicit U press only,
    // sample a bounded set to see if the received packets are backed by
    // *other* readable maps; never substitute one for the dungeon map.
    let other_maps = (0..=127)
        .chain(1000..=1050)
        .chain(2048..=2064)
        .filter(|&id| id != selected)
        .filter_map(|id| {
            level
                .map_data(host, id)
                .map(|data| (id, data.colors.iter().filter(|&&color| color != 0).count()))
        })
        .take(24)
        .collect::<Vec<_>>();
    format!(
        "dungeon_map: inventory_stacks={:?} filled_map_ids={filled_maps:?} selected_id={selected} selected_pixels={:?} default_1024_pixels={:?} other_map_ids_nonzero_pixels={other_maps:?}\n\
         dungeon_map_levels: host_dimension={:?} scan_level={level:?} scan_dimension={:?} player_level={player_level:?} player_dimension={:?} player_pixels={:?} player_nonzero_pixels={:?} host_level={current_level:?} host_level_dimension={:?} host_level_pixels={:?}\n\
         dungeon_map_native: updates={native_updates} ids={native_ids:?} selected_pixels={:?} selected_nonzero_pixels={:?} markers={:?} pixels_fnv64={:?}\n\
         falling_block_models: filter={} render_calls={}\n",
        inventory.as_ref().map(Vec::len),
        selected_data.as_ref().map(|data| data.colors.len()),
        default_data.as_ref().map(|data| data.colors.len()),
        host.dimension(),
        level.dimension().id(host),
        player_level.and_then(|level| level.dimension().id(host)),
        player_data.as_ref().map(|data| data.colors.len()),
        player_data
            .as_ref()
            .map(|data| data.colors.iter().filter(|&&color| color != 0).count()),
        current_level.and_then(|level| level.dimension().id(host)),
        current_data.as_ref().map(|data| data.colors.len()),
        received.as_ref().map(|snapshot| snapshot.data.colors.len()),
        received.as_ref().map(|snapshot| snapshot
            .data
            .colors
            .iter()
            .filter(|&&color| color != 0)
            .count()),
        received.as_ref().map(|snapshot| &snapshot.markers),
        received.as_ref().map(|snapshot| snapshot
            .data
            .colors
            .iter()
            .fold(0xcbf29ce484222325_u64, |hash, &byte| (hash
                ^ u64::from(byte))
            .wrapping_mul(0x100000001b3))),
        HIDE_FALLING_BLOCK_MODELS.load(Ordering::Relaxed),
        FALLING_MODEL_CALLS.load(Ordering::Relaxed),
    )
}

#[derive(Default)]
struct DungeonKeys {
    wither: bool,
    blood: bool,
    wither_tab_present: bool,
    blood_tab_present: bool,
}

#[derive(Default)]
struct HudState {
    score: Option<String>,
    secrets: Option<String>,
    devices: Option<String>,
    crypts: Option<String>,
    stats: PlayerStats,
    boss_started: bool,
    timers: Vec<(String, Instant, Duration)>,
    secret_count: Option<u32>,
    announced_score: u32,
    blood_ready_at: Option<Instant>,
    run_started: Option<Instant>,
    phase: Option<(&'static str, Instant)>,
    splits: Vec<(&'static str, Duration)>,
    leap: Option<(String, Instant)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PlayerStats {
    health: Option<(u32, u32)>,
    mana: Option<(u32, u32)>,
    vitality: Option<u32>,
    defense: Option<u32>,
    speed: Option<u32>,
}

const SETTINGS_SCREEN_ID: &str = "skycore_settings";

struct SettingsScreen {
    widgets: mod_api::client::widgets::Widgets,
    tabs: Vec<mod_api::client::widgets::WidgetId>,
    toggles: Vec<(mod_api::client::widgets::WidgetId, &'static str)>,
    fields: Vec<(mod_api::client::widgets::WidgetId, &'static str)>,
    close: mod_api::client::widgets::WidgetId,
    category: usize,
    left: f32,
    width: f32,
    height: f32,
    drag_mode: bool,
    drag_target: Option<u8>,
    drag_last: [f32; 2],
}

impl SettingsScreen {
    fn new(width: f32, config: &Config) -> Self {
        use mod_api::client::widgets::{Button, Widgets};
        let left = ((width - 620.0) / 2.0).max(10.0);
        let mut widgets = Widgets::new();
        let tabs = ["Dungeon", "HUD", "Bosses / M7", "Other"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                widgets.add_button(Button::new(
                    [left - 8.0, 60.0 + i as f32 * 30.0, 100.0, 20.0],
                    Text::literal(label),
                ))
            })
            .collect();
        let close = widgets.add_button(Button::new(
            [left + 500.0, 30.0, 100.0, 20.0],
            Text::literal("Save & close"),
        ));
        let mut screen = Self {
            widgets,
            tabs,
            toggles: Vec::new(),
            fields: Vec::new(),
            close,
            category: 0,
            left,
            width,
            height: 600.0,
            drag_mode: false,
            drag_target: None,
            drag_last: [0.0, 0.0],
        };
        screen.rebuild(config, left);
        screen
    }

    fn rebuild(&mut self, config: &Config, left: f32) {
        // The widget group is rebuilt on tab changes; this keeps the controls
        // deterministic and prevents stale controls from hidden categories.
        use mod_api::client::widgets::{Button, TextField};
        let mut widgets = mod_api::client::widgets::Widgets::new();
        self.tabs = ["Dungeon", "HUD", "Bosses / M7", "Other"]
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                widgets.add_button(Button::new(
                    [left - 8.0, 60.0 + i as f32 * 30.0, 100.0, 20.0],
                    Text::literal(label),
                ))
            })
            .collect();
        self.close = widgets.add_button(Button::new(
            [left + 500.0, 30.0, 100.0, 20.0],
            Text::literal("Save & close"),
        ));
        self.toggles.clear();
        self.fields.clear();
        let mut y = 70.0;
        let toggle = |widgets: &mut mod_api::client::widgets::Widgets,
                      list: &mut Vec<_>,
                      label,
                      key,
                      value,
                      x,
                      y| {
            let id = widgets.add_button(Button::new(
                [x, y, 285.0, 20.0],
                Text::literal(format!("{}: {}", label, if value { "ON" } else { "OFF" })),
            ));
            list.push((id, key));
        };
        let field = |widgets: &mut mod_api::client::widgets::Widgets,
                     list: &mut Vec<_>,
                     label,
                     key,
                     value: f32,
                     x,
                     y| {
            let id = widgets.add_text_field(TextField::new([x + 145.0, y, 140.0, 20.0], 12));
            if let Some(input) = widgets.text_field_mut(id) {
                input.set_value(&format!("{value:.2}"));
            }
            list.push((id, key));
            let _ = label;
        };
        match self.category {
            0 => {
                for (label, key, value) in [
                    ("Dungeon minimap", "dungeon_minimap", config.dungeon_minimap),
                    ("Room analysis", "room_analysis", config.room_analysis),
                    ("Secrets", "dungeon_secrets", config.dungeon_secrets),
                    (
                        "Terminal solvers",
                        "terminal_solvers",
                        config.terminal_solvers,
                    ),
                    ("Dungeon alerts", "dungeon_alerts", config.dungeon_alerts),
                    ("Run timers", "run_timers", config.run_timers),
                    (
                        "Secret bats",
                        "highlight_secret_bats",
                        config.highlight_secret_bats,
                    ),
                    (
                        "Hidden mobs",
                        "highlight_hidden_mobs",
                        config.highlight_hidden_mobs,
                    ),
                    ("Waypoints", "waypoints", config.waypoints.enabled),
                    ("Blaze puzzle", "puzzle_blaze", config.puzzle_blaze),
                    (
                        "Three Weirdos",
                        "puzzle_three_weirdos",
                        config.puzzle_three_weirdos,
                    ),
                    (
                        "Tic-tac-toe",
                        "puzzle_tic_tac_toe",
                        config.puzzle_tic_tac_toe,
                    ),
                    ("Boulder puzzle", "puzzle_boulder", config.puzzle_boulder),
                    (
                        "Creeper beams",
                        "puzzle_creeper_beams",
                        config.puzzle_creeper_beams,
                    ),
                    ("Quiz puzzle", "puzzle_quiz", config.puzzle_quiz),
                    ("Ice fill", "puzzle_ice_fill", config.puzzle_ice_fill),
                    ("Ice path", "puzzle_ice_path", config.puzzle_ice_path),
                    (
                        "Water board",
                        "puzzle_water_board",
                        config.puzzle_water_board,
                    ),
                    (
                        "Teleport maze",
                        "puzzle_teleport_maze",
                        config.puzzle_teleport_maze,
                    ),
                ] {
                    toggle(
                        &mut widgets,
                        &mut self.toggles,
                        label,
                        key,
                        value,
                        left + 145.0,
                        y,
                    );
                    y += 24.0;
                }
                for (label, key, value) in [
                    ("Map outline", "map_outline", config.map_style.outline),
                    ("Fancy map", "map_fancy", config.map_style.fancy),
                    (
                        "Room labels",
                        "map_room_labels",
                        config.map_style.show_room_labels,
                    ),
                    (
                        "Self head",
                        "map_self_head",
                        config.map_style.show_self_head,
                    ),
                ] {
                    toggle(
                        &mut widgets,
                        &mut self.toggles,
                        label,
                        key,
                        value,
                        left + 145.0,
                        y,
                    );
                    y += 24.0;
                }
            }
            1 => {
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Drag HUD elements",
                    "__drag_hud",
                    true,
                    left + 145.0,
                    y,
                );
                y += 28.0;
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Health / mana HUD",
                    "health_mana",
                    config.health_mana.enabled,
                    left + 145.0,
                    y,
                );
                y += 28.0;
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Stats above bars",
                    "health_mana_stats",
                    config.health_mana.show_stats,
                    left + 145.0,
                    y,
                );
                y += 32.0;
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Armor HUD",
                    "armor_hud",
                    config.armor_hud,
                    left + 145.0,
                    y,
                );
                y += 24.0;
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Equipment HUD",
                    "equipment_hud",
                    config.equipment_hud,
                    left + 145.0,
                    y,
                );
                y += 32.0;
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Speed HUD",
                    "speed_hud",
                    config.speed_hud,
                    left + 145.0,
                    y,
                );
                y += 24.0;
                toggle(
                    &mut widgets,
                    &mut self.toggles,
                    "Held item HUD",
                    "held_item_hud",
                    config.held_item_hud,
                    left + 145.0,
                    y,
                );
                y += 32.0;
                for (label, key, value) in [
                    ("Map X", "map_x", config.map_style.x),
                    ("Map Y", "map_y", config.map_style.y),
                    ("Map scale", "map_scale", config.map_style.scale),
                    ("Splits X", "splits_x", config.splits_style.x),
                    ("Splits Y", "splits_y", config.splits_style.y),
                    ("Splits scale", "splits_scale", config.splits_style.scale),
                    ("Bars X", "bars_x", config.health_mana.x),
                    ("Bars Y", "bars_y", config.health_mana.y),
                    ("Bars scale", "bars_scale", config.health_mana.scale),
                ] {
                    let _ = label;
                    field(
                        &mut widgets,
                        &mut self.fields,
                        label,
                        key,
                        value,
                        left + 145.0,
                        y,
                    );
                    y += 24.0;
                }
            }
            2 => {
                for (label, key, value) in [
                    (
                        "Professor timers",
                        "professor_timers",
                        config.professor_timers,
                    ),
                    (
                        "Professor health",
                        "professor_health",
                        config.professor_health,
                    ),
                    ("Livid colors", "livid_colors", config.livid_colors),
                    (
                        "Goldor waypoints",
                        "goldor_waypoints",
                        config.goldor_waypoints,
                    ),
                    ("Dragon timer", "dragon_timer", config.dragon_timer),
                    ("Dragon highlight", "dragon_boxes", config.dragon_boxes),
                    ("Dragon tracer", "dragon_tracer", config.dragon_tracer),
                    ("Dragon health", "dragon_health", config.dragon_health),
                ] {
                    toggle(
                        &mut widgets,
                        &mut self.toggles,
                        label,
                        key,
                        value,
                        left + 145.0,
                        y,
                    );
                    y += 24.0;
                }
            }
            _ => {
                for (label, key, value) in [
                    ("Item protection", "item_protection", config.item_protection),
                    ("Slot bindings", "slot_bindings", config.slot_bindings),
                    ("Spirit leap menu", "leap_menu", config.leap_menu),
                    ("Economy overlays", "economy", config.economy.enabled),
                    ("Class ability", "class_ability", config.class_ability),
                    ("Render filters", "render_filters", true),
                    ("Melody solver", "terminal_melody", config.terminals.melody),
                    ("Simon Says", "device_simon", config.devices.simon),
                    ("Arrow align", "device_arrow", config.devices.align),
                    (
                        "Device alerts",
                        "device_alerts",
                        config.devices.completion_alert,
                    ),
                    ("Item list", "economy_item_list", config.economy.browser),
                    (
                        "Chest profit",
                        "economy_chest_profit",
                        config.economy.profit,
                    ),
                ] {
                    toggle(
                        &mut widgets,
                        &mut self.toggles,
                        label,
                        key,
                        value,
                        left + 145.0,
                        y,
                    );
                    y += 24.0;
                }
            }
        }
        self.widgets = widgets;
    }
}

struct State {
    terminals: Mutex<terminals::Solver>,
    devices: Mutex<devices::Devices>,
    price_tooltip: Mutex<Option<(Vec<Text>, [f32; 2])>>,
    economy: Mutex<economy::Economy>,
    item_browser: Mutex<item_browser::Browser>,
    chest_profit: Mutex<chest_profit::View>,
    config: Mutex<Config>,
    config_loaded: AtomicBool,
    points: OnceLock<Vec<Point>>,
    rooms: OnceLock<Vec<RoomInfo>>,
    inventory: Mutex<inventory::Inventory>,
    leap_party: Mutex<leap::Party>,
    leap_size: Mutex<[f32; 2]>,
    leap_pending: Mutex<Option<(mod_api::MenuRef, Option<usize>)>>,
    in_skyblock: AtomicBool,
    visible: Mutex<bool>,
    hud: Mutex<HudState>,
    zone: Mutex<ZoneState>,
    dungeon_keys: Mutex<DungeonKeys>,
    projection: Mutex<Option<RoomProjection>>,
    room_detection: Mutex<RoomDetection>,
    last_room_scan: Mutex<Option<((i32, i32), Instant)>>,
    last_tile_refresh: Mutex<Option<((i32, i32), Instant)>>,
    last_entity_scan: Mutex<Option<Instant>>,
    last_star_scan: Mutex<Option<Instant>>,
    hidden_waypoints: Mutex<HashSet<String>>,
    starred_entity_ids: Mutex<HashSet<u32>>,
    starred_stand_count: Mutex<usize>,
    secret_entity_positions: Mutex<HashMap<u32, [f64; 3]>>,
    explored_tiles: Mutex<HashMap<(i32, i32), String>>,
    last_party_scan: Mutex<Option<Instant>>,
    dungeon_doors: Mutex<HashMap<[i32; 3], &'static str>>,
    map_image: Mutex<Option<DungeonMapImage>>,
    map_context: Mutex<map_style::MapHudContext>,
    dungeon_splits: Mutex<dungeon_splits::Splits>,
    last_map_update: Mutex<Option<Instant>>,
    map_packets_seen: AtomicU64,
    map_packets_seen_dungeon: AtomicU64,
    weirdos: Mutex<WeirdosState>,
    boulder: Mutex<BoulderState>,
    beams: Mutex<BeamsState>,
    tic_tac_toe: Mutex<TicTacToeState>,
    quiz: Mutex<QuizState>,
    ice_fill: Mutex<IceSolverState>,
    ice_path: Mutex<IceSolverState>,
    teleport_maze: Mutex<TeleportMazeState>,
    last_player_position: Mutex<Option<[f64; 3]>>,
    last_quiz_scan: Mutex<Option<Instant>>,
    last_ice_fill_scan: Mutex<Option<Instant>>,
    water_board: Mutex<WaterBoardState>,
    last_water_scan: Mutex<Option<Instant>>,
    last_boulder_scan: Mutex<Option<Instant>>,
    last_beams_scan: Mutex<Option<Instant>>,
    last_ttt_scan: Mutex<Option<Instant>>,
    settings_screen: Mutex<Option<SettingsScreen>>,
    settings_close: AtomicBool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            terminals: Mutex::new(terminals::Solver::default()),
            devices: Mutex::new(devices::Devices::default()),
            price_tooltip: Mutex::new(None),
            economy: Mutex::new(economy::Economy::default()),
            item_browser: Mutex::new(item_browser::Browser::default()),
            chest_profit: Mutex::new(chest_profit::View::default()),
            config: Mutex::new(Config::default()),
            config_loaded: AtomicBool::new(false),
            points: OnceLock::new(),
            rooms: OnceLock::new(),
            inventory: Mutex::new(inventory::Inventory::default()),
            leap_party: Mutex::new(leap::Party::default()),
            leap_size: Mutex::new([0.0, 0.0]),
            leap_pending: Mutex::new(None),
            in_skyblock: AtomicBool::new(false),
            visible: Mutex::new(true),
            hud: Mutex::new(HudState::default()),
            zone: Mutex::new(ZoneState::default()),
            dungeon_keys: Mutex::new(DungeonKeys::default()),
            projection: Mutex::new(None),
            room_detection: Mutex::new(RoomDetection::default()),
            last_room_scan: Mutex::new(None),
            last_tile_refresh: Mutex::new(None),
            last_entity_scan: Mutex::new(None),
            last_star_scan: Mutex::new(None),
            hidden_waypoints: Mutex::new(HashSet::new()),
            starred_entity_ids: Mutex::new(HashSet::new()),
            starred_stand_count: Mutex::new(0),
            secret_entity_positions: Mutex::new(HashMap::new()),
            explored_tiles: Mutex::new(HashMap::new()),
            last_party_scan: Mutex::new(None),
            dungeon_doors: Mutex::new(HashMap::new()),
            map_image: Mutex::new(None),
            map_context: Mutex::new(map_style::MapHudContext::default()),
            dungeon_splits: Mutex::new(dungeon_splits::Splits::default()),
            last_map_update: Mutex::new(None),
            map_packets_seen: AtomicU64::new(0),
            map_packets_seen_dungeon: AtomicU64::new(0),
            weirdos: Mutex::new(WeirdosState::default()),
            boulder: Mutex::new(BoulderState::default()),
            beams: Mutex::new(BeamsState::default()),
            tic_tac_toe: Mutex::new(TicTacToeState::default()),
            quiz: Mutex::new(QuizState::default()),
            ice_fill: Mutex::new(IceSolverState::default()),
            ice_path: Mutex::new(IceSolverState::default()),
            teleport_maze: Mutex::new(TeleportMazeState::default()),
            last_player_position: Mutex::new(None),
            last_quiz_scan: Mutex::new(None),
            last_ice_fill_scan: Mutex::new(None),
            water_board: Mutex::new(WaterBoardState::default()),
            last_water_scan: Mutex::new(None),
            last_boulder_scan: Mutex::new(None),
            last_beams_scan: Mutex::new(None),
            last_ttt_scan: Mutex::new(None),
            settings_screen: Mutex::new(None),
            settings_close: AtomicBool::new(false),
        }
    }
}

impl State {
    fn config_from_loaded(&self) -> Config {
        self.config.lock().unwrap().clone()
    }

    fn config(&self, host: &dyn ClientHost) -> Config {
        if !self.config_loaded.load(Ordering::Acquire) {
            let loaded = load_config(host);
            *self.config.lock().unwrap() = loaded;
            self.config_loaded.store(true, Ordering::Release);
        }
        self.config.lock().unwrap().clone()
    }

    fn save_config(&self, host: &dyn ClientHost) {
        let config = self.config.lock().unwrap().clone();
        let mut value = mod_api::ConfigPath::new("skyblock_core/config.json")
            .ok()
            .and_then(|path| host.data_files().read(&path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .or_else(|| read_json(host, CONFIG_PATH, Some("skyblock_core/config.json")))
            .unwrap_or_else(|| serde_json::json!({}));
        value["dungeon_features"]["room_analysis"] = config.room_analysis.into();
        value["dungeon_features"]["starred_mobs"] = config.dungeon_star_scan.into();
        value["dungeon_features"]["secrets"] = config.dungeon_secrets.into();
        value["dungeon_features"]["terminal_solvers"] = config.terminal_solvers.into();
        value["dungeon_features"]["alerts"] = config.dungeon_alerts.into();
        value["dungeon_features"]["run_timers"] = config.run_timers.into();
        value["dungeon_features"]["minimap"] = config.dungeon_minimap.into();
        value["dungeon_features"]["highlight_secret_bats"] = config.highlight_secret_bats.into();
        value["dungeon_features"]["highlight_hidden_mobs"] = config.highlight_hidden_mobs.into();
        value["puzzle_solvers"]["blaze"] = config.puzzle_blaze.into();
        value["puzzle_solvers"]["three_weirdos"] = config.puzzle_three_weirdos.into();
        value["puzzle_solvers"]["tic_tac_toe"] = config.puzzle_tic_tac_toe.into();
        value["puzzle_solvers"]["boulder"] = config.puzzle_boulder.into();
        value["puzzle_solvers"]["creeper_beams"] = config.puzzle_creeper_beams.into();
        value["puzzle_solvers"]["quiz"] = config.puzzle_quiz.into();
        value["puzzle_solvers"]["ice_fill"] = config.puzzle_ice_fill.into();
        value["puzzle_solvers"]["ice_path"] = config.puzzle_ice_path.into();
        value["puzzle_solvers"]["water_board"] = config.puzzle_water_board.into();
        value["puzzle_solvers"]["teleport_maze"] = config.puzzle_teleport_maze.into();
        value["dungeon_map"]["x"] = config.map_style.x.into();
        value["dungeon_map"]["y"] = config.map_style.y.into();
        value["dungeon_map"]["scale"] = config.map_style.scale.into();
        value["dungeon_map"]["show_outline"] = config.map_style.outline.into();
        value["dungeon_map"]["fancy"] = config.map_style.fancy.into();
        value["dungeon_map"]["show_room_labels"] = config.map_style.show_room_labels.into();
        value["dungeon_map"]["show_self_head"] = config.map_style.show_self_head.into();
        value["dungeon_splits"]["x"] = config.splits_style.x.into();
        value["dungeon_splits"]["y"] = config.splits_style.y.into();
        value["dungeon_splits"]["scale"] = config.splits_style.scale.into();
        value["waypoints"]["enabled"] = config.waypoints.enabled.into();
        value["spirit_leap"]["enabled"] = config.leap_menu.into();
        value["class_ability"]["enabled"] = config.class_ability.into();
        value["inventory_features"]["item_protection"] = config.item_protection.into();
        value["inventory_features"]["slot_bindings"] = config.slot_bindings.into();
        value["economy"]["enabled"] = config.economy.enabled.into();
        value["economy"]["item_list"] = config.economy.browser.into();
        value["economy"]["chest_profit"] = config.economy.profit.into();
        value["terminals"]["melody"] = config.terminals.melody.into();
        value["devices"]["simon_says"] = config.devices.simon.into();
        value["devices"]["arrow_align"] = config.devices.align.into();
        value["devices"]["completion_alert"] = config.devices.completion_alert.into();
        value["health_mana"]["enabled"] = config.health_mana.enabled.into();
        value["health_mana"]["show_stats"] = config.health_mana.show_stats.into();
        value["health_mana"]["x"] = config.health_mana.x.into();
        value["health_mana"]["y"] = config.health_mana.y.into();
        value["health_mana"]["scale"] = config.health_mana.scale.into();
        value["hud"]["speed_hud"] = config.speed_hud.into();
        value["hud"]["held_item_hud"] = config.held_item_hud.into();
        value["hud"]["armor_hud"] = config.armor_hud.into();
        value["hud"]["equipment_hud"] = config.equipment_hud.into();
        value["dungeon_features"]["professor_timers"] = config.professor_timers.into();
        value["dungeon_features"]["professor_health"] = config.professor_health.into();
        value["dungeon_features"]["livid_colors"] = config.livid_colors.into();
        value["dungeon_features"]["goldor_waypoints"] = config.goldor_waypoints.into();
        value["dungeon_features"]["dragon_timer"] = config.dragon_timer.into();
        value["dungeon_features"]["dragon_boxes"] = config.dragon_boxes.into();
        value["dungeon_features"]["dragon_tracer"] = config.dragon_tracer.into();
        value["dungeon_features"]["dragon_health"] = config.dragon_health.into();
        value["dungeon_features"]["room_prediction"] = config.room_prediction.into();
        value["dungeon_features"]["teammate_missing_alert"] = config.teammate_missing_alert.into();
        if let Ok(path) = mod_api::ConfigPath::new("skyblock_core/config.json")
            && let Ok(bytes) = serde_json::to_vec_pretty(&value)
        {
            let _ = host.data_files().write(&path, &bytes);
        }
    }

    fn toggle_setting(&self, host: &dyn ClientHost, key: &str) {
        let mut config = self.config.lock().unwrap();
        let value = match key {
            "dungeon_minimap" => &mut config.dungeon_minimap,
            "room_analysis" => &mut config.room_analysis,
            "dungeon_secrets" => &mut config.dungeon_secrets,
            "terminal_solvers" => &mut config.terminal_solvers,
            "dungeon_alerts" => &mut config.dungeon_alerts,
            "run_timers" => &mut config.run_timers,
            "highlight_secret_bats" => &mut config.highlight_secret_bats,
            "highlight_hidden_mobs" => &mut config.highlight_hidden_mobs,
            "waypoints" => &mut config.waypoints.enabled,
            "health_mana" => &mut config.health_mana.enabled,
            "health_mana_stats" => &mut config.health_mana.show_stats,
            "speed_hud" => &mut config.speed_hud,
            "held_item_hud" => &mut config.held_item_hud,
            "armor_hud" => &mut config.armor_hud,
            "equipment_hud" => &mut config.equipment_hud,
            "item_protection" => &mut config.item_protection,
            "slot_bindings" => &mut config.slot_bindings,
            "leap_menu" => &mut config.leap_menu,
            "economy" => &mut config.economy.enabled,
            "class_ability" => &mut config.class_ability,
            "puzzle_blaze" => &mut config.puzzle_blaze,
            "puzzle_three_weirdos" => &mut config.puzzle_three_weirdos,
            "puzzle_tic_tac_toe" => &mut config.puzzle_tic_tac_toe,
            "puzzle_boulder" => &mut config.puzzle_boulder,
            "puzzle_creeper_beams" => &mut config.puzzle_creeper_beams,
            "puzzle_quiz" => &mut config.puzzle_quiz,
            "puzzle_ice_fill" => &mut config.puzzle_ice_fill,
            "puzzle_ice_path" => &mut config.puzzle_ice_path,
            "puzzle_water_board" => &mut config.puzzle_water_board,
            "puzzle_teleport_maze" => &mut config.puzzle_teleport_maze,
            "map_outline" => &mut config.map_style.outline,
            "map_fancy" => &mut config.map_style.fancy,
            "map_room_labels" => &mut config.map_style.show_room_labels,
            "map_self_head" => &mut config.map_style.show_self_head,
            "terminal_melody" => &mut config.terminals.melody,
            "device_simon" => &mut config.devices.simon,
            "device_arrow" => &mut config.devices.align,
            "device_alerts" => &mut config.devices.completion_alert,
            "economy_item_list" => &mut config.economy.browser,
            "economy_chest_profit" => &mut config.economy.profit,
            "professor_timers" => &mut config.professor_timers,
            "professor_health" => &mut config.professor_health,
            "livid_colors" => &mut config.livid_colors,
            "goldor_waypoints" => &mut config.goldor_waypoints,
            "dragon_timer" => &mut config.dragon_timer,
            "dragon_boxes" => &mut config.dragon_boxes,
            "dragon_tracer" => &mut config.dragon_tracer,
            "dragon_health" => &mut config.dragon_health,
            "room_prediction" => &mut config.room_prediction,
            "teammate_missing_alert" => &mut config.teammate_missing_alert,
            _ => return,
        };
        *value = !*value;
        drop(config);
        self.save_config(host);
    }

    fn set_position(&self, host: &dyn ClientHost, key: &str, value: &str) {
        let Ok(value) = value.parse::<f32>() else {
            return;
        };
        if !value.is_finite() {
            return;
        }
        let mut config = self.config.lock().unwrap();
        match key {
            "map_x" => config.map_style.x = value,
            "map_y" => config.map_style.y = value,
            "map_scale" => config.map_style.scale = value.clamp(0.25, 4.0),
            "splits_x" => config.splits_style.x = value,
            "splits_y" => config.splits_style.y = value,
            "splits_scale" => config.splits_style.scale = value.clamp(0.25, 4.0),
            "bars_x" => config.health_mana.x = value,
            "bars_y" => config.health_mana.y = value,
            "bars_scale" => config.health_mana.scale = value.clamp(0.25, 4.0),
            _ => return,
        }
        drop(config);
        self.save_config(host);
    }

    fn settings_input(
        &self,
        host: &dyn ClientHost,
        input: impl FnOnce(&mut mod_api::client::widgets::Widgets) -> mod_api::client::widgets::Outcome,
    ) -> Flow {
        if host.mod_screen() != Some(SETTINGS_SCREEN_ID) {
            return Flow::Continue;
        }
        let mut screen_guard = self.settings_screen.lock().unwrap();
        let Some(screen) = screen_guard.as_mut() else {
            return Flow::Continue;
        };
        let outcome = input(&mut screen.widgets);
        use mod_api::client::widgets::Outcome;
        match outcome {
            Outcome::Pressed(id) if id == screen.close => {
                self.settings_close.store(true, Ordering::Release);
            }
            Outcome::Pressed(id) => {
                if let Some(index) = screen.tabs.iter().position(|tab| *tab == id) {
                    screen.category = index;
                    let config = self.config(host);
                    screen.rebuild(&config, screen.left);
                } else if let Some((_, key)) =
                    screen.toggles.iter().find(|(toggle, _)| *toggle == id)
                {
                    if *key == "__drag_hud" {
                        screen.drag_mode = true;
                    } else {
                        self.toggle_setting(host, key);
                        let config = self.config(host);
                        screen.rebuild(&config, screen.left);
                    }
                }
            }
            Outcome::Changed(id) | Outcome::Submitted(id) => {
                if let Some((_, key)) = screen.fields.iter().find(|(field, _)| *field == id)
                    && let Some(value) = screen.widgets.text_field(id).map(|field| field.value())
                {
                    self.set_position(host, key, value);
                }
            }
            _ => {}
        }
        if outcome.handled() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn settings_drag_press(&self, host: &dyn ClientHost, at: [f32; 2], button: i32) -> Flow {
        if button != 0 {
            return Flow::Continue;
        }
        let mut screen = self.settings_screen.lock().unwrap();
        let Some(screen) = screen.as_mut() else {
            return Flow::Continue;
        };
        if !screen.drag_mode {
            return Flow::Continue;
        }
        let config = self.config(host);
        let map = [
            config.map_style.x,
            config.map_style.y,
            128.0 * config.map_style.scale,
            128.0 * config.map_style.scale,
        ];
        let splits = [
            config.splits_style.x,
            config.splits_style.y,
            170.0 * config.splits_style.scale,
            90.0 * config.splits_style.scale,
        ];
        let bars = [
            screen.width / 2.0 - 91.0 + config.health_mana.x,
            screen.height - 44.0 + config.health_mana.y,
            182.0 * config.health_mana.scale,
            20.0 * config.health_mana.scale,
        ];
        screen.drag_target = [map, splits, bars]
            .iter()
            .position(|rect| {
                at[0] >= rect[0]
                    && at[0] <= rect[0] + rect[2]
                    && at[1] >= rect[1]
                    && at[1] <= rect[1] + rect[3]
            })
            .map(|index| index as u8);
        screen.drag_last = at;
        if screen.drag_target.is_some() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn settings_drag_move(&self, host: &dyn ClientHost, at: [f32; 2], button: i32) -> Flow {
        if button != 0 {
            return Flow::Continue;
        }
        let mut screen = self.settings_screen.lock().unwrap();
        let Some(screen) = screen.as_mut() else {
            return Flow::Continue;
        };
        let Some(target) = screen.drag_target else {
            return Flow::Continue;
        };
        let delta = [at[0] - screen.drag_last[0], at[1] - screen.drag_last[1]];
        screen.drag_last = at;
        let mut config = self.config.lock().unwrap();
        match target {
            0 => {
                config.map_style.x += delta[0];
                config.map_style.y += delta[1];
            }
            1 => {
                config.splits_style.x += delta[0];
                config.splits_style.y += delta[1];
            }
            2 => {
                config.health_mana.x += delta[0];
                config.health_mana.y += delta[1];
            }
            _ => {}
        }
        drop(config);
        self.save_config(host);
        Flow::Cancel
    }

    fn settings_drag_release(&self, button: i32) -> Flow {
        if button != 0 {
            return Flow::Continue;
        }
        let mut screen = self.settings_screen.lock().unwrap();
        if let Some(screen) = screen.as_mut() {
            screen.drag_target = None;
            return Flow::Cancel;
        }
        Flow::Continue
    }
}

impl State {
    fn terminal_active(&self, host: &dyn ClientHost) -> bool {
        let config = self.config(host);
        self.zone.lock().unwrap().in_catacombs
            && config.terminal_solvers
            && host.screen_menu().is_some()
            && host.screen_title().is_some_and(|t| {
                terminal_kind(&clean_zone_text(&t))
                    .is_some_and(|kind| kind != TerminalKind::Melody || config.terminals.melody)
            })
    }

    fn leap_active(&self, host: &dyn ClientHost) -> bool {
        self.zone.lock().unwrap().in_catacombs
            && self.config(host).leap_menu
            && host
                .screen_title()
                .is_some_and(|s| clean_zone_text(&s).trim() == "Spirit Leap")
            && host.screen_menu().is_some()
            && self.leap_party.lock().unwrap().own.is_some()
    }

    fn leap_click(&self, host: &mut dyn ClientHost, index: usize) {
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let slot = {
            let party = self.leap_party.lock().unwrap();
            let targets = party.targets(host, menu);
            leap::clickable_slot(&targets, party.own, index)
        };
        if let Some(slot) = slot {
            let _ = menu.click(
                host,
                &[mod_api::MenuClick::Pickup {
                    slot: Some(slot),
                    button: mod_api::MouseButton::Left,
                }],
            );
        }
    }

    fn reset_puzzle_solvers(&self) {
        *self.weirdos.lock().unwrap() = WeirdosState::default();
        *self.boulder.lock().unwrap() = BoulderState::default();
        *self.beams.lock().unwrap() = BeamsState::default();
        *self.tic_tac_toe.lock().unwrap() = TicTacToeState::default();
        *self.quiz.lock().unwrap() = QuizState::default();
        *self.ice_fill.lock().unwrap() = IceSolverState::default();
        *self.ice_path.lock().unwrap() = IceSolverState::default();
        *self.teleport_maze.lock().unwrap() = TeleportMazeState::default();
        *self.last_player_position.lock().unwrap() = None;
        *self.last_quiz_scan.lock().unwrap() = None;
        *self.last_ice_fill_scan.lock().unwrap() = None;
        *self.water_board.lock().unwrap() = WaterBoardState::default();
        *self.last_water_scan.lock().unwrap() = None;
        *self.last_boulder_scan.lock().unwrap() = None;
        *self.last_beams_scan.lock().unwrap() = None;
        *self.last_ttt_scan.lock().unwrap() = None;
    }
}

fn read_json(
    host: &dyn ClientHost,
    resource_name: &str,
    data_name: Option<&str>,
) -> Option<serde_json::Value> {
    if let Ok(identifier) = Identifier::parse(resource_name) {
        if let Some(bytes) = host.resource(PackType::ServerData, &identifier) {
            return match serde_json::from_slice(&bytes) {
                Ok(value) => Some(value),
                Err(error) => {
                    eprintln!("skyblock_core: invalid JSON resource {resource_name}: {error}");
                    None
                }
            };
        }
    }
    if let Some(data_name) = data_name {
        if let Ok(path) = mod_api::ConfigPath::new(data_name) {
            match host.data_files().read(&path) {
                Ok(bytes) => {
                    return match serde_json::from_slice(&bytes) {
                        Ok(value) => Some(value),
                        Err(error) => {
                            eprintln!("skyblock_core: invalid JSON data file {data_name}: {error}");
                            None
                        }
                    };
                }
                Err(error) => eprintln!("skyblock_core: cannot read {data_name}: {error}"),
            }
        }
    }
    eprintln!("skyblock_core: data not found: {resource_name}");
    None
}

fn bool_field(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    default: bool,
) -> bool {
    object
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(default)
}

fn load_config(host: &dyn ClientHost) -> Config {
    let mut config = Config::default();
    // Per-instance settings override the bundled defaults. read_json is
    // resource-first for solver data; that order must not swallow a user's
    // render-filter or map-layout override.
    let override_value = mod_api::ConfigPath::new("skyblock_core/config.json")
        .ok()
        .and_then(|path| host.data_files().read(&path).ok())
        .and_then(|bytes| match serde_json::from_slice(&bytes) {
            Ok(value) => Some(value),
            Err(error) => {
                eprintln!("skyblock_core: invalid config override: {error}");
                None
            }
        });
    let Some(value) =
        override_value.or_else(|| read_json(host, CONFIG_PATH, Some("skyblock_core/config.json")))
    else {
        return config;
    };
    config.economy = economy::Settings::load(&value["economy"]);
    config.blood_camp = blood_camp::Settings::load(&value["blood_camp"]);
    config.class_ability = value["class_ability"]["enabled"].as_bool().unwrap_or(true);
    detexturify::configure(&value["detexturify"]);
    config.terminals = terminals::Settings::load(&value["terminals"]);
    config.devices = devices::Settings::load(&value["devices"]);
    if let Some(o) = value
        .get("spirit_leap")
        .and_then(serde_json::Value::as_object)
    {
        config.leap_menu = bool_field(o, "enabled", true);
        config.leap_scale = o
            .get("scale")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.0)
            .clamp(0.5, 2.0) as f32;
    }
    if let Some(o) = value
        .get("inventory_features")
        .and_then(serde_json::Value::as_object)
    {
        config.item_protection = bool_field(o, "item_protection", true);
        config.slot_bindings = bool_field(o, "slot_bindings", true);
    }
    config.splits_style = dungeon_splits::Style::load(
        value
            .get("dungeon_splits")
            .unwrap_or(&serde_json::Value::Null),
    );
    if let Some(o) = value
        .get("dungeon_map")
        .and_then(serde_json::Value::as_object)
    {
        let number = |name: &str, default: f32| {
            o.get(name)
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite())
                .map(|value| value as f32)
                .unwrap_or(default)
        };
        config.map_style.x = number("x", 2.0);
        config.map_style.y = number("y", 2.0);
        config.map_style.scale = number("scale", 1.4).clamp(0.25, 4.0);
        config.map_style.outline = bool_field(o, "show_outline", true);
        config.map_style.fancy = bool_field(o, "fancy", true);
        config.map_style.show_self_head = bool_field(o, "show_self_head", true);
        config.map_style.show_room_labels = bool_field(o, "show_room_labels", true);
        config.map_style.hide_checkmarks = bool_field(o, "hide_checkmarks", true);
    }
    if let Some(o) = value
        .get("health_mana")
        .and_then(serde_json::Value::as_object)
    {
        let number = |name: &str, default: f32| {
            o.get(name)
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite())
                .map(|value| value as f32)
                .unwrap_or(default)
        };
        config.health_mana.enabled = bool_field(o, "enabled", true);
        config.health_mana.show_stats = bool_field(o, "show_stats", true);
        config.health_mana.x = number("x", 0.0);
        config.health_mana.y = number("y", 0.0);
        config.health_mana.scale = number("scale", 1.0).clamp(0.25, 4.0);
    }
    if let Some(o) = value.get("hud").and_then(serde_json::Value::as_object) {
        config.speed_hud = bool_field(o, "speed_hud", true);
        config.held_item_hud = bool_field(o, "held_item_hud", true);
        config.armor_hud = bool_field(o, "armor_hud", true);
        config.equipment_hud = bool_field(o, "equipment_hud", false);
    }
    if let Some(o) = value
        .get("render_filters")
        .and_then(serde_json::Value::as_object)
    {
        config.filters.explosion = bool_field(o, "explosion_particles", true);
        config.filters.block_break = bool_field(o, "block_break_particles", true);
        config.filters.crop_drop = bool_field(o, "crop_drop_particles", true);
        config.filters.block_drop = bool_field(o, "block_drop_particles", true);
        config.filters.lightning = bool_field(o, "lightning", true);
        config.filters.falling_blocks = bool_field(o, "falling_blocks", true);
        config.filters.xp = bool_field(o, "xp_orbs", true);
        config.filters.fire = bool_field(o, "fire_overlay", true);
        config.filters.dead = bool_field(o, "dead_mobs", true);
    }
    if let Some(o) = value
        .get("waypoints")
        .and_then(serde_json::Value::as_object)
    {
        config.waypoints.enabled = bool_field(o, "enabled", true);
        config.waypoints.radius = o
            .get("render_radius")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(64.0);
        config.waypoints.test_at_spawn = bool_field(o, "test_waypoint_at_spawn", false);
        config.waypoints.only_in_valid_zones = bool_field(o, "only_in_valid_zones", true);
        if let Some(a) = o
            .get("filter_categories")
            .and_then(serde_json::Value::as_array)
        {
            config.waypoints.categories = a
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
        }
        config.waypoints.through_walls = bool_field(o, "through_walls", true);
        config.waypoints.mode = o
            .get("mode")
            .and_then(serde_json::Value::as_str)
            .filter(|mode| matches!(*mode, "secrets" | "clear"))
            .unwrap_or("secrets")
            .to_owned();
        config.waypoints.auto_hide_found = bool_field(o, "auto_hide_found", true);
    }
    if let Some(o) = value
        .get("entity_glow")
        .and_then(serde_json::Value::as_object)
    {
        config.star_mobs = bool_field(o, "dungeon_star_mobs", true);
        config.slayer_bosses = bool_field(o, "slayer_bosses", true);
        config.player_classes = bool_field(o, "player_class_glow", true);
        config.strict_dungeon_stars = bool_field(o, "strict_dungeon_stars", true);
    }
    if let Some(o) = value
        .get("dungeon_features")
        .and_then(serde_json::Value::as_object)
    {
        config.room_analysis = bool_field(o, "room_analysis", true);
        config.dungeon_star_scan = bool_field(o, "starred_mobs", true);
        config.dungeon_secrets = bool_field(o, "secrets", true);
        config.highlight_secret_bats = bool_field(o, "highlight_secret_bats", true);
        config.highlight_hidden_mobs = bool_field(o, "highlight_hidden_mobs", true);
        config.dungeon_minimap = bool_field(o, "minimap", true);
        config.professor_timers = bool_field(o, "professor_timers", true);
        config.professor_health = bool_field(o, "professor_health", true);
        config.livid_colors = bool_field(o, "livid_colors", true);
        config.goldor_waypoints = bool_field(o, "goldor_waypoints", true);
        config.dragon_timer = bool_field(o, "dragon_timer", true);
        config.dragon_boxes = bool_field(o, "dragon_boxes", true);
        config.dragon_tracer = bool_field(o, "dragon_tracer", true);
        config.dragon_health = bool_field(o, "dragon_health", true);
        config.room_prediction = bool_field(o, "room_prediction", true);
        config.teammate_missing_alert = bool_field(o, "teammate_missing_alert", true);
    }
    if let Some(o) = value
        .get("puzzle_solvers")
        .and_then(serde_json::Value::as_object)
    {
        config.puzzle_blaze = bool_field(o, "blaze", true);
        config.puzzle_three_weirdos = bool_field(o, "three_weirdos", true);
        config.puzzle_tic_tac_toe = bool_field(o, "tic_tac_toe", true);
        config.puzzle_boulder = bool_field(o, "boulder", true);
        config.puzzle_creeper_beams = bool_field(o, "creeper_beams", true);
        config.puzzle_quiz = bool_field(o, "quiz", true);
        config.puzzle_ice_fill = bool_field(o, "ice_fill", true);
        config.puzzle_ice_path = bool_field(o, "ice_path", false);
        config.puzzle_water_board = bool_field(o, "water_board", true);
        config.puzzle_teleport_maze = bool_field(o, "teleport_maze", true);
    }
    if let Some(o) = value
        .get("dungeon_features")
        .and_then(serde_json::Value::as_object)
    {
        config.terminal_solvers = bool_field(o, "terminal_solvers", true);
        config.dungeon_alerts = bool_field(o, "alerts", true);
        config.run_timers = bool_field(o, "run_timers", true);
    }
    if let Some(aliases) = value
        .get("core_aliases")
        .and_then(serde_json::Value::as_object)
    {
        for (hash, entry) in aliases {
            let Some((hash, room)) = hash.parse::<i32>().ok().zip(
                entry
                    .get("room")
                    .and_then(serde_json::Value::as_str)
                    .filter(|_| {
                        entry.get("validated").and_then(serde_json::Value::as_bool) == Some(true)
                    }),
            ) else {
                continue;
            };
            config.core_aliases.insert(hash, room.to_owned());
        }
    }
    HIDE_BLOCK_PARTICLES.store(config.filters.block_break, Ordering::Relaxed);
    config
}

fn load_rooms(host: &dyn ClientHost, aliases: &HashMap<i32, String>) -> Vec<RoomInfo> {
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

fn apply_core_aliases(rooms: &mut [RoomInfo], aliases: &HashMap<i32, String>) {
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

fn load_points(host: &dyn ClientHost, mode: &str) -> Vec<Point> {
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
                            "CHEST" | "ITEM" | "ESSENCE" | "BAT" | "CRYPT" | "REDSTONE_KEY"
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

fn room_key(name: &str) -> String {
    name.chars()
        .filter(|ch| !matches!(ch, ' ' | '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn point_room_matches(point: &Point, room: &str) -> bool {
    point.room == room || room_key(&point.room) == room_key(room)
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

fn waypoint_key(point: &Point) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        point.room, point.x, point.y, point.z, point.category
    )
}

fn hide_secret_near(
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
                && matches!(
                    point.category.as_str(),
                    "CHEST" | "ITEM" | "ESSENCE" | "BAT" | "CRYPT" | "PRINCE" | "REDSTONE_KEY"
                )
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

fn hide_chest_or_essence_near(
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

fn entity_in_projection(position: [f64; 3], projection: &RoomProjection) -> bool {
    projection.tiles.iter().any(|(room_x, room_z)| {
        position[0] >= dungeon_origin(*room_x) as f64
            && position[0] < dungeon_origin(*room_x) as f64 + 32.0
            && position[2] >= dungeon_origin(*room_z) as f64
            && position[2] < dungeon_origin(*room_z) as f64 + 32.0
    })
}

fn projection_entity_bounds(projection: &RoomProjection) -> ([f64; 3], [f64; 3]) {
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

fn refresh_projection_terracotta(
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

// The clay determines which physical corner to choose. The Skyblocker
// waypoint anchor is that room corner, never the clay block itself.
fn physical_corner(room: &RoomProjection, clay: [i32; 3]) -> u8 {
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

fn set_physical_corner(room: &mut RoomProjection) {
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

fn junction_kind(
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

fn door_passable(opening: [bool; 3]) -> bool {
    opening.windows(2).any(|pair| pair[0] && pair[1])
}

fn scan_doors(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    room: &RoomProjection,
    keys: &DungeonKeys,
) -> HashMap<[i32; 3], &'static str> {
    let mut doors = HashMap::new();
    for &tile in &room.tiles {
        for next in [
            (tile.0 + 1, tile.1),
            (tile.0 - 1, tile.1),
            (tile.0, tile.1 + 1),
            (tile.0, tile.1 - 1),
        ] {
            let x = (dungeon_center(tile.0) + dungeon_center(next.0)) / 2;
            let z = (dungeon_center(tile.1) + dungeon_center(next.1)) / 2;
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
    }
    doors
}

fn fairy_room_door(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    room: &RoomProjection,
    rooms: &[RoomInfo],
    doors: &HashMap<[i32; 3], &'static str>,
) -> Option<[i32; 3]> {
    for &tile in &room.tiles {
        for next in [
            (tile.0 + 1, tile.1),
            (tile.0 - 1, tile.1),
            (tile.0, tile.1 + 1),
            (tile.0, tile.1 - 1),
        ] {
            let x = (dungeon_center(tile.0) + dungeon_center(next.0)) / 2;
            let z = (dungeon_center(tile.1) + dungeon_center(next.1)) / 2;
            let Some(scan) = scan_core(host, level, dungeon_center(next.0), dungeon_center(next.1))
            else {
                continue;
            };
            if rooms.iter().any(|candidate| {
                candidate.name.to_ascii_lowercase().contains("fairy")
                    && room_tile_matches(candidate, scan.hash, scan.legacy_hash)
            }) {
                let position = [x, 69, z];
                if doors.contains_key(&position) {
                    return Some(position);
                }
            }
        }
    }
    None
}

fn door_color(state: &str) -> u32 {
    match state {
        "wither_ready" | "blood_ready" => 0xff00e676,
        "fairy_entry" => 0xffff66cc,
        _ => 0xffff1744,
    }
}

fn door_bounds([x, y, z]: [i32; 3]) -> ([f64; 3], [f64; 3]) {
    // x/z at a tile boundary is the axis of travel; widen perpendicular
    // to it by two blocks on either side of the detected center column.
    if (x + 200).rem_euclid(32) == 31 {
        (
            [x as f64, y as f64, (z - 2) as f64],
            [(x + 1) as f64, 74.0, (z + 3) as f64],
        )
    } else {
        (
            [(x - 2) as f64, y as f64, z as f64],
            [(x + 3) as f64, 74.0, (z + 1) as f64],
        )
    }
}

fn refresh_projection_tiles(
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

fn room_tile_matches(room: &RoomInfo, hash: i32, legacy_hash: i32) -> bool {
    room.cores
        .iter()
        .any(|known| *known == hash || *known == legacy_hash)
}

// Without Odin's map pixels an incomplete shape can have several placements.
// Return every placement consistent with the currently scanned tile set.
fn possible_missing_tiles(room: &RoomInfo, found: &HashSet<(i32, i32)>) -> Vec<Vec<(i32, i32)>> {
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

fn room_tile_count(room: &RoomInfo) -> usize {
    if room.shape == "L" {
        3
    } else {
        (room.width / 32 * room.height / 32) as usize
    }
}

// On Horizon's client `host.living` only resolves the local player (API 382).
// Use tracked entity kinds, rather than silently filtering all dungeon mobs.
fn dungeon_mob_kind(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie"
            | "minecraft:skeleton"
            | "minecraft:player"
            | "minecraft:wither_skeleton"
            | "minecraft:blaze"
            | "minecraft:spider"
            | "minecraft:cave_spider"
            | "minecraft:creeper"
            | "minecraft:enderman"
            | "minecraft:slime"
            | "minecraft:silverfish"
            | "minecraft:witch"
            | "minecraft:guardian"
            | "minecraft:elder_guardian"
            | "minecraft:piglin"
            | "minecraft:zombified_piglin"
            | "minecraft:iron_golem"
            | "minecraft:wither"
            | "minecraft:giant"
            | "minecraft:bat"
    )
}

fn starred_label_near_mob(mob: [f64; 3], stand: [f64; 3]) -> bool {
    let dx = stand[0] - mob[0];
    let dy = stand[1] - mob[1];
    let dz = stand[2] - mob[2];
    (0.0..=2.6).contains(&dy) && dx * dx + dz * dz < 1.2
}

fn unique_starred_mob(stand: [f64; 3], mobs: &[(u32, [f64; 3])]) -> Option<u32> {
    let candidates = |strict| {
        let mut matches = mobs
            .iter()
            .filter_map(|(id, at)| {
                let dx = stand[0] - at[0];
                let dy = stand[1] - at[1];
                let dz = stand[2] - at[2];
                let xz2 = dx * dx + dz * dz;
                let allowed = if strict {
                    starred_label_near_mob(*at, stand)
                } else {
                    xz2 <= 36.0 && dy.abs() <= 4.0
                };
                allowed.then_some((*id, xz2 + dy * dy))
            })
            .collect::<Vec<_>>();
        matches.sort_by(|a, b| a.1.total_cmp(&b.1));
        matches
    };
    let strict = candidates(true);
    let matches = if strict.is_empty() {
        candidates(false)
    } else {
        strict
    };
    let (id, distance) = *matches.first()?;
    // At 6 blocks the marker can belong to another moving miniboss.
    // Refuse to associate it when another living target is comparably close.
    (matches
        .get(1)
        .is_none_or(|second| second.1 - distance > 1.0))
    .then_some(id)
}

fn projection_complete(projection: &RoomProjection, rooms: &[RoomInfo]) -> bool {
    projection.terracotta_found
        && rooms
            .iter()
            .find(|room| room.name == projection.room)
            .is_some_and(|room| {
                projection.tiles.len() >= room_tile_count(room)
                    || (room_tile_count(room) > 1 && !projection.tiles.is_empty())
            })
}

fn needs_tile_refresh(projection: &RoomProjection, rooms: &[RoomInfo]) -> bool {
    rooms
        .iter()
        .find(|room| room.name == projection.room)
        .is_some_and(|room| projection.tiles.len() < room_tile_count(room))
}

fn scan_starred_entities(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    player: [f64; 3],
) -> (usize, usize, usize, HashSet<u32>) {
    let _timer = PhaseTimer::start(4);
    let local_id = host.local_player().map(|player| player.entity().id());
    // This is a player-local dungeon scan, independent of room identification,
    // blue terracotta and the waypoint dataset.
    let min = [player[0] - 48.0, player[1] - 32.0, player[2] - 48.0];
    let max = [player[0] + 48.0, player[1] + 32.0, player[2] + 48.0];
    let Some(entities) = level.entities_in(host, min, max) else {
        return (0, 0, 0, HashSet::new());
    };
    let stands = entities
        .iter()
        .filter_map(|entity| {
            if entity.kind(host)?.id(host) != "minecraft:armor_stand" {
                return None;
            }
            Some((entity.position(host)?, entity.name(host)?.contains('✯')))
        })
        .collect::<Vec<_>>();
    let stand_count = stands.iter().filter(|(_, star)| *star).count();
    let mobs = entities
        .into_iter()
        .filter(|entity| {
            Some(entity.id()) != local_id
                && entity
                    .kind(host)
                    .is_some_and(|kind| dungeon_mob_kind(&kind.id(host)))
        })
        .filter_map(|mob| Some((mob.id(), mob.position(host)?)))
        .collect::<Vec<_>>();
    let candidate_count = stands
        .iter()
        .filter(|(_, star)| *star)
        .map(|(stand, _)| {
            mobs.iter()
                .filter(|(_, at)| {
                    let dx = stand[0] - at[0];
                    let dz = stand[2] - at[2];
                    dx * dx + dz * dz <= 36.0 && (stand[1] - at[1]).abs() <= 4.0
                })
                .count()
        })
        .sum();
    let result = stands
        .iter()
        .filter(|(_, star)| *star)
        .filter_map(|(at, _)| unique_starred_mob(*at, &mobs))
        .collect();
    (stand_count, mobs.len(), candidate_count, result)
}

// Odin BlazeSolver.getBlaze uses
// `^\[Lv+\d+] \ue07c Blaze [\d,]+/([\d,]+)\u2764$`: the health used for
// ordering is the maximum HP after '/', not the current HP before it.
fn blaze_decimal_group(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || character == ',')
}

fn blaze_max_health(name: &str) -> Option<u32> {
    // Odin blazeHealthRegex:
    // ^\[Lv+\d+] \ue07c Blaze [\d,]+/([\d,]+)❤$
    let rest = name.strip_prefix("[Lv")?;
    let close = rest.find(']')?;
    let level = &rest[..close];
    let mut level_chars = level.chars().peekable();
    while level_chars.peek() == Some(&'v') {
        level_chars.next();
    }
    let digits = level_chars.collect::<String>();
    if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    let body = rest[close + 1..].strip_prefix(" \u{e07c} Blaze ")?;
    let (current, max_with_heart) = body.split_once('/')?;
    if !blaze_decimal_group(current) {
        return None;
    }
    let max = max_with_heart.strip_suffix('❤')?;
    if !blaze_decimal_group(max) {
        return None;
    }
    max.replace(',', "").parse::<u32>().ok()
}

// Odin BlazeSolver.getBlaze: descending max HP in Lower Blaze, ascending
// max HP in Higher Blaze. The label is an ArmorStand.
fn sort_blazes<T>(room: &str, blazes: &mut [(u32, T)]) {
    if room == "Lower Blaze" {
        blazes.sort_by(|a, b| b.0.cmp(&a.0));
    } else {
        blazes.sort_by(|a, b| a.0.cmp(&b.0));
    }
}

fn blaze_stands(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    room: &RoomProjection,
) -> Vec<mod_api::EntityRef> {
    if room.room != "Lower Blaze" && room.room != "Higher Blaze" {
        return Vec::new();
    }
    let (min, max) = projection_entity_bounds(room);
    let Some(entities) = level.entities_in(host, min, max) else {
        return Vec::new();
    };
    let mut blazes = entities
        .into_iter()
        .filter_map(|entity| {
            if entity.kind(host)?.id(host) != "minecraft:armor_stand"
                || !entity_in_projection(entity.position(host)?, room)
            {
                return None;
            }
            let name = clean_zone_text(&entity.name(host)?);
            let health = blaze_max_health(&name)?;
            Some((health, entity))
        })
        .collect::<Vec<_>>();
    sort_blazes(&room.room, &mut blazes);
    blazes.into_iter().map(|(_, entity)| entity).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WeirdoClue {
    Correct,
    Wrong,
    Irrelevant,
}

struct WeirdoPattern {
    prefix: &'static str,
    suffix: &'static str,
    wildcard: bool,
    optional_period: bool,
}

impl WeirdoPattern {
    const fn exact(text: &'static str) -> Self {
        Self {
            prefix: text,
            suffix: "",
            wildcard: false,
            optional_period: false,
        }
    }

    const fn optional_period(text: &'static str) -> Self {
        Self {
            prefix: text,
            suffix: "",
            wildcard: false,
            optional_period: true,
        }
    }

    const fn wildcard(prefix: &'static str, suffix: &'static str, optional_period: bool) -> Self {
        Self {
            prefix,
            suffix,
            wildcard: true,
            optional_period,
        }
    }
}

// Odin WeirdosSolver.solutions, kept in the same order and with the same
// trailing `.?' semantics as the Java Regex literals.
const WEIRDO_CORRECT_PATTERNS: &[WeirdoPattern] = &[
    WeirdoPattern::exact("The reward is not in my chest!"),
    WeirdoPattern::wildcard(
        "At least one of them is lying, and the reward is not in ",
        "'s chest",
        true,
    ),
    WeirdoPattern::optional_period(
        "My chest doesn't have the reward. We are all telling the truth",
    ),
    WeirdoPattern::exact("My chest has the reward and I'm telling the truth!"),
    WeirdoPattern::optional_period("The reward isn't in any of our chests"),
    WeirdoPattern::wildcard(
        "Both of them are telling the truth. Also, ",
        " has the reward in their chest",
        true,
    ),
];

// Odin WeirdosSolver.wrong.
const WEIRDO_WRONG_PATTERNS: &[WeirdoPattern] = &[
    WeirdoPattern::exact("One of us is telling the truth!"),
    WeirdoPattern::wildcard(
        "They are both telling the truth. The reward isn't in ",
        "'s chest.",
        false,
    ),
    WeirdoPattern::exact("We are all telling the truth!"),
    WeirdoPattern::wildcard(
        "",
        " is telling the truth and the reward is in his chest.",
        false,
    ),
    WeirdoPattern::exact(
        "My chest doesn't have the reward. At least one of the others is telling the truth!",
    ),
    WeirdoPattern::exact("One of the others is lying."),
    WeirdoPattern::wildcard(
        "They are both telling the truth, the reward is in ",
        "'s chest.",
        false,
    ),
    WeirdoPattern::exact("They are both lying, the reward is in my chest!"),
    WeirdoPattern::exact("The reward is in my chest."),
    WeirdoPattern::exact("The reward is not in my chest. They are both lying."),
    WeirdoPattern::wildcard("", " is telling the truth.", false),
    WeirdoPattern::exact("My chest has the reward."),
];

// Odin PuzzleSolvers: `\[NPC] (.+): (.+).?`.
fn parse_npc_message(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim().strip_prefix("[NPC] ")?;
    let (npc, message) = rest.rsplit_once(": ")?;
    let npc = npc.trim();
    if npc.is_empty() || message.is_empty() {
        return None;
    }
    Some((npc, message))
}

fn matches_weirdo_pattern(pattern: &WeirdoPattern, message: &str) -> bool {
    match_weirdo_core(pattern, message)
        || (pattern.optional_period
            && message
                .strip_suffix('.')
                .is_some_and(|without_period| match_weirdo_core(pattern, without_period)))
}

fn match_weirdo_core(pattern: &WeirdoPattern, message: &str) -> bool {
    if pattern.wildcard {
        message.len() > pattern.prefix.len() + pattern.suffix.len()
            && message.starts_with(pattern.prefix)
            && message.ends_with(pattern.suffix)
    } else {
        message.len() == pattern.prefix.len() + pattern.suffix.len()
            && message.starts_with(pattern.prefix)
            && message.ends_with(pattern.suffix)
    }
}

fn classify_weirdo_message(message: &str) -> WeirdoClue {
    if WEIRDO_CORRECT_PATTERNS
        .iter()
        .any(|pattern| matches_weirdo_pattern(pattern, message))
    {
        WeirdoClue::Correct
    } else if WEIRDO_WRONG_PATTERNS
        .iter()
        .any(|pattern| matches_weirdo_pattern(pattern, message))
    {
        WeirdoClue::Wrong
    } else {
        WeirdoClue::Irrelevant
    }
}

// Odin WeirdosSolver builds BlockPos((int)npc.x - 1, 69, (int)npc.z - 1),
// converts it to room-relative coordinates, offsets X by +1, then converts
// back to real coordinates. The net world offset is the room rotation applied
// to (1, 0), matching relative_to_actual(1, 0, rotation, 0, 0).
fn weirdo_chest_position(npc_position: [f64; 3], rotation: u8) -> Option<[i32; 3]> {
    if !npc_position.iter().all(|coordinate| coordinate.is_finite()) {
        return None;
    }
    let (dx, dz) = match rotation {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        3 => (0, -1),
        _ => return None,
    };
    let x = npc_position[0] as i32 - 1 + dx;
    let z = npc_position[2] as i32 - 1 + dz;
    Some([x, 69, z])
}

fn projection_scope(projection: &RoomProjection) -> Option<(i32, i32)> {
    projection.tiles.iter().min().copied()
}

fn invalidate_weirdos_scope(
    state: &mut WeirdosState,
    room: Option<&str>,
    scope: Option<(i32, i32)>,
) {
    if room != Some("Three Weirdos") || scope.is_none() {
        *state = WeirdosState::default();
    } else if state.scope.is_some() && state.scope != scope {
        *state = WeirdosState::default();
    }
}

fn record_weirdo_clue(
    state: &mut WeirdosState,
    scope: (i32, i32),
    position: Option<[i32; 3]>,
    clue: WeirdoClue,
) {
    if state.scope != Some(scope) {
        *state = WeirdosState::default();
        state.scope = Some(scope);
    }
    if clue == WeirdoClue::Irrelevant || state.conflict {
        return;
    }
    let Some(position) = position else {
        if state.status == SolverStatus::Unknown {
            state.status = SolverStatus::InsufficientEvidence;
        }
        return;
    };
    match clue {
        WeirdoClue::Correct => {
            if state.correct.is_some_and(|existing| existing != position)
                || state.wrong.contains(&position)
            {
                // Contradictory evidence: never present either chest as certain.
                state.conflict = true;
                state.status = SolverStatus::InsufficientEvidence;
                state.correct = None;
                state.wrong.clear();
                return;
            }
            state.correct = Some(position);
            state.status = SolverStatus::Suggested;
        }
        WeirdoClue::Wrong => {
            if state.correct == Some(position) {
                state.conflict = true;
                state.status = SolverStatus::InsufficientEvidence;
                state.correct = None;
                state.wrong.clear();
                return;
            }
            state.wrong.insert(position);
            state.status = SolverStatus::Suggested;
        }
        WeirdoClue::Irrelevant => {}
    }
}

fn handle_weirdo_npc_message(host: &dyn ClientHost, state: &State, npc: &str, message: &str) {
    let clue = classify_weirdo_message(message);
    if clue == WeirdoClue::Irrelevant {
        return;
    }
    if !state.zone.lock().unwrap().in_catacombs {
        return;
    }
    let projection = state.projection.lock().unwrap().clone();
    let detected_room = state.room_detection.lock().unwrap().room.clone();
    let room = projection
        .as_ref()
        .map(|projection| projection.room.as_str())
        .or(detected_room.as_deref());
    if room != Some("Three Weirdos") {
        return;
    }
    let player_tile = host
        .local_player()
        .and_then(|player| player.entity().position(host))
        .map(|position| (dungeon_tile(position[0]), dungeon_tile(position[2])));
    let scope = projection
        .as_ref()
        .and_then(projection_scope)
        .or(player_tile);
    let Some(scope) = scope else {
        return;
    };
    let position = projection.as_ref().and_then(|projection| {
        if !projection.terracotta_found {
            return None;
        }
        let level = host.level("minecraft:overworld")?;
        let (min, max) = projection_entity_bounds(projection);
        let matching = level
            .entities_in(host, min, max)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|entity| {
                if entity.kind(host)?.id(host) != "minecraft:armor_stand" {
                    return None;
                }
                let position = entity.position(host)?;
                if !entity_in_projection(position, projection) {
                    return None;
                }
                if clean_zone_text(&entity.name(host)?) != npc {
                    return None;
                }
                Some(position)
            })
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return None;
        }
        let chest = weirdo_chest_position(matching[0], projection.rotation)?;
        let center = [
            chest[0] as f64 + 0.5,
            chest[1] as f64 + 0.5,
            chest[2] as f64 + 0.5,
        ];
        if !entity_in_projection(center, projection) {
            return None;
        }
        let id = level
            .block(host, chest)
            .and_then(mod_api::__private::block_key_id)?;
        (id == "minecraft:chest" || id == "minecraft:trapped_chest").then_some(chest)
    });
    record_weirdo_clue(&mut state.weirdos.lock().unwrap(), scope, position, clue);
}

fn boulder_solutions() -> &'static HashMap<String, Vec<[i32; 4]>> {
    static SOLUTIONS: OnceLock<HashMap<String, Vec<[i32; 4]>>> = OnceLock::new();
    SOLUTIONS.get_or_init(|| {
        let parsed: HashMap<String, Vec<Vec<i32>>> =
            serde_json::from_str(include_str!("../data/skyblock_core/boulder_solutions.json"))
                .unwrap_or_default();
        parsed
            .into_iter()
            .filter_map(|(grid, steps)| {
                let steps = steps
                    .into_iter()
                    .filter_map(|step| match step.as_slice() {
                        [render_x, render_z, click_x, click_z] => {
                            Some([*render_x, *render_z, *click_x, *click_z])
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                Some((grid, steps))
            })
            .collect()
    })
}

fn creeper_beams_pairs() -> &'static [[i32; 6]] {
    static PAIRS: OnceLock<Vec<[i32; 6]>> = OnceLock::new();
    PAIRS
        .get_or_init(|| {
            let parsed: Vec<Vec<i32>> = serde_json::from_str(include_str!(
                "../data/skyblock_core/creeper_beams_solutions.json"
            ))
            .unwrap_or_default();
            parsed
                .into_iter()
                .filter_map(|row| match row.as_slice() {
                    [x1, y1, z1, x2, y2, z2] => Some([*x1, *y1, *z1, *x2, *y2, *z2]),
                    _ => None,
                })
                .collect()
        })
        .as_slice()
}

fn is_air_block(id: &str) -> bool {
    matches!(
        id,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

fn project_room_block(projection: &RoomProjection, local: [i32; 3]) -> [i32; 3] {
    let (x, z) = project_room_coords(local[0] as f64, local[2] as f64, projection);
    [x.round() as i32, local[1], z.round() as i32]
}

// Odin BoulderSolver: z descends 24..=9 by -3 (outer) and x descends
// 24..=6 by -3 (inner), reading (x, 66, z) and emitting 42 bits.
fn boulder_grid_key(mut block_at: impl FnMut(i32, i32) -> Option<String>) -> Option<String> {
    let mut grid = String::with_capacity(42);
    let mut z = 24;
    loop {
        let mut x = 24;
        loop {
            let id = block_at(x, z)?;
            grid.push(if is_air_block(&id) { '0' } else { '1' });
            if x == 6 {
                break;
            }
            x -= 3;
        }
        if z == 9 {
            break;
        }
        z -= 3;
    }
    Some(grid)
}

fn boulder_steps_for_grid(grid: &str, projection: &RoomProjection) -> Option<Vec<BoulderStep>> {
    let steps = boulder_solutions().get(grid)?;
    let steps = steps
        .iter()
        .map(|&[render_x, render_z, click_x, click_z]| BoulderStep {
            render: project_room_block(projection, [render_x, 65, render_z]),
            click: project_room_block(projection, [click_x, 65, click_z]),
        })
        .collect::<Vec<_>>();
    (!steps.is_empty()).then_some(steps)
}

fn scan_boulder_state(
    host: &dyn ClientHost,
    projection: Option<&RoomProjection>,
    scope: (i32, i32),
) -> BoulderState {
    let mut state = BoulderState {
        scope: Some(scope),
        status: SolverStatus::InsufficientEvidence,
        ..BoulderState::default()
    };
    let Some(projection) =
        projection.filter(|projection| projection.room == "Boulder" && projection.terracotta_found)
    else {
        return state;
    };
    let Some(level) = host.level("minecraft:overworld") else {
        return state;
    };
    let Some(grid) = boulder_grid_key(|x, z| {
        let pos = project_room_block(projection, [x, 66, z]);
        level
            .block(host, pos)
            .and_then(mod_api::__private::block_key_id)
            .map(str::to_owned)
    }) else {
        return state;
    };
    state.grid = grid.clone();
    let Some(steps) = boulder_steps_for_grid(&grid, projection) else {
        return state;
    };
    state.steps = steps;
    state.status = SolverStatus::Suggested;
    state
}

fn consume_boulder_click(state: &mut BoulderState, clicked: [i32; 3]) {
    if state.status != SolverStatus::Suggested {
        return;
    }
    if let Some(index) = state.steps.iter().position(|step| step.click == clicked) {
        state.steps.remove(index);
    }
}

fn invalidate_boulder_scope(
    state: &mut BoulderState,
    room: Option<&str>,
    scope: Option<(i32, i32)>,
) {
    if room != Some("Boulder") || scope.is_none() {
        *state = BoulderState::default();
    } else if state.scope.is_some() && state.scope != scope {
        *state = BoulderState::default();
    }
}

// Odin Colors constants used by BeamsSolver, in order.
const BEAMS_COLORS: [u32; 8] = [
    0xffff_aa00, // MINECRAFT_GOLD
    0xff55_ff55, // MINECRAFT_GREEN
    0xffff_55ff, // MINECRAFT_LIGHT_PURPLE
    0xff00_aaaa, // MINECRAFT_DARK_AQUA
    0xffff_ff55, // MINECRAFT_YELLOW
    0xffaa_0000, // MINECRAFT_DARK_RED
    0xffff_ffff, // WHITE
    0xffaa_00aa, // MINECRAFT_DARK_PURPLE
];

fn beam_color(index: usize) -> u32 {
    BEAMS_COLORS[index % BEAMS_COLORS.len()]
}

fn beam_pairs(
    projection: &RoomProjection,
    pairs: &[[i32; 6]],
    mut block_at: impl FnMut([i32; 3]) -> Option<String>,
) -> Option<Vec<BeamPair>> {
    let mut result = Vec::new();
    // Odin stores pairs in a map keyed by the first BlockPos: a later
    // duplicate pair overwrites the earlier one and its cyclic color.
    let mut slots = HashMap::<[i32; 3], usize>::new();
    for (index, pair) in pairs.iter().enumerate() {
        let first = project_room_block(projection, [pair[0], pair[1], pair[2]]);
        let first_id = block_at(first)?;
        let second = project_room_block(projection, [pair[3], pair[4], pair[5]]);
        let second_id = block_at(second)?;
        if first_id != "minecraft:sea_lantern" || second_id != "minecraft:sea_lantern" {
            continue;
        }
        let entry = BeamPair {
            first,
            second,
            color: beam_color(index),
        };
        if let Some(&slot) = slots.get(&first) {
            result[slot] = entry;
        } else {
            slots.insert(first, result.len());
            result.push(entry);
        }
    }
    Some(result)
}

fn scan_beams_state(
    host: &dyn ClientHost,
    projection: Option<&RoomProjection>,
    scope: (i32, i32),
) -> BeamsState {
    let mut state = BeamsState {
        scope: Some(scope),
        status: SolverStatus::InsufficientEvidence,
        ..BeamsState::default()
    };
    let Some(projection) = projection
        .filter(|projection| projection.room == "Creeper Beams" && projection.terracotta_found)
    else {
        return state;
    };
    let Some(level) = host.level("minecraft:overworld") else {
        return state;
    };
    let Some(pairs) = beam_pairs(projection, creeper_beams_pairs(), |pos| {
        level
            .block(host, pos)
            .and_then(mod_api::__private::block_key_id)
            .map(str::to_owned)
    }) else {
        return state;
    };
    let chest_pos = project_room_block(projection, [15, 69, 15]);
    state.chest_found = level
        .block(host, chest_pos)
        .and_then(mod_api::__private::block_key_id)
        .as_deref()
        == Some("minecraft:chest");
    if !pairs.is_empty() {
        state.status = SolverStatus::Suggested;
    }
    state.pairs = pairs;
    state
}

fn invalidate_beams_scope(state: &mut BeamsState, room: Option<&str>, scope: Option<(i32, i32)>) {
    if room != Some("Creeper Beams") || scope.is_none() {
        *state = BeamsState::default();
    } else if state.scope.is_some() && state.scope != scope {
        *state = BeamsState::default();
    }
}

fn boulder_render_step(state: &BoulderState) -> Option<BoulderStep> {
    (state.status == SolverStatus::Suggested)
        .then(|| state.steps.first().copied())
        .flatten()
}

fn beams_render_pairs(state: &BeamsState) -> Option<&[BeamPair]> {
    (state.status == SolverStatus::Suggested && !state.chest_found).then(|| state.pairs.as_slice())
}

fn add_tic_tac_toe_move(
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
    [x, y, z]: [i32; 3],
) {
    let first_line = lines.len();
    let first_quad = quads.len();
    add_box(
        lines,
        quads,
        [x as f64, y as f64, z as f64],
        [x as f64 + 1.0, y as f64 + 1.0, z as f64 + 1.0],
        0xff00ff00,
        WorldDepth::ThroughWalls,
    );
    for line in &mut lines[first_line..] {
        line.width = 5.0;
    }
    for quad in &mut quads[first_quad..] {
        quad.color = 0x8000ff00;
    }
}

fn tic_tac_toe_map_player(colors: &[u8]) -> Option<u8> {
    // Skyblocker 6.12.0 reads exactly pixel 8256: X=114, O=33.
    match colors.get(8256).copied()? {
        114 => Some(b'X'),
        33 => Some(b'O'),
        _ => None,
    }
}

fn tic_tac_toe_state_from_frames(
    scope: (i32, i32),
    mut frames: Vec<([i32; 3], u8)>,
) -> TicTacToeState {
    frames.sort_unstable_by_key(|(position, _)| *position);
    frames.dedup_by_key(|(position, _)| *position);
    let positions = frames
        .iter()
        .map(|(position, _)| *position)
        .collect::<Vec<_>>();
    if positions.len() != 9 {
        return TicTacToeState {
            scope: Some(scope),
            status: SolverStatus::InsufficientEvidence,
            frames: positions,
            ..TicTacToeState::default()
        };
    }
    let mut axes = [0usize; 3];
    for axis in 0..3 {
        axes[axis] = positions
            .iter()
            .map(|position| position[axis])
            .collect::<HashSet<_>>()
            .len();
    }
    // The board is vertical: y and one horizontal axis vary; the wall axis
    // remains fixed. Reject other frame layouts rather than guessing a move.
    if axes[1] != 3 || !((axes[0] == 3 && axes[2] == 1) || (axes[0] == 1 && axes[2] == 3)) {
        return TicTacToeState {
            scope: Some(scope),
            status: SolverStatus::InsufficientEvidence,
            frames: positions,
            ..TicTacToeState::default()
        };
    }
    let column_axis = if axes[0] == 3 { 0 } else { 2 };
    let mut values = [[0i32; 3]; 3];
    for axis in [1, column_axis] {
        let mut unique = positions
            .iter()
            .map(|position| position[axis])
            .collect::<Vec<_>>();
        unique.sort_unstable();
        unique.dedup();
        for (index, value) in unique.into_iter().enumerate() {
            values[axis][index] = value;
        }
    }
    if frames
        .iter()
        .any(|(_, player)| !matches!(player, 0 | b'X' | b'O'))
    {
        return TicTacToeState {
            scope: Some(scope),
            status: SolverStatus::InsufficientEvidence,
            frames: positions,
            ..TicTacToeState::default()
        };
    }
    let mut board = [0xffu8; 9];
    for (position, player) in &frames {
        let Some(row) = (0..3).find(|&index| values[1][2 - index] == position[1]) else {
            continue;
        };
        let Some(column) =
            (0..3).find(|&index| values[column_axis][index] == position[column_axis])
        else {
            continue;
        };
        let index = row * 3 + column;
        if board[index] != 0xff {
            return TicTacToeState {
                scope: Some(scope),
                status: SolverStatus::InsufficientEvidence,
                frames: positions,
                ..TicTacToeState::default()
            };
        }
        board[index] = match player {
            b'X' => b'X',
            b'O' => b'O',
            _ => 0,
        };
    }
    if board.contains(&0xff) {
        return TicTacToeState {
            scope: Some(scope),
            status: SolverStatus::InsufficientEvidence,
            frames: positions,
            ..TicTacToeState::default()
        };
    }
    let x_count = board.iter().filter(|&&cell| cell == b'X').count();
    let o_count = board.iter().filter(|&&cell| cell == b'O').count();
    if x_count != o_count + 1 || ttt_won(&board, b'X') || ttt_won(&board, b'O') {
        return TicTacToeState {
            scope: Some(scope),
            status: SolverStatus::InsufficientEvidence,
            frames: positions,
            board,
            ..TicTacToeState::default()
        };
    }
    let best_indices = ttt_best_moves(board);
    let best_moves = best_indices
        .iter()
        .filter_map(|&index| {
            let row = index / 3;
            let column = index % 3;
            frames.iter().find_map(|(position, _)| {
                (position[1] == values[1][2 - row]
                    && position[column_axis] == values[column_axis][column])
                    .then_some(*position)
            })
        })
        .collect::<Vec<_>>();
    TicTacToeState {
        scope: Some(scope),
        status: if best_moves.is_empty() {
            SolverStatus::InsufficientEvidence
        } else {
            SolverStatus::Suggested
        },
        frames: positions,
        board,
        best_moves,
    }
}

fn scan_tic_tac_toe_state(
    host: &dyn ClientHost,
    projection: Option<&RoomProjection>,
    scope: (i32, i32),
) -> TicTacToeState {
    let unavailable = TicTacToeState {
        scope: Some(scope),
        status: SolverStatus::InsufficientEvidence,
        ..TicTacToeState::default()
    };
    let Some(projection) = projection.filter(|p| p.terracotta_found && p.room == "Tic Tac Toe")
    else {
        return unavailable;
    };
    let snapshots = TIC_TAC_TOE_FRAMES.lock().unwrap();
    let Some(snapshot) = snapshots.as_ref().filter(|s| {
        Some(s.level) == dungeon_map_level(host) && s.observed.elapsed() < Duration::from_secs(1)
    }) else {
        return unavailable;
    };
    tic_tac_toe_state_from_maps(scope, projection, &snapshot.frames)
}

fn tic_tac_toe_state_from_maps(
    scope: (i32, i32),
    projection: &RoomProjection,
    maps: &[([i32; 3], Option<u8>)],
) -> TicTacToeState {
    // Skyblocker: relative x=8, y=72-row, z=17-column. Only played
    // squares have framed maps; never require nine map-bearing frames.
    let mut frames = Vec::with_capacity(9);
    for row in 0..3 {
        for column in 0..3 {
            let (x, z) = project_room_coords(8.0, (17 - column) as f64, projection);
            let position = [x.floor() as i32, 72 - row, z.floor() as i32];
            let matching = maps
                .iter()
                .filter(|(pos, _)| *pos == position)
                .collect::<Vec<_>>();
            let player = match matching.as_slice() {
                [] => 0,
                [(_, Some(114))] => b'X',
                [(_, Some(33))] => b'O',
                _ => 0xff, // Unknown/missing map is not an empty square.
            };
            frames.push((position, player));
        }
    }
    let mut state = tic_tac_toe_state_from_frames(scope, frames.clone());
    // Solve in the reference room-relative row/column order, not world-axis
    // order, so the selected move stays consistent under room rotation.
    if state.status == SolverStatus::Suggested {
        let board: [u8; 9] = std::array::from_fn(|i| frames[i].1);
        state.board = board;
        state.best_moves = ttt_best_moves(board)
            .first()
            .map(|&index| vec![frames[index].0])
            .unwrap_or_default();
    }
    state
}

fn invalidate_tic_tac_toe_scope(
    state: &mut TicTacToeState,
    room: Option<&str>,
    scope: Option<(i32, i32)>,
) {
    if room != Some("Tic Tac Toe") || scope.is_none() {
        *state = TicTacToeState::default();
    } else if state.scope.is_some() && state.scope != scope {
        *state = TicTacToeState::default();
    }
}

const TTT_WIN_LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

fn ttt_won(board: &[u8; 9], player: u8) -> bool {
    TTT_WIN_LINES
        .iter()
        .any(|line| line.iter().all(|&index| board[index] == player))
}

fn ttt_minimax(board: &mut [u8; 9], maximizing: bool, depth: i32) -> i32 {
    ttt_alphabeta(board, maximizing, depth, i32::MIN, i32::MAX)
}

fn ttt_alphabeta(
    board: &mut [u8; 9],
    maximizing: bool,
    depth: i32,
    mut alpha: i32,
    mut beta: i32,
) -> i32 {
    if ttt_won(board, b'O') {
        return 10;
    }
    if ttt_won(board, b'X') {
        return -10;
    }
    let moves = (0..9)
        .filter(|&index| board[index] == 0)
        .collect::<Vec<_>>();
    if moves.is_empty() {
        return 0;
    }
    let mut best = if maximizing { i32::MIN } else { i32::MAX };
    'rows: for row in 0..3 {
        for column in 0..3 {
            let index = row * 3 + column;
            if board[index] != 0 {
                continue;
            }
            board[index] = if maximizing { b'O' } else { b'X' };
            let score = ttt_alphabeta(board, !maximizing, depth + 1, alpha, beta);
            board[index] = 0;
            best = if maximizing {
                best.max(score)
            } else {
                best.min(score)
            };
            if maximizing {
                alpha = alpha.max(best);
            } else {
                beta = beta.min(best);
            }
            if beta <= alpha {
                continue 'rows;
            }
        }
    }
    // Skyblocker TicTacToeUtils.alphabeta applies depth at each non-leaf.
    if maximizing {
        best - depth
    } else {
        best + depth
    }
}

fn ttt_best_moves(board: [u8; 9]) -> Vec<usize> {
    let mut result = Vec::new();
    let mut best = i32::MIN;
    for index in 0..9 {
        if board[index] != 0 {
            continue;
        }
        let mut candidate = board;
        candidate[index] = b'O';
        let score = ttt_minimax(&mut candidate, false, 0);
        if score > best {
            best = score;
            result.clear();
        }
        if score == best {
            result.push(index);
        }
    }
    result
}

/// Finds a Hamiltonian path through the passable cells of an Ice Fill board.
/// The board is supplied by the caller because Horizon exposes block reads,
/// not a puzzle-specific board object.  `true` means passable.
fn ice_fill_path(width: usize, height: usize, passable: &[bool]) -> Option<Vec<(usize, usize)>> {
    if width == 0 || height == 0 || passable.len() != width * height {
        return None;
    }
    let mut path = Vec::new();
    let mut used = vec![false; passable.len()];
    let start = passable.iter().position(|&open| open)?;
    fn visit(
        at: usize,
        width: usize,
        height: usize,
        passable: &[bool],
        used: &mut [bool],
        path: &mut Vec<(usize, usize)>,
        target: usize,
        nodes: &mut usize,
    ) -> bool {
        *nodes = nodes.saturating_add(1);
        if *nodes > 250_000 || path.len() >= 512 {
            return false;
        }
        used[at] = true;
        path.push((at % width, at / width));
        if path.len() == target {
            return true;
        }
        let x = at % width;
        let y = at / width;
        let mut next = [(usize::MAX, usize::MAX); 4];
        if x > 0 {
            next[0] = (x - 1, y);
        }
        if x + 1 < width {
            next[1] = (x + 1, y);
        }
        if y > 0 {
            next[2] = (x, y - 1);
        }
        if y + 1 < height {
            next[3] = (x, y + 1);
        }
        next.sort_by_key(|&(nx, ny)| {
            if nx == usize::MAX {
                usize::MAX
            } else {
                let i = ny * width + nx;
                passable[i] as usize
            }
        });
        for (nx, ny) in next {
            if nx == usize::MAX {
                continue;
            }
            let i = ny * width + nx;
            if passable[i]
                && !used[i]
                && visit(i, width, height, passable, used, path, target, nodes)
            {
                return true;
            }
        }
        used[at] = false;
        path.pop();
        false
    }
    let target = passable.iter().filter(|&&open| open).count();
    if target > 512 {
        return None;
    }
    let mut nodes = 0;
    visit(
        start, width, height, passable, &mut used, &mut path, target, &mut nodes,
    )
    .then_some(path)
}

fn ice_fill_path_between(
    width: usize,
    height: usize,
    passable: &[bool],
    start: (usize, usize),
    end: (usize, usize),
) -> Option<Vec<(usize, usize)>> {
    if width == 0
        || height == 0
        || passable.len() != width * height
        || start.0 >= width
        || start.1 >= height
        || end.0 >= width
        || end.1 >= height
        || !passable[start.1 * width + start.0]
        || !passable[end.1 * width + end.0]
    {
        return None;
    }
    let target = passable.iter().filter(|&&open| open).count();
    let mut used = vec![false; passable.len()];
    let mut path = Vec::with_capacity(target);
    let mut nodes = 0usize;
    fn visit(
        at: usize,
        width: usize,
        height: usize,
        passable: &[bool],
        used: &mut [bool],
        path: &mut Vec<(usize, usize)>,
        target: usize,
        end: usize,
        nodes: &mut usize,
    ) -> bool {
        *nodes = nodes.saturating_add(1);
        if *nodes > 250_000 || path.len() > 512 {
            return false;
        }
        used[at] = true;
        path.push((at % width, at / width));
        if path.len() == target {
            return at == end;
        }
        if at == end {
            used[at] = false;
            path.pop();
            return false;
        }
        let x = at % width;
        let y = at / width;
        let candidates = [
            (x.checked_sub(1), Some(y)),
            (x.checked_add(1).filter(|&value| value < width), Some(y)),
            (Some(x), y.checked_sub(1)),
            (Some(x), y.checked_add(1).filter(|&value| value < height)),
        ];
        for (nx, ny) in candidates {
            let (Some(nx), Some(ny)) = (nx, ny) else {
                continue;
            };
            let next = ny * width + nx;
            if passable[next]
                && !used[next]
                && visit(
                    next, width, height, passable, used, path, target, end, nodes,
                )
            {
                return true;
            }
        }
        used[at] = false;
        path.pop();
        false
    }
    visit(
        start.1 * width + start.0,
        width,
        height,
        passable,
        &mut used,
        &mut path,
        target,
        end.1 * width + end.0,
        &mut nodes,
    )
    .then_some(path)
}

/// Computes a sliding path. A move continues until the next cell is blocked;
/// the final cell is included in the returned path. `open` and `goal` use
/// row-major coordinates and are deliberately independent of world rotation.
fn ice_path_solution(
    width: usize,
    height: usize,
    open: &[bool],
    start: (usize, usize),
    goal: (usize, usize),
) -> Option<Vec<(usize, usize)>> {
    if width == 0
        || height == 0
        || open.len() != width * height
        || start.0 >= width
        || start.1 >= height
        || goal.0 >= width
        || goal.1 >= height
        || !open[start.1 * width + start.0]
        || !open[goal.1 * width + goal.0]
    {
        return None;
    }
    let mut queue = VecDeque::from([start]);
    let mut previous = HashMap::from([(start, None)]);
    while let Some(at) = queue.pop_front() {
        if at == goal {
            let mut result = Vec::new();
            let mut cursor = Some(at);
            while let Some(cell) = cursor {
                result.push(cell);
                cursor = previous[&cell];
            }
            result.reverse();
            return Some(result);
        }
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (at.0 as i32 + dx, at.1 as i32 + dy);
            let (mut nx, mut ny) = (nx, ny);
            if nx < 0
                || ny < 0
                || nx >= width as i32
                || ny >= height as i32
                || !open[ny as usize * width + nx as usize]
            {
                continue;
            }
            while {
                let tx = nx + dx;
                let ty = ny + dy;
                tx >= 0
                    && ty >= 0
                    && tx < width as i32
                    && ty < height as i32
                    && open[ty as usize * width + tx as usize]
            } {
                nx += dx;
                ny += dy;
            }
            let landing = (nx as usize, ny as usize);
            if !previous.contains_key(&landing) {
                previous.insert(landing, Some(at));
                queue.push_back(landing);
            }
        }
    }
    None
}

fn parse_quiz_question(line: &str) -> Option<(String, [String; 3])> {
    let clean = clean_zone_text(line);
    let question_end = clean.find('?')?;
    let question_start = clean[..question_end]
        .rfind(':')
        .map_or(0, |colon| colon + 1);
    let question = clean[question_start..=question_end].trim().to_owned();
    let rest = &clean[question_end + 1..];
    let mut answers = Vec::new();
    for (index, marker) in ['A', 'B', 'C'].iter().enumerate() {
        let start = rest.find(&format!("{marker})"))? + 2;
        let tail = &rest[start..];
        let end = ['A', 'B', 'C'][index + 1..]
            .iter()
            .filter_map(|next| tail.find(&format!("{next})")))
            .min()
            .unwrap_or(tail.len());
        answers.push(tail[..end].trim().trim_matches('|').trim().to_owned());
    }
    (answers.len() == 3).then(|| {
        (
            question,
            [answers.remove(0), answers.remove(0), answers.remove(0)],
        )
    })
}

fn quiz_answer(question: &str) -> Option<&'static str> {
    let q = question.trim().trim_end_matches('?').to_ascii_lowercase();
    match q.as_str() {
        "how many fairy souls are there in the park" => Some("12 fairy souls"),
        "how many fairy souls are there in the hub" => Some("80"),
        "how many fairy souls are there in dungeon hub" => Some("7"),
        "how many fairy souls are there in gold mine" => Some("12"),
        "how many fairy souls are there in the end" => Some("12"),
        "how many fairy souls are there in the spider's den" => Some("19"),
        "how many fairy souls are there in deep caverns" => Some("21"),
        "how many fairy souls are there in the farming islands" => Some("20"),
        "how many fairy souls are there in the crimson isle" => Some("29"),
        "how many fairy souls are there in jerry's workshop" => Some("5"),
        "what is the status of the watcher" => Some("stalker"),
        "what is the status of bonzo" => Some("new necromancer"),
        "what is the status of scarf" => Some("apprentice necromancer"),
        "what is the status of the professor" => Some("professor"),
        "what is the status of thorn" => Some("shaman necromancer"),
        "what is the status of livid" => Some("master necromancer"),
        "what is the status of sadan" => Some("necromancer lord"),
        "which brother is on the spider's den" => Some("rick"),
        "what is the name of rick's brother" => Some("pat"),
        "what is the name of the vendor in the hub who sells stained glass" => Some("wool weaver"),
        "what is the name of the person that upgrades pets" => Some("kat"),
        "what is the name of the lady of the nether" => Some("elle"),
        "which villager in the village gives you a rogue sword" => Some("jamie"),
        _ => None,
    }
}

fn quiz_solution_answers(question: &str) -> Vec<String> {
    static SOLUTIONS: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    let solutions = SOLUTIONS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/skyblock_core/quiz_solutions.json"))
            .unwrap_or_default()
    });
    let normalized = question.trim().to_ascii_lowercase();
    solutions
        .iter()
        .find(|(key, _)| {
            let key = key.to_ascii_lowercase();
            normalized.starts_with(key.trim_end_matches('?'))
                || key.trim_end_matches('?').starts_with(&normalized)
        })
        .map(|(_, answers)| answers.clone())
        .or_else(|| quiz_answer(question).map(|answer| vec![answer.to_owned()]))
        .unwrap_or_default()
}

fn quiz_choice_matches(choice: &str, answer: &str) -> bool {
    let normalize = |value: &str| {
        value
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let choice = normalize(choice);
    let answer = normalize(answer);
    choice == answer || choice.starts_with(&answer) || answer.starts_with(&choice)
}

fn quiz_choice_marker(name: &str) -> Option<(usize, &str)> {
    for (marker, index) in [('ⓐ', 0), ('ⓑ', 1), ('ⓒ', 2)] {
        if let Some(position) = name.find(marker) {
            return Some((index, name[position + marker.len_utf8()..].trim()));
        }
    }
    None
}

fn quiz_chat_parts(line: &str) -> (Option<String>, Vec<(usize, String)>) {
    let clean = clean_zone_text(line).trim().to_owned();
    let question = clean.find('?').map(|end| {
        clean[..=end]
            .rsplit_once(':')
            .map(|(_, value)| value.trim().to_owned())
            .unwrap_or_else(|| clean[..=end].trim().to_owned())
    });
    let mut answers = Vec::new();
    for (marker, index) in [('ⓐ', 0), ('ⓑ', 1), ('ⓒ', 2)] {
        if let Some(start) = clean.find(marker) {
            let value = clean[start + marker.len_utf8()..]
                .split(['ⓐ', 'ⓑ', 'ⓒ'])
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            if !value.is_empty() {
                answers.push((index, value));
            }
        }
    }
    (question, answers)
}

fn quiz_choice_positions(projection: &RoomProjection) -> Option<[[i32; 3]; 3]> {
    if projection.room != "Quiz"
        || !projection.terracotta_found
        || projection.width != 32
        || projection.height != 32
    {
        return None;
    }
    // Odin QuizSolver's corner-relative answer boxes, unlike NoammAddons'
    // center-relative (5, -9), (0, -6), (-5, -9). Both reference mods agree
    // on the physical spots after converting their origins. The observed
    // stands in the U dumps at rotations 1 and 2 independently confirm them.
    let positions =
        [[20, 70, 6], [15, 70, 9], [10, 70, 6]].map(|local| project_room_block(projection, local));
    positions
        .iter()
        .all(|&[x, y, z]| {
            point_in_room_bounds([x as f64 + 0.5, y as f64, z as f64 + 0.5], projection)
        })
        .then_some(positions)
}

fn update_quiz_from_chat(
    state: &mut QuizState,
    projection: &RoomProjection,
    scope: (i32, i32),
    line: &str,
) {
    let (question, answers) = quiz_chat_parts(line);
    if let Some(question) = question {
        state.question = Some(question);
        state.chat_answers = [None, None, None];
        state.choices = [None; 3];
        state.answer = None;
        state.status = SolverStatus::InsufficientEvidence;
    }
    for (index, answer) in answers {
        state.chat_answers[index] = Some(answer);
    }
    let Some(question) = state.question.as_deref() else {
        return;
    };
    let solutions = quiz_solution_answers(question);
    if solutions.is_empty() {
        return;
    }
    let Some(correct) = state
        .chat_answers
        .iter()
        .enumerate()
        .find_map(|(index, answer)| {
            answer.as_deref().and_then(|answer| {
                solutions
                    .iter()
                    .any(|solution| quiz_choice_matches(answer, solution))
                    .then_some(index)
            })
        })
    else {
        return;
    };
    state.scope = Some(scope);
    state.answer = Some((b'a' + correct as u8) as char);
    if let Some(positions) = quiz_choice_positions(projection) {
        state.choices = positions.map(Some);
        state.status = SolverStatus::Suggested;
    }
}

fn scan_quiz_state(
    host: &dyn ClientHost,
    projection: &RoomProjection,
    scope: (i32, i32),
) -> QuizState {
    let mut state = QuizState {
        scope: Some(scope),
        status: SolverStatus::InsufficientEvidence,
        ..QuizState::default()
    };
    let Some(level) = host.level("minecraft:overworld") else {
        return state;
    };
    let (min, max) = projection_entity_bounds(projection);
    let Some(entities) = level.entities_in(host, min, max) else {
        return state;
    };
    let mut choices = Vec::<(usize, [i32; 3], String)>::new();
    let mut question_lines = Vec::<([f64; 3], String)>::new();
    let mut question_anchor = None;
    for entity in entities {
        if entity
            .kind(host)
            .and_then(|kind| (kind.id(host) == "minecraft:armor_stand").then_some(()))
            .is_none()
        {
            continue;
        }
        let Some(name) = entity.name(host).map(|name| clean_zone_text(&name)) else {
            continue;
        };
        let Some(position) = entity.position(host) else {
            continue;
        };
        if !entity_in_projection(position, projection) {
            continue;
        }
        let at = [
            position[0].floor() as i32,
            position[1].floor() as i32,
            position[2].floor() as i32,
        ];
        if let Some((index, choice)) = quiz_choice_marker(&name) {
            choices.push((index, at, choice.to_owned()));
        } else if name.starts_with("Question #") {
            question_anchor = Some(position);
        } else if !name.is_empty() {
            question_lines.push((position, name));
        }
    }
    if let Some(anchor) = question_anchor {
        question_lines.retain(|(position, _)| {
            (position[0] - anchor[0]).abs() <= 1.0 && (position[2] - anchor[2]).abs() <= 1.0
        });
    }
    question_lines.sort_by(|(a, _), (b, _)| {
        b[1].partial_cmp(&a[1])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                let da = a[0] * a[0] + a[2] * a[2];
                let db = b[0] * b[0] + b[2] * b[2];
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    let question = question_lines
        .into_iter()
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join(" ");
    choices.sort_by_key(|(index, _, _)| *index);
    if choices
        .iter()
        .enumerate()
        .any(|(index, (choice, _, _))| *choice != index)
    {
        return state;
    }
    if question.is_empty() {
        return state;
    }
    let answers = quiz_solution_answers(&question);
    if answers.is_empty() {
        state.question = Some(question);
        return state;
    }
    state.question = Some(question);
    for (index, (_, position, text)) in choices.into_iter().enumerate() {
        state.choices[index] = Some(position);
        if answers
            .iter()
            .any(|answer| quiz_choice_matches(&text, answer))
        {
            state.answer = Some((b'a' + index as u8) as char);
        }
    }
    if state.answer.is_some() {
        state.status = SolverStatus::Suggested;
    }
    state
}

fn add_ice_fill_path(lines: &mut Vec<WorldLine>, path: &[[i32; 3]]) {
    for pair in path.windows(2) {
        let [x1, y1, z1] = pair[0];
        let [x2, y2, z2] = pair[1];
        if y1 != y2 {
            continue; // Each board has its own path; do not connect the stairs.
        }
        lines.push(WorldLine::new(
            [x1 as f64 + 0.5, y1 as f64 + 0.08, z1 as f64 + 0.5],
            [x2 as f64 + 0.5, y2 as f64 + 0.08, z2 as f64 + 0.5],
            0xffff0000,
            3.0,
            WorldDepth::ThroughWalls,
        ));
    }
}

fn scan_ice_fill_state(
    host: &dyn ClientHost,
    projection: &RoomProjection,
    scope: (i32, i32),
    previous: &IceSolverState,
) -> IceSolverState {
    let mut state = IceSolverState {
        scope: Some(scope),
        status: SolverStatus::InsufficientEvidence,
        ..IceSolverState::default()
    };
    let Some(level) = host.level("minecraft:overworld") else {
        return state;
    };
    // Skyblocker IceFill.BOARD_ORIGINS: each board is a fixed square of
    // air cells above solid support. A room-wide scan includes unrelated ice
    // and cannot derive the three board boundaries from connectivity.
    const BOARDS: [([i32; 3], usize); 3] = [([16, 70, 9], 3), ([17, 71, 16], 5), ([18, 72, 25], 7)];
    let mut boards = Vec::new();
    let mut fingerprint = Vec::new();
    for (origin, size) in BOARDS {
        let mut passable = Vec::with_capacity(size * size);
        for row in 0..size {
            for col in 0..size {
                let local = [origin[0] - col as i32, origin[1], origin[2] - row as i32];
                let world = project_room_block(projection, local);
                let Some(floor) = level
                    .block(host, [world[0], world[1] - 1, world[2]])
                    .and_then(mod_api::__private::block_key_id)
                else {
                    state.diagnostic = format!("unreadable_support={world:?}");
                    return state;
                };
                let Some(block) = level
                    .block(host, world)
                    .and_then(mod_api::__private::block_key_id)
                else {
                    state.diagnostic = format!("unreadable_cell={world:?}");
                    return state;
                };
                if matches!(
                    floor,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                ) {
                    state.diagnostic = format!("missing_support={world:?}");
                    return state;
                }
                let open = matches!(
                    block,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                );
                state.detected_cells += usize::from(open);
                passable.push(open);
                fingerprint.push((world, open));
            }
        }
        boards.push((origin, size, passable));
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    fingerprint.hash(&mut hasher);
    let grid_key = hasher.finish();
    if previous.scope == Some(scope) && previous.grid_key == Some(grid_key) {
        return previous.clone();
    }
    state.grid_key = Some(grid_key);
    let mut paths = Vec::new();
    for (stage, (origin, size, passable)) in boards.into_iter().enumerate() {
        // Skyblocker: start=(last row, middle column), end=(first row,
        // middle column). The coordinates here are (column, row).
        let start = (size / 2, size - 1);
        let end = (size / 2, 0);
        let result = ice_fill_path_between(size, size, &passable, start, end);
        state.diagnostic.push_str(&format!(
            " stage={} origin={origin:?} open={} path={}",
            stage + 1,
            passable.iter().filter(|&&open| open).count(),
            result.as_ref().map_or(0, Vec::len)
        ));
        let Some(path) = result else {
            state.diagnostic.push_str(" failure=path_search");
            return state;
        };
        paths.push(
            path.into_iter()
                .map(|(col, row)| {
                    project_room_block(
                        projection,
                        [origin[0] - col as i32, origin[1], origin[2] - row as i32],
                    )
                })
                .collect::<Vec<_>>(),
        );
    }
    state.path = paths.into_iter().flatten().collect();
    state.status = SolverStatus::Suggested;
    state
}

fn scan_teleport_pads(host: &dyn ClientHost, projection: &RoomProjection) -> Vec<[i32; 3]> {
    let Some(level) = host.level("minecraft:overworld") else {
        return Vec::new();
    };
    let (min, max) = projection_entity_bounds(projection);
    let mut pads = Vec::new();
    for y in 55..=85 {
        for x in min[0].floor() as i32..max[0].ceil() as i32 {
            for z in min[2].floor() as i32..max[2].ceil() as i32 {
                let at = [x, y, z];
                if level
                    .block(host, at)
                    .and_then(mod_api::__private::block_key_id)
                    .is_some_and(|id| id == "minecraft:end_portal_frame")
                {
                    pads.push(at);
                }
            }
        }
    }
    pads.sort_unstable();
    pads.dedup();
    pads
}

fn record_teleport_jump(state: &mut TeleportMazeState, previous: [f64; 3], current: [f64; 3]) {
    let distance = ((current[0] - previous[0]).powi(2)
        + (current[1] - previous[1]).powi(2)
        + (current[2] - previous[2]).powi(2))
    .sqrt();
    if distance <= 3.0 {
        return;
    }
    for pad in &state.pads {
        let dx = current[0] - (pad[0] as f64 + 0.5);
        let dz = current[2] - (pad[2] as f64 + 0.5);
        if dx * dx + dz * dz <= 4.0 {
            state.visited.insert(*pad);
        }
    }
    state.status = if state.visited.is_empty() {
        SolverStatus::InsufficientEvidence
    } else {
        SolverStatus::Suggested
    };
}

fn water_board_color(id: &str) -> Option<u32> {
    match id {
        "minecraft:red_wool" | "minecraft:red_terracotta" => Some(0xffff3333),
        "minecraft:yellow_wool" | "minecraft:yellow_terracotta" => Some(0xffffff33),
        "minecraft:green_wool" | "minecraft:green_terracotta" => Some(0xff33ff66),
        "minecraft:blue_wool" | "minecraft:blue_terracotta" => Some(0xff3399ff),
        "minecraft:purple_wool" | "minecraft:purple_terracotta" => Some(0xffcc66ff),
        _ => None,
    }
}

const WATER_LEVER_LOCALS: [[i32; 3]; 7] = [
    [5, 61, 5],
    [5, 61, 0],
    [5, 61, -5],
    [-5, 61, 5],
    [-5, 61, 0],
    [-5, 61, -5],
    [0, 60, -10],
];

// NoammAddons coordinates above are offsets from the room CENTER. Skyblocker
// uses the NW room corner (15, 15) as the origin of its relative coordinates.
fn water_room_local(center_local: [i32; 3]) -> [i32; 3] {
    [center_local[0] + 15, center_local[1], center_local[2] + 15]
}

fn water_lever_key(index: usize) -> &'static str {
    [
        "quartz_block",
        "gold_block",
        "coal_block",
        "diamond_block",
        "emerald_block",
        "hardened_clay",
        "water",
    ][index]
}

fn is_wool(id: &str) -> bool {
    id.ends_with("_wool")
}

// Skyblocker 6.12.0-beta.2 assets/skyblocker/dungeons/watertimes.json
// differs from NoammAddons in these ten layouts. All other entries match
// after renaming the lever keys. Keep the existing imported table intact.
fn skyblocker_water_override(pattern: usize, gates: &str) -> Option<&'static str> {
    match (pattern, gates) {
        (0, "024") => Some(r#"{"water":[0.0],"terracotta":[5.5],"coal":[1.8],"diamond":[4.3]}"#),
        (1, "013") => Some(r#"{"quartz":[0.0,3.1],"emerald":[0.0,1.5,9.8],"water":[0.0]}"#),
        (1, "024") => Some(
            r#"{"emerald":[0.0,2.0],"diamond":[2.5],"quartz":[0.0],"water":[0.0],"coal":[0.0]}"#,
        ),
        (1, "034") => {
            Some(r#"{"water":[0.0],"emerald":[0.0,1.2],"quartz":[0.0,9.4],"coal":[0.0]}"#)
        }
        (1, "124") => Some(
            r#"{"quartz":[0.0],"gold":[8.8],"diamond":[1.8,8.9],"emerald":[0.0],"water":[0.0],"coal":[0.0]}"#,
        ),
        (2, "013") => Some(r#"{"water":[0.0],"gold":[0.0,2.8],"quartz":[0.0,8.7]}"#),
        (2, "014") => {
            Some(r#"{"gold":[0.0,6.4,7.0],"emerald":[3.8],"water":[0.0],"quartz":[0.0]}"#)
        }
        (2, "023") => {
            Some(r#"{"water":[0.0],"gold":[0.0,2.8],"quartz":[0.0],"diamond":[7.8,8.6]}"#)
        }
        (2, "134") => Some(r#"{"quartz":[0.0],"emerald":[3.5,9.5],"water":[0.0],"gold":[0.0]}"#),
        (2, "234") => Some(r#"{"water":[0.0,3.1],"diamond":[6.8,10.4],"emerald":[8.7]}"#),
        _ => None,
    }
}

fn water_lever_index(key: &str) -> Option<usize> {
    match key {
        "quartz" | "quartz_block" => Some(0),
        "gold" | "gold_block" => Some(1),
        "coal" | "coal_block" => Some(2),
        "diamond" | "diamond_block" => Some(3),
        "emerald" | "emerald_block" => Some(4),
        "terracotta" | "hardened_clay" => Some(5),
        "water" => Some(6),
        _ => None,
    }
}

fn water_variant_from_switches(blocks: &HashSet<&str>) -> Option<usize> {
    let pairs = [
        ("minecraft:gold_block", "minecraft:terracotta"),
        ("minecraft:emerald_block", "minecraft:quartz_block"),
        ("minecraft:quartz_block", "minecraft:diamond_block"),
        ("minecraft:gold_block", "minecraft:quartz_block"),
    ];
    let mut matched = pairs
        .iter()
        .enumerate()
        .filter_map(|(index, (a, b))| (blocks.contains(a) && blocks.contains(b)).then_some(index));
    let result = matched.next()?;
    matched.next().is_none().then_some(result)
}

fn scan_water_board_state(
    host: &dyn ClientHost,
    projection: &RoomProjection,
    scope: (i32, i32),
) -> WaterBoardState {
    let mut state = WaterBoardState {
        scope: Some(scope),
        status: SolverStatus::InsufficientEvidence,
        ..WaterBoardState::default()
    };
    let Some(level) = host.level("minecraft:overworld") else {
        return state;
    };
    let block_id = |local: [i32; 3]| {
        level
            .block(
                host,
                project_room_block(projection, water_room_local(local)),
            )
            .and_then(mod_api::__private::block_key_id)
            .map(str::to_owned)
    };
    // NoammAddons' gate wool is at y=56; an arbitrary-height match may
    // accidentally classify unrelated wool elsewhere in the room.
    let gates: String = (0..=4)
        .rev()
        .filter_map(|z| {
            block_id([0, 56, z])
                .filter(|id| is_wool(id))
                .map(|_| char::from(b'0' + (4 - z) as u8))
        })
        .collect();
    if gates.len() != 3 {
        return state;
    }
    let pattern_candidates = [
        (0, [-1, 0, 12], "minecraft:terracotta"),
        (1, [1, 0, 12], "minecraft:emerald_block"),
        (2, [-1, 0, 12], "minecraft:diamond_block"),
        (3, [-1, 0, 12], "minecraft:quartz_block"),
    ];
    let mut pattern = None;
    for (candidate, [x, _, z], expected) in pattern_candidates {
        let y = if candidate == 0 { 77 } else { 78 };
        if block_id([x, y, z]).as_deref() == Some(expected) {
            pattern = Some(candidate);
            break;
        }
    }
    // Skyblocker findVariant reads the block TYPES in the 3×2×2 entrance
    // switch region. Its pair is still detectable when an exact Noamm
    // pattern coordinate has become a piston head, but only accept a unique
    // pair and never guess from the gate configuration alone.
    let mut switches = HashSet::new();
    for x in -1..=1 {
        for y in 77..=78 {
            for z in 11..=12 {
                if let Some(id) = block_id([x, y, z]) {
                    switches.insert(id);
                }
            }
        }
    }
    let switch_pattern =
        water_variant_from_switches(&switches.iter().map(String::as_str).collect());
    let pattern = match (pattern, switch_pattern) {
        (Some(exact), Some(other)) if exact != other => return state,
        (Some(exact), _) => exact,
        (None, Some(verified)) => verified,
        (None, None) => return state,
    };
    let solutions: serde_json::Value =
        serde_json::from_str(include_str!("../data/skyblock_core/water_solutions.json"))
            .unwrap_or_default();
    let Some(default_solution) = solutions
        .get(pattern.to_string())
        .and_then(|value| value.get(&gates))
        .and_then(serde_json::Value::as_object)
    else {
        return state;
    };
    let lever_positions =
        WATER_LEVER_LOCALS.map(|local| project_room_block(projection, water_room_local(local)));
    let overrides = skyblocker_water_override(pattern, &gates)
        .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok());
    let solution = overrides
        .as_ref()
        .and_then(serde_json::Value::as_object)
        .unwrap_or(default_solution);
    // Only the levers actually requested by this solution must be readable.
    // Requiring all seven made an otherwise valid scan disappear when a
    // variant has no lever at one of the unused positions.
    if solution.keys().any(|key| {
        let Some(index) = water_lever_index(key) else {
            return true;
        };
        let position = lever_positions[index];
        level
            .block(host, position)
            .and_then(mod_api::__private::block_key_id)
            != Some("minecraft:lever")
    }) {
        return state;
    }
    for (key, times) in solution {
        let Some(index) = water_lever_index(key) else {
            continue;
        };
        let Some(times) = times.as_array() else {
            continue;
        };
        for time in times {
            if let Some(time) = time.as_f64() {
                state.sequence.push((index, time, lever_positions[index]));
            }
        }
    }
    state.sequence.sort_by(|a, b| {
        (a.1 + f64::from((a.0 == 6) as u8) * 0.01)
            .partial_cmp(&(b.1 + f64::from((b.0 == 6) as u8) * 0.01))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    state.pattern = Some(pattern);
    state.gates = gates;
    if !state.sequence.is_empty() {
        state.status = SolverStatus::Suggested;
    }
    state
}

fn observe_water_click(state: &mut WaterBoardState, clicked: [i32; 3]) {
    if state.status != SolverStatus::Suggested {
        return;
    }
    for (index, local) in WATER_LEVER_LOCALS.iter().enumerate() {
        let position = state
            .sequence
            .iter()
            .find(|(candidate, _, _)| candidate == &index)
            .map(|(_, _, position)| *position);
        if position == Some(clicked)
            || position.is_some_and(|at| {
                (at[0] - clicked[0]).abs() <= 1
                    && (at[1] - clicked[1]).abs() <= 1
                    && (at[2] - clicked[2]).abs() <= 1
            })
        {
            state.clicks[index] = state.clicks[index].saturating_add(1);
            if index == 6 && state.started_at.is_none() {
                state.started_at = Some(Instant::now());
            }
            let _ = local;
        }
    }
}

fn water_pending(state: &WaterBoardState) -> Vec<(usize, f64, [i32; 3])> {
    let mut seen = [0usize; 7];
    state
        .sequence
        .iter()
        .copied()
        .filter(|(index, _, _)| {
            let pending = seen[*index] >= state.clicks[*index];
            seen[*index] += 1;
            pending
        })
        .collect()
}

fn water_board_debug(host: &dyn ClientHost, projection: &RoomProjection) -> String {
    let Some(level) = host.level("minecraft:overworld") else {
        return "water_board_debug: level_unavailable\n".to_owned();
    };
    let mut probes = Vec::new();
    let mut gates = String::new();
    for (index, z) in (0..=4).rev().enumerate() {
        let world = project_room_block(projection, water_room_local([0, 56, z]));
        let id = level
            .block(host, world)
            .and_then(mod_api::__private::block_key_id)
            .unwrap_or("<unreadable>");
        probes.push(format!("gate{index}=local(0,56,{z})->world{world:?}:{id}"));
        if id.ends_with("_wool") {
            gates.push(char::from(b'0' + (4 - z) as u8));
        }
    }
    let patterns = [
        (0, [-1, 77, 12], "terracotta"),
        (1, [1, 78, 12], "emerald_block"),
        (2, [-1, 78, 12], "diamond_block"),
        (3, [-1, 78, 12], "quartz_block"),
    ];
    let mut pattern = None;
    for (candidate, local, expected) in patterns {
        let world = project_room_block(projection, water_room_local(local));
        let id = level
            .block(host, world)
            .and_then(mod_api::__private::block_key_id)
            .unwrap_or("<unreadable>");
        probes.push(format!(
            "pattern{candidate}=local{local:?}->world{world:?}:{id} expected={expected}"
        ));
        if (candidate == 0 && id == "minecraft:terracotta")
            || (candidate == 1 && id == "minecraft:emerald_block")
            || (candidate == 2 && id == "minecraft:diamond_block")
            || (candidate == 3 && id == "minecraft:quartz_block")
        {
            pattern = Some(candidate);
        }
    }
    let mut switches = HashSet::new();
    for x in -1..=1 {
        for y in 77..=78 {
            for z in 11..=12 {
                let world = project_room_block(projection, water_room_local([x, y, z]));
                let id = level
                    .block(host, world)
                    .and_then(mod_api::__private::block_key_id)
                    .unwrap_or("<unreadable>");
                switches.insert(id);
            }
        }
    }
    let variant = water_variant_from_switches(&switches);
    for (index, local) in WATER_LEVER_LOCALS.iter().enumerate() {
        let world = project_room_block(projection, water_room_local(*local));
        let id = level
            .block(host, world)
            .and_then(mod_api::__private::block_key_id)
            .unwrap_or("<unreadable>");
        probes.push(format!("lever{}={world:?}:{id}", water_lever_key(index)));
    }
    let reason = match (pattern, gates.len()) {
        (None, _) => "pattern_not_matched".to_owned(),
        (Some(_), length) if length != 3 => format!("gate_pattern_length={length}"),
        (Some(pattern), 3) => {
            let solutions: serde_json::Value =
                serde_json::from_str(include_str!("../data/skyblock_core/water_solutions.json"))
                    .unwrap_or_default();
            if solutions
                .get(pattern.to_string())
                .and_then(|value| value.get(&gates))
                .is_some()
            {
                "match".to_owned()
            } else {
                format!("no_solution_for_pattern={pattern},gates={gates}")
            }
        }
        _ => "invalid_state".to_owned(),
    };
    format!(
        "water_board_debug: {} pattern={pattern:?} switch_variant={variant:?} switches={switches:?} gates={gates:?} reason={reason}\n",
        probes.join(" ")
    )
}

fn parse_aabb(value: &serde_json::Value) -> Option<Aabb> {
    Some(Aabb {
        min: [
            value.get("minX")?.as_f64()?,
            value.get("minY")?.as_f64()?,
            value.get("minZ")?.as_f64()?,
        ],
        max: [
            value.get("maxX")?.as_f64()?,
            value.get("maxY")?.as_f64()?,
            value.get("maxZ")?.as_f64()?,
        ],
    })
}

fn particle_matches(name: &str, filters: &Filters) -> bool {
    (filters.block_break
        && matches!(
            name,
            "minecraft:block"
                | "minecraft:block_crumble"
                | "minecraft:block_dust"
                | "block"
                | "block_crumble"
                | "block_dust"
        ))
        || (filters.explosion && (name.contains("explode") || name.contains("explosion")))
        || (filters.lightning && name.contains("lightning"))
        || (filters.falling_blocks && name.contains("falling_dust"))
        || (filters.xp && (name.contains("experience") || name.contains("xp")))
        || (filters.fire
            && matches!(
                name,
                "minecraft:flame"
                    | "minecraft:small_flame"
                    | "minecraft:soul_fire_flame"
                    | "flame"
                    | "small_flame"
                    | "soul_fire_flame"
            ))
}

fn drop_particle_matches(name: &str, sprites: &[String], filters: &Filters) -> bool {
    if !matches!(name, "minecraft:item" | "item") {
        return false;
    }
    sprites.iter().any(|sprite| {
        (filters.block_drop
            && (sprite.starts_with("minecraft:block/") || sprite.starts_with("block/")))
            || (filters.crop_drop
                && matches!(
                    sprite
                        .strip_prefix("minecraft:")
                        .unwrap_or(sprite)
                        .strip_prefix("item/")
                        .unwrap_or(""),
                    "wheat"
                        | "wheat_seeds"
                        | "carrot"
                        | "potato"
                        | "poisonous_potato"
                        | "beetroot"
                        | "beetroot_seeds"
                        | "melon_slice"
                        | "melon_seeds"
                        | "pumpkin_seeds"
                        | "nether_wart"
                        | "cocoa_beans"
                        | "sugar_cane"
                ))
    })
}

fn glow_kind(kind: &str, name: Option<&str>, config: &Config) -> Option<u32> {
    let lower = kind.to_ascii_lowercase();
    let entity_name = name.unwrap_or("").to_ascii_lowercase();
    if config.star_mobs
        && (lower == "star"
            || lower.contains("_star")
            || lower.contains("star_mob")
            || [
                "shadow assassin",
                "lost adventurer",
                "angry archeologist",
                "king midas",
            ]
            .iter()
            .any(|mob| entity_name.contains(mob)))
    {
        // entity_outline is vanilla's team colour contract: 0xRRGGBB.
        return Some(0xff00ff);
    }
    if config.slayer_bosses
        && ["slayer", "revenant", "tarantula", "sven", "voidling"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return Some(0xff0000);
    }
    if config.player_classes && lower.contains("player") {
        return Some(if entity_name.contains("tank") {
            0x0000ff
        } else if entity_name.contains("mage") {
            0x8800ff
        } else if entity_name.contains("healer") {
            0x00ff00
        } else if entity_name.contains("berserk") {
            0x00ffff
        } else {
            0xff8800
        });
    }
    None
}

fn dungeon_special_outline(kind: &str, name: Option<&str>, config: &Config) -> Option<u32> {
    if config.highlight_secret_bats && kind == "minecraft:bat" {
        return Some(0x55ff55);
    }
    if config.highlight_hidden_mobs
        && name.is_some_and(|name| {
            let name = clean_zone_text(name).to_ascii_lowercase();
            name.contains("shadow assassin")
                || name.trim().starts_with("fel ")
                || name.trim() == "fel"
        })
    {
        return Some(0xff55ff);
    }
    None
}

fn update_hud_from_line(hud: &mut HudState, line: &str) {
    let lower = line.to_ascii_lowercase();
    update_player_stats(&mut hud.stats, line);
    if lower.contains("[npc] mort: here, i found this map")
        || lower.contains("[npc] mort: right-click the orb")
    {
        hud.boss_started = false;
    }
    if lower.contains("secret") {
        if let Some(value) = line
            .split_whitespace()
            .find(|word| word.chars().all(|c| c.is_ascii_digit()))
        {
            hud.secrets = Some(value.to_owned());
        }
    }
    if lower.contains("score") {
        if let Some(value) = line
            .split_whitespace()
            .find(|word| word.chars().all(|c| c.is_ascii_digit()))
        {
            hud.score = Some(value.to_owned());
        }
    }
    if lower.contains("terminal") || lower.contains("device") || lower.contains("lever") {
        hud.devices = Some(line.to_owned());
    }
    if lower.contains("crypts")
        && let Some(value) = lower
            .split_once("crypts")
            .and_then(|(_, rest)| first_number(rest))
    {
        hud.crypts = Some(format!("Crypts: {value}"));
    }
    let proc_message = lower.contains("saved you")
        || lower.contains("second wind")
        || lower.contains("saved your life");
    let timer = if proc_message && lower.contains("bonzo") {
        Some(("Bonzo's Mask", Duration::from_secs(360)))
    } else if proc_message && lower.contains("spirit mask") {
        Some(("Spirit Mask", Duration::from_secs(30)))
    } else if proc_message && lower.contains("phoenix") {
        Some(("Phoenix Pet", Duration::from_secs(60)))
    } else {
        None
    };
    if let Some((name, duration)) = timer {
        hud.timers.retain(|(active, _, _)| active != name);
        hud.timers.push((name.to_owned(), Instant::now(), duration));
    }
    hud.timers
        .retain(|(_, started, duration)| started.elapsed() < *duration);
    if lower.contains("[boss] the watcher: that will be enough for now")
        || (lower.contains("[boss] the watcher:") && lower.contains("enough for now"))
    {
        hud.blood_ready_at = Some(Instant::now());
    }
    if lower.contains("spirit leap") && (lower.contains("leap") || lower.contains("teleport")) {
        hud.leap = Some((line.to_owned(), Instant::now()));
    }
    let phase = if lower.contains("[boss] maxor:") {
        Some("Maxor")
    } else if lower.contains("[boss] storm:") {
        Some("Storm")
    } else if lower.contains("[boss] goldor:") {
        Some("Goldor")
    } else if lower.contains("[boss] necron:") {
        Some("Necron")
    } else if lower.contains("the watcher: that will be enough") {
        Some("Blood")
    } else {
        None
    };
    if let Some(phase) = phase {
        if phase != "Blood" {
            hud.boss_started = true;
        }
        let now = Instant::now();
        let started = *hud.run_started.get_or_insert(now);
        if hud
            .phase
            .as_ref()
            .is_none_or(|(current, _)| *current != phase)
        {
            if phase == "Maxor" && !hud.splits.iter().any(|(name, _)| *name == "Boss") {
                hud.splits.push(("Boss", now.duration_since(started)));
            }
            hud.phase = Some((phase, now));
            hud.splits.push((phase, now.duration_since(started)));
        }
    }
}

fn secret_count(line: &str) -> Option<u32> {
    let mut numbers = line
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u32>().ok());
    let found = numbers.next()?;
    let total = numbers.next()?;
    (found <= total).then_some(found)
}

fn format_run_duration(duration: Duration) -> String {
    format!(
        "{:02}:{:02}",
        duration.as_secs() / 60,
        duration.as_secs() % 60
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TerminalKind {
    Starts(char),
    Colors(&'static str),
    Order,
    Panes,
    Rubix,
    Melody,
}

fn terminal_kind(title: &str) -> Option<TerminalKind> {
    let title = title.trim().to_ascii_lowercase();
    if let Some(letter) = title
        .strip_prefix("what starts with: '")
        .and_then(|s| s.strip_suffix("'?"))
    {
        return letter
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphabetic() && letter.len() == 1)
            .map(TerminalKind::Starts);
    }
    if let Some(color) = title
        .strip_prefix("select all the ")
        .and_then(|s| s.strip_suffix(" items!"))
    {
        return terminal_color(color).map(TerminalKind::Colors);
    }
    if title == "click in order!" {
        return Some(TerminalKind::Order);
    }
    if title == "correct all the panes!" {
        return Some(TerminalKind::Panes);
    }
    if title == "change all to same color!" || title == "change all to the same color!" {
        return Some(TerminalKind::Rubix);
    }
    if title == "click the button on time!" {
        return Some(TerminalKind::Melody);
    }
    None
}

fn terminal_color(color: &str) -> Option<&'static str> {
    match color.trim().to_ascii_lowercase().as_str() {
        "white" => Some("white"),
        "orange" => Some("orange"),
        "magenta" => Some("magenta"),
        "light blue" => Some("light_blue"),
        "yellow" => Some("yellow"),
        "lime" => Some("lime"),
        "pink" => Some("pink"),
        "gray" => Some("gray"),
        "light gray" | "silver" => Some("light_gray"),
        "cyan" => Some("cyan"),
        "purple" => Some("purple"),
        "blue" => Some("blue"),
        "brown" => Some("brown"),
        "green" => Some("green"),
        "red" => Some("red"),
        "black" => Some("black"),
        _ => None,
    }
}

#[cfg(test)]
fn terminal_item_color(item: &str) -> Option<&'static str> {
    let name = item.strip_prefix("minecraft:")?;
    for (alias, color) in [
        ("ink_sac", "black"),
        ("dandelion", "yellow"),
        ("dandelion_yellow", "yellow"),
        ("lapis_lazuli", "blue"),
        ("cocoa_beans", "brown"),
        ("bone_meal", "white"),
    ] {
        if name == alias {
            return Some(color);
        }
    }
    let color = name
        .strip_suffix("_dye")
        .or_else(|| name.strip_suffix("_wool"))
        .or_else(|| name.strip_suffix("_stained_glass"))
        .or_else(|| name.strip_suffix("_stained_glass_pane"))
        .or_else(|| name.strip_suffix("_terracotta"))?;
    terminal_color(&color.replace('_', " "))
}

fn terminal_pane_color(item: &str) -> Option<&str> {
    item.strip_prefix("minecraft:")?
        .strip_suffix("_stained_glass_pane")
}

fn rubix_index(item: &str) -> Option<i32> {
    ["red", "orange", "yellow", "green", "blue"]
        .iter()
        .position(|color| terminal_pane_color(item) == Some(*color))
        .map(|index| index as i32)
}

fn rubix_delta(target: i32, current: i32) -> i32 {
    let forward = (target - current).rem_euclid(5);
    if forward > 2 { forward - 5 } else { forward }
}

#[cfg(test)]
fn terminal_highlights(
    kind: TerminalKind,
    items: &[(usize, String, String, bool, u32)],
) -> Vec<(usize, u32, Option<String>)> {
    terminals::Solver::default().solve(kind, items, &terminals::Settings::default())
}

fn alias_command(command: &str) -> Option<String> {
    let mut parts = command.splitn(2, char::is_whitespace);
    let root = parts.next()?.to_ascii_lowercase();
    let args = parts.next().unwrap_or("").trim();
    let target = match root.as_str() {
        "ga" => "/guild accept",
        "cp" => "/craft",
        "d" => "/warp dungeon",
        "h" => "/hub",
        "i" => "/is",
        "s" => "/sbmenu",
        "vp" => "/viewprofile",
        "pd" => "/party disband",
        _ => return None,
    };
    Some(if args.is_empty() {
        target.to_owned()
    } else {
        format!("{target} {args}")
    })
}

fn clean_zone_text(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut skip = false;
    for character in text.chars() {
        if skip {
            skip = false;
        } else if character == '§' {
            skip = true;
        } else {
            result.push(character);
        }
    }
    result
}

fn update_dungeon_keys(keys: &mut DungeonKeys, text: &str) {
    let lower = clean_zone_text(text).to_ascii_lowercase();
    if lower.contains("wither door") && lower.contains("opened") {
        keys.wither = false;
        // A tab snapshot may still show the already-consumed key on this tick.
        keys.wither_tab_present = true;
    } else if lower.contains("has obtained wither key")
        || lower.contains("has obtained the wither key")
    {
        keys.wither = true;
    }
    if lower.contains("blood door") && lower.contains("opened") {
        keys.blood = false;
        keys.blood_tab_present = true;
    } else if lower.contains("has obtained blood key")
        || lower.contains("has obtained the blood key")
    {
        keys.blood = true;
    }
}

fn update_dungeon_keys_from_tab(keys: &mut DungeonKeys, text: &str) {
    let lower = clean_zone_text(text).to_ascii_lowercase();
    let wither = lower.contains("keys: wither") || lower.contains("keys: both");
    let blood = lower.contains("keys: blood") || lower.contains("keys: both");
    // Tab text is a snapshot, not an event. Only a new appearance can
    // represent a pickup; a stale snapshot cannot resurrect a consumed key.
    if wither && !keys.wither_tab_present {
        keys.wither = true;
    }
    if blood && !keys.blood_tab_present {
        keys.blood = true;
    }
    keys.wither_tab_present = wither;
    keys.blood_tab_present = blood;
}

fn first_number(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())
        .map(str::to_owned)
}

fn first_comma_number(text: &str) -> Option<u32> {
    let mut token = String::new();
    let mut started = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() || (ch == ',' && started) {
            token.push(ch);
            started = true;
        } else if started {
            break;
        }
    }
    (!token.is_empty())
        .then(|| token.replace(',', "").parse::<u32>().ok())
        .flatten()
}

fn resource_pair(line: &str, glyph: char) -> Option<(u32, u32)> {
    let after = line.split_once(glyph)?.1;
    let current = first_comma_number(after)?;
    let maximum = after.split_once('/')?.1;
    Some((current, first_comma_number(maximum)?))
}

fn resource_value(line: &str, glyph: char) -> Option<u32> {
    first_comma_number(line.split_once(glyph)?.1)
}

fn update_player_stats(stats: &mut PlayerStats, line: &str) {
    if let Some(value) = resource_pair(line, '❤') {
        stats.health = Some(value);
    }
    if let Some(value) = resource_pair(line, '✎') {
        stats.mana = Some(value);
    }
    if let Some(value) = resource_value(line, '❁') {
        stats.vitality = Some(value);
    }
    if let Some(value) = resource_value(line, '❈') {
        stats.defense = Some(value);
    }
    let lower = clean_zone_text(line).to_ascii_lowercase();
    if lower.contains("speed")
        && let Some(value) = lower
            .split_once("speed")
            .and_then(|(_, rest)| first_number(rest))
            .and_then(|value| value.parse::<u32>().ok())
    {
        stats.speed = Some(value);
    }
}

fn dungeon_score_from_parts(tab: &str) -> Option<u32> {
    let mut parts = [None; 4];
    for line in tab.lines() {
        let line = clean_zone_text(line);
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        let slot = match label.trim().to_ascii_lowercase().as_str() {
            "skill" => 0,
            "explore" => 1,
            "speed" => 2,
            "bonus" => 3,
            _ => continue,
        };
        parts[slot] = first_number(value).and_then(|n| n.parse::<u32>().ok());
    }
    // Missing bonus is not assumed to be zero: Mimic/Paul may still change it.
    Some(
        parts
            .into_iter()
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .sum(),
    )
}

fn update_hud_from_tab(hud: &mut HudState, tab: &str) {
    let clean = clean_zone_text(tab);
    let mut explicit_score = false;
    for line in clean.split(['\n', '\r']) {
        let lower = line.to_ascii_lowercase();
        if lower.contains("secrets found") {
            if let Some(value) = first_number(line) {
                hud.secrets = Some(format!("{value}%"));
            }
        } else if lower.contains("crypts:") {
            if let Some(value) = lower
                .split_once("crypts:")
                .and_then(|(_, rest)| first_number(rest))
            {
                hud.crypts = Some(format!("Crypts: {value}"));
            }
        }
        if lower.contains("dungeon score") || lower.trim_start().starts_with("score:") {
            if let Some(value) = lower
                .split_once("score:")
                .and_then(|(_, rest)| first_number(rest))
            {
                hud.score = Some(value);
                explicit_score = true;
            }
        }
    }
    // The tab API gives a flattened view on some servers, so also handle
    // labels that no longer have line separators.
    let lower = clean.to_ascii_lowercase();
    if hud.secrets.is_none() && lower.contains("secrets found") {
        hud.secrets = first_number(&clean).map(|value| format!("{value}%"));
    }
    if !explicit_score && lower.contains("score:") {
        if let Some(value) = lower
            .split_once("score:")
            .and_then(|(_, rest)| first_number(rest))
        {
            hud.score = Some(value);
            explicit_score = true;
        }
    }
    if !explicit_score && let Some(score) = dungeon_score_from_parts(tab) {
        hud.score = Some(score.to_string());
    }
    if let Some(score) = hud
        .score
        .as_deref()
        .and_then(|value| value.parse::<u32>().ok())
    {
        if score >= 300 {
            hud.announced_score = hud.announced_score.max(300);
        } else if score >= 270 {
            hud.announced_score = hud.announced_score.max(270);
        }
    }
}

fn tab_zone(host: &dyn ClientHost) -> String {
    let Some(tab) = host.client_session().client_tab_list() else {
        return String::new();
    };
    let mut text = String::new();
    if let Some(header) = tab.header {
        text.push_str(&clean_zone_text(&header.plain()));
        text.push('\n');
    }
    if let Some(footer) = tab.footer {
        text.push_str(&clean_zone_text(&footer.plain()));
        text.push('\n');
    }
    for entry in tab.entries {
        text.push_str(&clean_zone_text(&entry.display.plain()));
        text.push('\n');
    }
    text
}

fn point_is_in_zone(point: PointSource, zone: &str) -> bool {
    let zone = zone.to_ascii_lowercase();
    let dungeon_hub = zone.contains("dungeon hub");
    match point {
        PointSource::Odin | PointSource::Stella => {
            (zone.contains("catacombs") || zone.contains("dungeon")) && !dungeon_hub
        }
    }
}

fn tab_zone_kind(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    // Hub must win over incidental mentions of Catacombs in tab entries
    // (e.g. dungeon class, party or destination descriptions).
    if lower.contains("dungeon hub") {
        Some("Dungeon Hub")
    } else if lower.lines().any(|line| {
        let line = line.trim();
        line.contains("area: the catacombs")
            || line.contains("area: catacombs")
            || line.contains("dungeon: the catacombs")
            || line.contains("dungeon: catacombs")
            || line.starts_with("the catacombs (")
    }) || lower.contains("catacombs")
        && (lower.contains("secrets found:") || lower.contains("crypts:"))
    {
        Some("Catacombs")
    } else if [
        "hub",
        "private island",
        "garden",
        "park",
        "spider's den",
        "crimson isle",
        "the end",
        "deep caverns",
    ]
    .iter()
    .any(|name| lower.contains(name))
    {
        Some("Hors-Donjon")
    } else {
        None
    }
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

fn java_hash(text: &str) -> i32 {
    text.bytes().fold(0_i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as i32)
    })
}

fn room_signature_hash(signature: &str) -> i32 {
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
struct CoreScan {
    hash: i32,
    legacy_hash: i32,
    highest: i32,
    non_air: Vec<(i32, String)>,
    raw_hash_string: String,
}

fn block_state_text(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    pos: [i32; 3],
) -> Option<String> {
    let state = level.block_state(host, pos)?;
    let serialized = host.block_state_string(state)?;
    if let Some((block, properties)) = serialized.split_once('[') {
        Some(format!("Block{{{block}}}[{properties}"))
    } else {
        Some(format!("Block{{{serialized}}}"))
    }
}

fn block_hash_text(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    pos: [i32; 3],
) -> Option<String> {
    let state = level.block_state(host, pos)?;
    let serialized = host.block_state_string(state)?;
    let block = serialized.split('[').next().unwrap_or(&serialized);
    Some(format!("Block{{{block}}}"))
}

fn scan_core(host: &dyn ClientHost, level: mod_api::LevelRef, x: i32, z: i32) -> Option<CoreScan> {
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
        if !air && non_air.len() < 15 {
            non_air.push((y, block_state_text(host, level, pos)?));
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
            signature.push_str(&block_hash_text(host, level, pos)?);
        } else {
            bedrock_run = 0;
            if id != "minecraft:oak_planks"
                && id != "minecraft:chest"
                && id != "minecraft:trapped_chest"
            {
                signature.push_str(&block_hash_text(host, level, pos)?);
            }
        }
    }
    let legacy_signature = signature.replace("minecraft:short_grass", "minecraft:grass");
    Some(CoreScan {
        hash: room_signature_hash(&signature),
        legacy_hash: room_signature_hash(&legacy_signature),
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

fn dungeon_tile(value: f64) -> i32 {
    ((value + 200.0).floor() as i32).div_euclid(32)
}

fn dungeon_center(tile: i32) -> i32 {
    dungeon_origin(tile) + 15
}

fn dungeon_origin(tile: i32) -> i32 {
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

fn room_clay_probe(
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
                if let Some(id) = level
                    .block(host, [x, chest.y, z])
                    .and_then(mod_api::__private::block_key_id)
                {
                    checked += 1;
                    if matches!(id, "minecraft:chest" | "minecraft:trapped_chest") {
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
fn odin_clay_candidates(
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

#[cfg(test)]
mod odin_clay_tests {
    use super::*;

    #[test]
    fn straight_multitile_clay_probe_matches_observed_positions() {
        let slime = HashSet::from([(1, 1), (1, 2), (1, 3)]);
        assert_eq!(
            odin_clay_candidates(&slime, "1x3"),
            Some(vec![(2, (1, 1), -138, -168)])
        );
        let archway = HashSet::from([(2, 4), (3, 4)]);
        assert_eq!(
            odin_clay_candidates(&archway, "1x2"),
            Some(vec![(1, (2, 4), -136, -72)])
        );
    }

    #[test]
    fn single_tile_candidates_keep_odin_enum_order() {
        let tile = HashSet::from([(4, 2)]);
        assert_eq!(
            odin_clay_candidates(&tile, "1x1"),
            Some(vec![
                (0, (4, 2), -42, -106),
                (1, (4, 2), -72, -136),
                (2, (4, 2), -42, -136),
                (3, (4, 2), -72, -106),
            ])
        );
    }

    #[test]
    fn adjacent_room_cores_match_across_distinct_tile_hashes() {
        let room = RoomInfo {
            name: "Example".into(),
            cores: vec![11, 22],
            shape: "1x3".into(),
            width: 32,
            height: 96,
        };
        assert!(room_tile_matches(&room, 11, 0));
        assert!(room_tile_matches(&room, 22, 0));
        assert!(!room_tile_matches(&room, 33, 0));
        let alternatives = possible_missing_tiles(&room, &HashSet::from([(1, 2), (1, 3)]));
        assert_eq!(alternatives, vec![vec![(1, 1)], vec![(1, 4)]]);
        assert!(possible_missing_tiles(&room, &HashSet::from([(0, 2), (1, 2), (1, 3)])).is_empty());
    }

    #[test]
    fn aliases_do_not_override_imported_cores() {
        let mut rooms = vec![
            RoomInfo {
                name: "One".into(),
                cores: vec![11],
                shape: "1x1".into(),
                width: 32,
                height: 32,
            },
            RoomInfo {
                name: "Two".into(),
                cores: vec![22],
                shape: "1x1".into(),
                width: 32,
                height: 32,
            },
        ];
        apply_core_aliases(
            &mut rooms,
            &HashMap::from([(11, "Two".to_owned()), (33, "Two".to_owned())]),
        );
        assert_eq!(rooms[0].cores, vec![11]);
        assert_eq!(rooms[1].cores, vec![22, 33]);
    }

    #[test]
    fn starred_label_uses_mob_feet_and_squared_horizontal_distance() {
        let feet = [0.0, 70.0, 0.0];
        assert!(starred_label_near_mob(feet, [1.0, 72.6, 0.0]));
        assert!(!starred_label_near_mob(feet, [1.1, 72.0, 0.0]));
        assert!(!starred_label_near_mob(feet, [0.0, 72.61, 0.0]));
        assert!(!starred_label_near_mob(feet, [0.0, 69.9, 0.0]));
    }

    #[test]
    fn distant_starred_marker_uses_only_unambiguous_living_target() {
        let stand = [4.8, 72.0, 0.0];
        assert_eq!(
            unique_starred_mob(stand, &[(42, [0.0, 70.0, 0.0])]),
            Some(42)
        );
        assert_eq!(
            unique_starred_mob(stand, &[(42, [0.0, 70.0, 0.0]), (43, [0.1, 70.0, 0.0])]),
            None
        );
        assert_eq!(
            unique_starred_mob([7.0, 72.0, 0.0], &[(42, [0.0, 70.0, 0.0])]),
            None
        );
    }

    #[test]
    fn doors_are_wide_and_key_state_is_colored() {
        assert_eq!(door_color("wither_locked"), 0xffff1744);
        assert_eq!(door_color("blood_ready"), 0xff00e676);
        assert_eq!(
            door_bounds([-169, 69, -185]),
            ([-169.0, 69.0, -187.0], [-168.0, 74.0, -182.0])
        );
        assert_eq!(
            door_bounds([-185, 69, -169]),
            ([-187.0, 69.0, -169.0], [-182.0, 74.0, -168.0])
        );
        let mut keys = DungeonKeys::default();
        update_dungeon_keys(&mut keys, "Wither Key still missing");
        assert!(!keys.wither);
        update_dungeon_keys(&mut keys, "[BOSS] Player has obtained Wither Key!");
        assert!(keys.wither);
        update_dungeon_keys_from_tab(&mut keys, "Keys: Wither");
        update_dungeon_keys(&mut keys, "[BOSS] Player opened a Wither Door!");
        assert!(!keys.wither);
        assert_eq!(
            door_color(if keys.wither {
                "wither_ready"
            } else {
                "wither_locked"
            }),
            0xffff1744
        );
        update_dungeon_keys_from_tab(&mut keys, "Keys: Wither");
        assert!(!keys.wither, "stale tab must not resurrect a used key");
        update_dungeon_keys_from_tab(&mut keys, "Keys: None");
        update_dungeon_keys_from_tab(&mut keys, "Keys: Wither");
        assert!(
            keys.wither,
            "a newly visible key can turn the next door green"
        );
        update_dungeon_keys(&mut keys, "The Wither Door has been opened!");
        assert!(!keys.wither);
        update_dungeon_keys(&mut keys, "[BOSS] Player has obtained Blood Key!");
        assert!(keys.blood);
        assert!(!keys.wither, "blood and wither keys must be independent");
    }

    #[test]
    fn unresolved_pivot_never_projects_nan() {
        let room = RoomProjection {
            room: "Test".into(),
            origin_x: -200,
            origin_z: -200,
            rotation: 0,
            width: 32,
            height: 32,
            pivot_x: 0,
            pivot_z: 0,
            terracotta: [0; 3],
            terracotta_found: false,
            pivot_from_chests: false,
            tiles: HashSet::from([(0, 0)]),
        };
        let (x, z) = project_room_coords(12.0, 20.0, &room);
        assert!(x.is_finite() && z.is_finite());
        assert!(!point_in_room_bounds([x, 70.0, z], &room));
    }

    #[test]
    fn waypoint_room_keys_ignore_case_spaces_hyphens_underscores() {
        assert_eq!(room_key("Small Waterfall"), room_key("small-water_fall"));
        assert_ne!(room_key("Silver Sword"), room_key("Silvers Sword"));
    }

    #[test]
    fn missing_skyblocker_rooms_have_bundled_stella_secret_points() {
        let waypoints: serde_json::Value =
            serde_json::from_str(include_str!("../data/skyblock_core/odin_waypoints.json"))
                .unwrap();
        let routes: serde_json::Value =
            serde_json::from_str(include_str!("../data/skyblock_core/stella_routes.json")).unwrap();
        for name in [
            "Rails",
            "Pirate",
            "Silver Sword",
            "Small Waterfall",
            "Staircase",
        ] {
            let imported = waypoints["rooms"]
                .as_array()
                .unwrap()
                .iter()
                .find(|room| room["name"] == name)
                .unwrap();
            assert_eq!(imported["waypoints"].as_array().unwrap().len(), 0, "{name}");
            let stella = routes["rooms"]
                .as_array()
                .unwrap()
                .iter()
                .find(|room| room["name"] == name)
                .unwrap();
            assert!(
                stella["groups"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|group| group["waypoints"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|wp| matches!(
                            wp["type"].as_str(),
                            Some("CHEST" | "ITEM" | "ESSENCE" | "BAT" | "CRYPT" | "REDSTONE_KEY")
                        ))),
                "{name}"
            );
        }
    }

    #[test]
    fn accepted_partial_room_still_refreshes_until_full() {
        let room = RoomInfo {
            name: "Example".into(),
            cores: vec![11],
            shape: "1x3".into(),
            width: 32,
            height: 96,
        };
        let mut projection = RoomProjection {
            room: room.name.clone(),
            origin_x: -168,
            origin_z: -168,
            rotation: 0,
            width: 32,
            height: 32,
            pivot_x: -168,
            pivot_z: -168,
            terracotta: [-168, 99, -168],
            terracotta_found: true,
            pivot_from_chests: false,
            tiles: HashSet::from([(1, 1)]),
        };
        assert!(projection_complete(&projection, &[room.clone()]));
        assert!(needs_tile_refresh(&projection, &[room.clone()]));
        projection.tiles.extend([(1, 2), (1, 3)]);
        assert!(!needs_tile_refresh(&projection, &[room]));
    }

    #[test]
    fn blaze_health_uses_max_hp_after_slash_and_rejects_malformed_labels() {
        assert_eq!(
            blaze_max_health("[Lv5] \u{e07c} Blaze 1,234/5,678❤"),
            Some(5678)
        );
        assert_eq!(blaze_max_health("[Lvv12] \u{e07c} Blaze 10/20❤"), Some(20));
        assert_eq!(blaze_max_health("[Lv1] \u{e07c} Blaze 10/20"), None);
        assert_eq!(blaze_max_health("[Lv1] \u{e07c} Blaze 10/20❤ extra"), None);
        assert_eq!(blaze_max_health("[Lv1] \u{e07c} Blaze 10/20❤"), Some(20));
        assert_eq!(blaze_max_health("[Lv] \u{e07c} Blaze 10/20❤"), None);
        assert_eq!(blaze_max_health("[Lv1v] \u{e07c} Blaze 10/20❤"), None);
        assert_eq!(blaze_max_health("[Lv1] Blaze 10/20❤"), None);
        assert_eq!(blaze_max_health("[Lv1] \u{e07c} Blaze x/20❤"), None);
        assert_eq!(blaze_max_health("[Lv1] \u{e07c} Blaze 10/❤"), None);
    }

    #[test]
    fn blaze_sort_matches_odin_room_directions() {
        let mut lower = vec![(100, "a"), (250, "b"), (50, "c")];
        sort_blazes("Lower Blaze", &mut lower);
        assert_eq!(
            lower.into_iter().map(|(_, name)| name).collect::<Vec<_>>(),
            vec!["b", "a", "c"]
        );
        let mut higher = vec![(100, "a"), (250, "b"), (50, "c")];
        sort_blazes("Higher Blaze", &mut higher);
        assert_eq!(
            higher.into_iter().map(|(_, name)| name).collect::<Vec<_>>(),
            vec!["c", "a", "b"]
        );
    }

    #[test]
    fn npc_chat_parser_requires_odin_prefix_and_separator() {
        assert_eq!(
            parse_npc_message("[NPC] Barry: The reward is in my chest."),
            Some(("Barry", "The reward is in my chest."))
        );
        assert_eq!(
            parse_npc_message("  [NPC] Name:With Colon: hello  "),
            Some(("Name:With Colon", "hello"))
        );
        assert_eq!(parse_npc_message("[NPC] Barry The reward"), None);
        assert_eq!(parse_npc_message("[PLAYER] Barry: hi"), None);
        assert_eq!(parse_npc_message("[NPC] : hi"), None);
        assert_eq!(parse_npc_message("[NPC] Barry: "), None);
    }

    #[test]
    fn weirdo_messages_match_odin_solution_wrong_and_irrelevant_sets() {
        for message in [
            "The reward is not in my chest!",
            "At least one of them is lying, and the reward is not in Bob's chest.",
            "At least one of them is lying, and the reward is not in Bob's chest",
            "My chest doesn't have the reward. We are all telling the truth.",
            "My chest doesn't have the reward. We are all telling the truth",
            "My chest has the reward and I'm telling the truth!",
            "The reward isn't in any of our chests.",
            "The reward isn't in any of our chests",
            "Both of them are telling the truth. Also, Alice has the reward in their chest.",
            "Both of them are telling the truth. Also, Alice has the reward in their chest",
        ] {
            assert_eq!(
                classify_weirdo_message(message),
                WeirdoClue::Correct,
                "{message}"
            );
        }
        for message in [
            "One of us is telling the truth!",
            "They are both telling the truth. The reward isn't in Bob's chest.",
            "We are all telling the truth!",
            "Bob is telling the truth and the reward is in his chest.",
            "My chest doesn't have the reward. At least one of the others is telling the truth!",
            "One of the others is lying.",
            "They are both telling the truth, the reward is in Bob's chest.",
            "They are both lying, the reward is in my chest!",
            "The reward is in my chest.",
            "The reward is not in my chest. They are both lying.",
            "Bob is telling the truth.",
            "My chest has the reward.",
        ] {
            assert_eq!(
                classify_weirdo_message(message),
                WeirdoClue::Wrong,
                "{message}"
            );
        }
        for message in [
            "Hello there!",
            "Bob is telling the truth",
            "My chest has the reward",
            " is telling the truth.",
            "The reward is in my chest..",
            "My chest doesn't have the reward. We are all telling the truth..",
            "At least one of them is lying, and the reward is not in 's chest.",
            "They are both telling the truth. The reward isn't in 's chest.",
        ] {
            assert_eq!(
                classify_weirdo_message(message),
                WeirdoClue::Irrelevant,
                "{message}"
            );
        }
    }

    #[test]
    fn weirdo_chest_position_follows_odin_room_rotation() {
        let npc = [10.7, 70.2, 20.3];
        assert_eq!(weirdo_chest_position(npc, 0), Some([10, 69, 19]));
        assert_eq!(weirdo_chest_position(npc, 1), Some([9, 69, 20]));
        assert_eq!(weirdo_chest_position(npc, 2), Some([8, 69, 19]));
        assert_eq!(weirdo_chest_position(npc, 3), Some([9, 69, 18]));
        assert_eq!(weirdo_chest_position(npc, 4), None);
        assert_eq!(weirdo_chest_position([f64::NAN, 70.0, 0.0], 0), None);
    }

    #[test]
    fn weirdo_state_distinguishes_unknown_insufficient_and_suggested() {
        let scope = (1, 1);
        let a = [10, 69, 20];
        let b = [11, 69, 20];
        let c = [12, 69, 20];

        let mut state = WeirdosState::default();
        assert_eq!(state.status, SolverStatus::Unknown);
        record_weirdo_clue(&mut state, scope, None, WeirdoClue::Correct);
        assert_eq!(state.status, SolverStatus::InsufficientEvidence);
        assert!(state.correct.is_none());

        let mut state = WeirdosState::default();
        record_weirdo_clue(&mut state, scope, Some(a), WeirdoClue::Wrong);
        assert_eq!(state.status, SolverStatus::Suggested);
        assert!(state.wrong.contains(&a));
        assert!(state.correct.is_none());
        record_weirdo_clue(&mut state, scope, Some(b), WeirdoClue::Correct);
        assert_eq!(state.correct, Some(b));
        record_weirdo_clue(&mut state, scope, Some(b), WeirdoClue::Correct);
        record_weirdo_clue(&mut state, scope, Some(a), WeirdoClue::Wrong);
        assert_eq!(state.status, SolverStatus::Suggested);
        assert_eq!(state.correct, Some(b));
        assert_eq!(state.wrong.len(), 1);
        record_weirdo_clue(&mut state, scope, Some(c), WeirdoClue::Correct);
        assert!(state.conflict);
        assert_eq!(state.status, SolverStatus::InsufficientEvidence);
        assert!(state.correct.is_none());
        assert!(state.wrong.is_empty());
        record_weirdo_clue(&mut state, scope, Some(c), WeirdoClue::Correct);
        record_weirdo_clue(&mut state, scope, Some(b), WeirdoClue::Wrong);
        assert_eq!(state.status, SolverStatus::InsufficientEvidence);
        assert!(state.correct.is_none());
        assert!(state.wrong.is_empty());

        record_weirdo_clue(&mut state, (2, 2), Some(a), WeirdoClue::Correct);
        assert!(!state.conflict);
        assert_eq!(state.scope, Some((2, 2)));
        assert_eq!(state.status, SolverStatus::Suggested);
        assert_eq!(state.correct, Some(a));
    }

    #[test]
    fn weirdo_state_invalidates_on_room_and_zone_changes() {
        let a = [10, 69, 20];
        let mut state = WeirdosState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            correct: Some(a),
            wrong: HashSet::default(),
            conflict: false,
        };
        invalidate_weirdos_scope(&mut state, Some("Three Weirdos"), Some((1, 1)));
        assert_eq!(state.status, SolverStatus::Suggested);
        assert_eq!(state.correct, Some(a));

        invalidate_weirdos_scope(&mut state, Some("Three Weirdos"), Some((2, 2)));
        assert_eq!(state.status, SolverStatus::Unknown);
        assert!(state.correct.is_none());
        assert_eq!(state.scope, None);

        let mut state = WeirdosState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            correct: Some(a),
            wrong: HashSet::default(),
            conflict: false,
        };
        invalidate_weirdos_scope(&mut state, Some("Lower Blaze"), Some((1, 1)));
        assert_eq!(state.status, SolverStatus::Unknown);
        assert!(state.correct.is_none());
        assert_eq!(state.scope, None);

        let mut state = WeirdosState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            correct: Some(a),
            wrong: HashSet::default(),
            conflict: false,
        };
        invalidate_weirdos_scope(&mut state, Some("Three Weirdos"), None);
        assert_eq!(state.status, SolverStatus::Unknown);
        assert!(state.correct.is_none());
        assert_eq!(state.scope, None);
    }

    #[test]
    fn config_exposes_dedicated_puzzle_solver_switches() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../data/skyblock_core/config.json")).unwrap();
        for key in [
            "blaze",
            "three_weirdos",
            "tic_tac_toe",
            "boulder",
            "creeper_beams",
            "quiz",
            "ice_fill",
            "water_board",
            "teleport_maze",
        ] {
            assert_eq!(
                config["puzzle_solvers"][key],
                serde_json::json!(true),
                "{key}"
            );
        }
        let defaults = Config::default();
        assert!(defaults.puzzle_tic_tac_toe);
        assert!(defaults.puzzle_boulder);
        assert!(defaults.puzzle_creeper_beams);
        assert!(defaults.puzzle_quiz);
        assert!(defaults.puzzle_ice_fill);
        assert!(!defaults.puzzle_ice_path);
        assert!(defaults.puzzle_water_board);
        assert!(defaults.puzzle_teleport_maze);
        for key in [
            "terminal_solvers",
            "alerts",
            "run_timers",
            "minimap",
            "highlight_secret_bats",
            "highlight_hidden_mobs",
        ] {
            assert_eq!(
                config["dungeon_features"][key],
                serde_json::json!(true),
                "{key}"
            );
        }
    }

    fn test_room_projection(room: &str, rotation: u8) -> RoomProjection {
        RoomProjection {
            room: room.into(),
            origin_x: -168,
            origin_z: -168,
            rotation,
            width: 32,
            height: 32,
            pivot_x: -168,
            pivot_z: -168,
            terracotta: [-168, 99, -168],
            terracotta_found: true,
            pivot_from_chests: false,
            tiles: HashSet::from([(1, 1)]),
        }
    }

    #[test]
    fn boulder_grid_reads_odin_order_and_treats_all_air_ids_as_zero() {
        let all_air = boulder_grid_key(|x, z| {
            let id = match (x, z) {
                (24, 24) => "minecraft:air",
                (6, 9) => "minecraft:cave_air",
                (12, 15) => "minecraft:void_air",
                _ => "minecraft:stone",
            };
            Some(id.to_owned())
        })
        .unwrap();
        assert_eq!(all_air.len(), 42);
        let index = |x: i32, z: i32| -> usize {
            let row = ((24 - z) / 3) as usize;
            let col = ((24 - x) / 3) as usize;
            row * 7 + col
        };
        assert_eq!(all_air.as_bytes()[index(24, 24)], b'0');
        assert_eq!(all_air.as_bytes()[index(6, 9)], b'0');
        assert_eq!(all_air.as_bytes()[index(12, 15)], b'0');
        assert_eq!(all_air.as_bytes()[index(21, 24)], b'1');
        assert_eq!(all_air.as_bytes()[0], b'0', "first cell is x=24,z=24");
        assert_eq!(all_air.as_bytes()[41], b'0', "last cell is x=6,z=9");

        let mut visited = Vec::new();
        let seen = boulder_grid_key(|x, z| {
            visited.push((x, z));
            Some("minecraft:stone".to_owned())
        })
        .unwrap();
        assert_eq!(seen.len(), 42);
        assert_eq!(visited.first(), Some(&(24, 24)));
        assert_eq!(visited.get(1), Some(&(21, 24)));
        assert_eq!(visited.get(6), Some(&(6, 24)));
        assert_eq!(visited.get(7), Some(&(24, 21)));
        assert_eq!(visited.last(), Some(&(6, 9)));

        assert_eq!(
            boulder_grid_key(|x, z| {
                if (x, z) == (15, 18) {
                    None
                } else {
                    Some("minecraft:air".to_owned())
                }
            }),
            None
        );
    }

    #[test]
    fn boulder_solution_lookup_preserves_order_and_rotation() {
        let key = "010000010111101001010011100000101110000111";
        let projection = test_room_projection("Boulder", 1);
        let steps = boulder_steps_for_grid(key, &projection).unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(
            steps[0],
            BoulderStep {
                render: project_room_block(&projection, [22, 65, 15]),
                click: project_room_block(&projection, [23, 65, 15]),
            }
        );
        assert_eq!(
            steps[1],
            BoulderStep {
                render: project_room_block(&projection, [19, 65, 21]),
                click: project_room_block(&projection, [20, 65, 21]),
            }
        );
        assert_eq!(
            project_room_block(&projection, [22, 65, 15]),
            [-15 - 168, 65, 22 - 168]
        );
        assert_eq!(boulder_steps_for_grid("unknown", &projection), None);
    }

    #[test]
    fn boulder_click_consumption_removes_first_matching_step_only() {
        let first = BoulderStep {
            render: [0, 65, 0],
            click: [1, 65, 0],
        };
        let duplicate_click = BoulderStep {
            render: [2, 65, 0],
            click: [1, 65, 0],
        };
        let last = BoulderStep {
            render: [3, 65, 0],
            click: [4, 65, 0],
        };
        let mut state = BoulderState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            grid: "grid".into(),
            steps: vec![first, duplicate_click, last],
        };
        assert_eq!(boulder_render_step(&state), Some(first));
        consume_boulder_click(&mut state, [1, 65, 0]);
        assert_eq!(state.steps, vec![duplicate_click, last]);
        assert_eq!(boulder_render_step(&state), Some(duplicate_click));
        consume_boulder_click(&mut state, [9, 65, 9]);
        assert_eq!(state.steps.len(), 2);
        consume_boulder_click(&mut state, [4, 65, 0]);
        assert_eq!(state.steps, vec![duplicate_click]);
        let mut insufficient = BoulderState {
            scope: Some((1, 1)),
            status: SolverStatus::InsufficientEvidence,
            grid: String::new(),
            steps: vec![duplicate_click],
        };
        consume_boulder_click(&mut insufficient, [1, 65, 0]);
        assert_eq!(insufficient.steps.len(), 1);
        assert_eq!(boulder_render_step(&insufficient), None);
    }

    #[test]
    fn boulder_and_beams_states_invalidate_on_room_and_scope_changes() {
        let step = BoulderStep {
            render: [0, 65, 0],
            click: [1, 65, 0],
        };
        let mut boulder = BoulderState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            grid: "grid".into(),
            steps: vec![step],
        };
        invalidate_boulder_scope(&mut boulder, Some("Boulder"), Some((1, 1)));
        assert_eq!(boulder.status, SolverStatus::Suggested);
        assert_eq!(boulder.steps, vec![step]);
        invalidate_boulder_scope(&mut boulder, Some("Boulder"), Some((2, 2)));
        assert_eq!(boulder.status, SolverStatus::Unknown);
        assert!(boulder.steps.is_empty());
        assert_eq!(boulder.scope, None);

        let pair = BeamPair {
            first: [0, 70, 0],
            second: [1, 70, 0],
            color: beam_color(0),
        };
        let mut beams = BeamsState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            pairs: vec![pair],
            chest_found: false,
        };
        invalidate_beams_scope(&mut beams, Some("Creeper Beams"), Some((1, 1)));
        assert_eq!(beams.status, SolverStatus::Suggested);
        invalidate_beams_scope(&mut beams, Some("Creeper Beams"), Some((2, 2)));
        assert_eq!(beams.status, SolverStatus::Unknown);
        assert!(beams.pairs.is_empty());
        assert_eq!(beams.scope, None);
        beams = BeamsState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            pairs: vec![pair],
            chest_found: false,
        };
        invalidate_beams_scope(&mut beams, Some("Boulder"), Some((1, 1)));
        assert!(beams.pairs.is_empty());
        assert_eq!(beams.scope, None);
        beams = BeamsState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            pairs: vec![pair],
            chest_found: false,
        };
        invalidate_beams_scope(&mut beams, Some("Creeper Beams"), None);
        assert!(beams.pairs.is_empty());
    }

    #[test]
    fn beams_cycle_colors_and_validate_both_sea_lantern_endpoints() {
        assert_eq!(beam_color(0), 0xffffaa00);
        assert_eq!(beam_color(1), 0xff55ff55);
        assert_eq!(beam_color(2), 0xffff55ff);
        assert_eq!(beam_color(3), 0xff00aaaa);
        assert_eq!(beam_color(4), 0xffffff55);
        assert_eq!(beam_color(5), 0xffaa0000);
        assert_eq!(beam_color(6), 0xffffffff);
        assert_eq!(beam_color(7), 0xffaa00aa);
        assert_eq!(beam_color(8), 0xffffaa00);
        assert_eq!(beam_color(13), 0xffaa0000);

        let mut projection = test_room_projection("Creeper Beams", 0);
        projection.pivot_x = 0;
        projection.pivot_z = 0;
        let pairs = [
            [10, 70, 10, 11, 70, 10],
            [20, 70, 20, 21, 70, 20],
            [10, 70, 10, 12, 70, 10],
            [30, 70, 30, 31, 70, 30],
        ];
        let valid = beam_pairs(&projection, &pairs, |pos| {
            let id = match pos {
                [10, 70, 10]
                | [11, 70, 10]
                | [12, 70, 10]
                | [20, 70, 20]
                | [30, 70, 30]
                | [31, 70, 30] => "minecraft:sea_lantern",
                [21, 70, 20] => "minecraft:prismarine",
                _ => "minecraft:air",
            };
            Some(id.to_owned())
        })
        .unwrap();
        assert_eq!(valid.len(), 2);
        assert_eq!(
            valid[0],
            BeamPair {
                first: [10, 70, 10],
                second: [12, 70, 10],
                color: beam_color(2),
            }
        );
        assert_eq!(
            valid[1],
            BeamPair {
                first: [30, 70, 30],
                second: [31, 70, 30],
                color: beam_color(3),
            }
        );
        assert_eq!(
            beam_pairs(&projection, &pairs, |pos| {
                if pos == [21, 70, 20] {
                    None
                } else {
                    Some("minecraft:sea_lantern".to_owned())
                }
            }),
            None,
            "an unreadable endpoint prevents any suggestion"
        );
        let none_valid = beam_pairs(&projection, &pairs, |_| Some("minecraft:air".to_owned()));
        assert_eq!(none_valid, Some(Vec::new()));
    }

    #[test]
    fn beams_pair_geometry_follows_room_rotation_and_chest_suppresses_render() {
        let mut projection = test_room_projection("Creeper Beams", 1);
        projection.pivot_x = 100;
        projection.pivot_z = 200;
        let pairs = [[15, 74, 15, 15, 84, 13]];
        let valid = beam_pairs(&projection, &pairs, |pos| {
            let id = if pos == [85, 74, 215] || pos == [87, 84, 215] {
                "minecraft:sea_lantern"
            } else {
                "minecraft:air"
            };
            Some(id.to_owned())
        })
        .unwrap();
        assert_eq!(valid.len(), 1);
        assert_eq!(valid[0].first, [85, 74, 215]);
        assert_eq!(valid[0].second, [87, 84, 215]);
        assert_eq!(valid[0].color, beam_color(0));

        let mut state = BeamsState {
            scope: Some((1, 1)),
            status: SolverStatus::Suggested,
            pairs: valid.clone(),
            chest_found: false,
        };
        assert_eq!(beams_render_pairs(&state), Some(valid.as_slice()));
        state.chest_found = true;
        assert_eq!(beams_render_pairs(&state), None);
        state.chest_found = false;
        state.status = SolverStatus::InsufficientEvidence;
        assert_eq!(beams_render_pairs(&state), None);
    }

    #[test]
    fn special_dungeon_outlines_require_a_matching_entity() {
        let config = Config::default();
        assert_eq!(
            dungeon_special_outline("minecraft:bat", None, &config),
            Some(0x55ff55)
        );
        assert_eq!(
            dungeon_special_outline("minecraft:enderman", Some("§cFel 100❤"), &config),
            Some(0xff55ff)
        );
        assert_eq!(
            dungeon_special_outline("minecraft:zombie", Some("Shadow Assassin"), &config),
            Some(0xff55ff)
        );
        assert_eq!(
            dungeon_special_outline("minecraft:zombie", Some("Feline"), &config),
            None
        );
        assert_eq!(
            dungeon_special_outline("minecraft:zombie", None, &config),
            None
        );
    }

    #[test]
    fn watcher_score_and_cooldowns_require_real_evidence() {
        let mut hud = HudState::default();
        update_hud_from_line(&mut hud, "Bonzo's Mask is in your inventory");
        assert!(hud.timers.is_empty());
        update_hud_from_line(&mut hud, "Your Bonzo's Mask saved you!");
        assert_eq!(hud.timers[0].2, Duration::from_secs(360));
        update_hud_from_line(&mut hud, "Your Spirit Mask saved you!");
        assert_eq!(hud.timers[1].2, Duration::from_secs(30));
        update_hud_from_line(&mut hud, "[BOSS] The Watcher: That will be enough for now.");
        assert!(hud.blood_ready_at.is_some());
        update_hud_from_line(&mut hud, "[BOSS] Maxor: There you are!");
        assert!(hud.boss_started);
        assert_eq!(
            hud.splits.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            vec!["Blood", "Boss", "Maxor"]
        );
        update_hud_from_line(&mut hud, "[BOSS] Maxor: There you are!");
        assert_eq!(hud.splits.len(), 3);
        update_hud_from_tab(&mut hud, "Dungeon Score: 269\n");
        assert_eq!(hud.announced_score, 0);
        update_hud_from_tab(&mut hud, "Dungeon Score: 270\n");
        assert_eq!(hud.announced_score, 270);
        update_hud_from_tab(&mut hud, "Dungeon Score: 300\n");
        assert_eq!(hud.announced_score, 300);
        update_hud_from_tab(&mut hud, "Floor 7    Dungeon Score: 286    Crypts: 9");
        assert_eq!(hud.score.as_deref(), Some("286"));
        assert_eq!(hud.crypts.as_deref(), Some("Crypts: 9"));
        update_hud_from_line(&mut hud, "❤ 1,234/2,000   ❈ 456   ❁ 789   ✎ 321/654");
        assert_eq!(hud.stats.health, Some((1234, 2000)));
        assert_eq!(hud.stats.defense, Some(456));
        assert_eq!(hud.stats.vitality, Some(789));
        assert_eq!(hud.stats.mana, Some((321, 654)));
        assert_eq!(
            dungeon_score_from_parts("Skill: 100\nExplore: 85\nSpeed: 90\nBonus: 25"),
            Some(300)
        );
        assert_eq!(
            dungeon_score_from_parts("Skill: 100\nExplore: 85\nSpeed: 90"),
            None
        );
        assert_eq!(format_run_duration(Duration::from_secs(125)), "02:05");
    }

    #[test]
    fn terminal_parsers_and_color_aliases_are_unambiguous() {
        assert_eq!(
            terminal_kind("What starts with: 'A'?"),
            Some(TerminalKind::Starts('a'))
        );
        assert_eq!(
            terminal_kind("Select all the Light Gray items!"),
            Some(TerminalKind::Colors("light_gray"))
        );
        assert_eq!(
            terminal_kind("Change all to same color!"),
            Some(TerminalKind::Rubix)
        );
        assert_eq!(
            terminal_kind("Click the button on time!"),
            Some(TerminalKind::Melody)
        );
        assert_eq!(
            terminal_kind("Select all the SILVER items!"),
            Some(TerminalKind::Colors("light_gray"))
        );
        assert_eq!(terminal_kind("Harp - Melody"), None);
        assert_eq!(terminal_kind("What starts with: 'Ap'?"), None);
        assert_eq!(terminal_item_color("minecraft:gray_dye"), Some("gray"));
        assert_eq!(
            terminal_item_color("minecraft:light_gray_wool"),
            Some("light_gray")
        );
        assert_eq!(
            terminal_item_color("minecraft:lime_stained_glass"),
            Some("lime")
        );
        for (item, expected) in [
            ("ink_sac", "black"),
            ("dandelion", "yellow"),
            ("lapis_lazuli", "blue"),
            ("cocoa_beans", "brown"),
            ("bone_meal", "white"),
        ] {
            assert_eq!(
                terminal_item_color(&format!("minecraft:{item}")),
                Some(expected)
            );
        }
    }

    #[test]
    fn terminal_rubix_chooses_fewest_signed_clicks_without_interaction() {
        let board = [0, 0, 0, 0, 1, 0, 0, 4, 0];
        let slots = [12, 13, 14, 21, 22, 23, 30, 31, 32];
        let colors = ["red", "orange", "yellow", "green", "blue"];
        let items: Vec<_> = slots
            .iter()
            .zip(board)
            .map(|(&slot, color)| {
                (
                    slot,
                    format!("minecraft:{}_stained_glass_pane", colors[color]),
                    String::new(),
                    false,
                    1,
                )
            })
            .collect();
        let highlights = terminal_highlights(TerminalKind::Rubix, &items);
        assert_eq!(
            highlights
                .iter()
                .map(|(slot, _, label)| (*slot, label.as_deref()))
                .collect::<Vec<_>>(),
            vec![(22, Some("-1")), (31, Some("1"))]
        );
        assert_eq!(rubix_delta(0, 3), 2);
        assert_eq!(rubix_delta(0, 2), -2);
    }

    #[test]
    fn terminal_order_and_panes_only_mark_unfinished_slots() {
        let items = vec![
            (
                11,
                "minecraft:red_stained_glass_pane".to_owned(),
                "".to_owned(),
                false,
                3,
            ),
            (
                12,
                "minecraft:green_stained_glass_pane".to_owned(),
                "".to_owned(),
                false,
                1,
            ),
            (
                13,
                "minecraft:red_stained_glass_pane".to_owned(),
                "".to_owned(),
                false,
                5,
            ),
        ];
        assert_eq!(
            terminal_highlights(TerminalKind::Order, &items)
                .iter()
                .map(|a| a.0)
                .collect::<Vec<_>>(),
            vec![11, 13]
        );
        assert_eq!(
            terminal_highlights(TerminalKind::Panes, &items)
                .iter()
                .map(|a| a.0)
                .collect::<Vec<_>>(),
            vec![11, 13]
        );
        let melody = vec![
            (
                3,
                "minecraft:magenta_stained_glass_pane".to_owned(),
                "".to_owned(),
                false,
                1,
            ),
            (
                21,
                "minecraft:lime_stained_glass_pane".to_owned(),
                "".to_owned(),
                false,
                1,
            ),
            (
                16,
                "minecraft:lime_terracotta".to_owned(),
                "".to_owned(),
                false,
                1,
            ),
            (25, "minecraft:clay".to_owned(), "".to_owned(), false, 1),
            (34, "minecraft:clay".to_owned(), "".to_owned(), false, 1),
        ];
        assert_eq!(
            terminal_highlights(TerminalKind::Melody, &melody)
                .iter()
                .map(|a| a.0)
                .collect::<Vec<_>>(),
            vec![3, 39, 21, 16]
        );
        let starts = vec![
            (
                10,
                "minecraft:arrow".to_owned(),
                "Apple".to_owned(),
                false,
                1,
            ),
            (11, "minecraft:arrow".to_owned(), "Axe".to_owned(), true, 1),
        ];
        assert_eq!(
            terminal_highlights(TerminalKind::Starts('a'), &starts)
                .iter()
                .map(|a| a.0)
                .collect::<Vec<_>>(),
            vec![10]
        );
    }

    #[test]
    fn tic_tac_toe_stays_insufficient_without_a_complete_board() {
        let mut state = tic_tac_toe_state_from_frames(
            (1, 1),
            vec![([1, 70, 2], 0), ([0, 70, 1], 0), ([1, 70, 2], 0)],
        );
        assert_eq!(state.scope, Some((1, 1)));
        assert_eq!(state.status, SolverStatus::InsufficientEvidence);
        assert_eq!(state.frames, vec![[0, 70, 1], [1, 70, 2]]);
        let empty = tic_tac_toe_state_from_frames((1, 1), Vec::new());
        assert_eq!(empty.status, SolverStatus::InsufficientEvidence);
        assert!(empty.frames.is_empty());

        invalidate_tic_tac_toe_scope(&mut state, Some("Tic Tac Toe"), Some((1, 1)));
        assert_eq!(state.status, SolverStatus::InsufficientEvidence);
        invalidate_tic_tac_toe_scope(&mut state, Some("Tic Tac Toe"), Some((2, 2)));
        assert_eq!(state.status, SolverStatus::Unknown);
        assert!(state.frames.is_empty());
        assert_eq!(state.scope, None);
    }

    #[test]
    fn tic_tac_toe_reads_reference_map_colors_and_suggests_forced_win() {
        let mut x = vec![0; 128 * 128];
        let mut o = x.clone();
        x[8256] = 114;
        o[8256] = 33;
        assert_eq!(tic_tac_toe_map_player(&x), Some(b'X'));
        assert_eq!(tic_tac_toe_map_player(&o), Some(b'O'));
        x[8256] = 0;
        assert_eq!(tic_tac_toe_map_player(&x), None);

        // On this vertical board O wins at the top right; X has just played.
        let marks = [b'O', b'O', 0, b'X', b'X', 0, b'X', 0, 0];
        let frames = (0..9)
            .map(|index| {
                (
                    [8, 72 - (index / 3) as i32, 15 + (index % 3) as i32],
                    marks[index],
                )
            })
            .collect();
        let state = tic_tac_toe_state_from_frames((1, 1), frames);
        assert_eq!(state.status, SolverStatus::Suggested);
        assert_eq!(state.board, marks);
        assert_eq!(state.best_moves, vec![[8, 72, 17]]);
        let frames = (0..9)
            .map(|index| {
                (
                    [8, 72 - (index / 3) as i32, 15 + (index % 3) as i32],
                    if index == 2 { 0xfe } else { marks[index] },
                )
            })
            .collect();
        let unknown = tic_tac_toe_state_from_frames((1, 1), frames);
        assert_eq!(unknown.status, SolverStatus::InsufficientEvidence);
        assert!(unknown.best_moves.is_empty());
    }

    #[test]
    fn tic_tac_toe_matches_installed_skyblocker_for_every_nonterminal_o_turn() {
        let oracle = include_str!("../tools/skyblocker_ttt_oracle.txt");
        let mut checked = 0;
        for line in oracle.lines().filter(|l| !l.starts_with('#')) {
            let (encoded, mask) = line.split_once(' ').unwrap();
            let mut encoded: usize = encoded.parse().unwrap();
            let expected: u16 = mask.parse().unwrap();
            let board = std::array::from_fn(|_| {
                let cell = match encoded % 3 {
                    1 => b'X',
                    2 => b'O',
                    _ => 0,
                };
                encoded /= 3;
                cell
            });
            let actual = ttt_best_moves(board)
                .into_iter()
                .fold(0u16, |m, i| m | (1 << i));
            assert_eq!(actual, expected, "board={board:?}");
            checked += 1;
        }
        assert_eq!(checked, 2097);
    }

    #[test]
    fn tic_tac_toe_sparse_maps_follow_skyblocker_geometry_in_all_rotations() {
        for rotation in 0..4 {
            let mut projection = test_room_projection("Tic Tac Toe", rotation);
            projection.pivot_x = -42;
            projection.pivot_z = -42;
            let marks = [b'O', b'O', 0, b'X', b'X', 0, b'X', 0, 0];
            let positions: [[i32; 3]; 9] = std::array::from_fn(|i| {
                let (x, z) = project_room_coords(8.0, (17 - i % 3) as f64, &projection);
                [x as i32, 72 - (i / 3) as i32, z as i32]
            });
            let mut maps = marks
                .iter()
                .enumerate()
                .filter_map(|(i, mark)| match mark {
                    b'X' => Some((positions[i], Some(114))),
                    b'O' => Some((positions[i], Some(33))),
                    _ => None,
                })
                .collect::<Vec<_>>();
            maps.push(([400, 71, 400], None));
            let solved = tic_tac_toe_state_from_maps((4, 4), &projection, &maps);
            assert_eq!(solved.status, SolverStatus::Suggested);
            assert_eq!(solved.board, marks);
            assert_eq!(solved.best_moves, vec![positions[2]]);
            if rotation == 2 {
                assert_eq!(solved.best_moves, vec![[-50, 72, -57]]);
            }
            maps[0].1 = None;
            let missing = tic_tac_toe_state_from_maps((4, 4), &projection, &maps);
            assert_eq!(missing.status, SolverStatus::InsufficientEvidence);
            assert!(missing.best_moves.is_empty());
            maps[0].1 = Some(5);
            assert!(
                tic_tac_toe_state_from_maps((4, 4), &projection, &maps)
                    .best_moves
                    .is_empty()
            );
            assert!(
                tic_tac_toe_state_from_maps((4, 4), &projection, &[])
                    .best_moves
                    .is_empty()
            );
        }
    }

    #[test]
    fn tic_tac_toe_suggests_only_on_players_turn_and_clears_after_win() {
        let projection = test_room_projection("Tic Tac Toe", 0);
        let mut maps = vec![([-160, 72, -151], Some(114))];
        let first = tic_tac_toe_state_from_maps((1, 1), &projection, &maps);
        assert_eq!(first.status, SolverStatus::Suggested);
        assert_eq!(first.best_moves, vec![[-160, 71, -152]]);
        maps.push(([-160, 71, -152], Some(33)));
        assert!(
            tic_tac_toe_state_from_maps((1, 1), &projection, &maps)
                .best_moves
                .is_empty()
        );
        maps.extend([
            ([-160, 72, -152], Some(114)),
            ([-160, 70, -151], Some(33)),
            ([-160, 72, -153], Some(114)),
        ]);
        assert!(
            tic_tac_toe_state_from_maps((1, 1), &projection, &maps)
                .best_moves
                .is_empty()
        );
    }

    #[test]
    fn tic_tac_toe_renders_one_reference_green_box() {
        let mut lines = Vec::new();
        let mut quads = Vec::new();
        add_tic_tac_toe_move(&mut lines, &mut quads, [-50, 72, -57]);
        assert_eq!(lines.len(), 12);
        assert_eq!(quads.len(), 6);
        assert!(
            lines
                .iter()
                .all(|l| l.color == 0xff00ff00 && l.width == 5.0)
        );
        assert!(quads.iter().all(|q| q.color == 0x8000ff00));
        assert!(lines.iter().all(|l| [l.from, l.to].iter().all(
            |p| (-50.0..=-49.0).contains(&p[0])
                && (72.0..=73.0).contains(&p[1])
                && (-57.0..=-56.0).contains(&p[2])
        )));
    }

    #[test]
    fn ice_fill_finds_a_deterministic_hamiltonian_path() {
        let board = [true, true, true, true, true, true, true, true, true];
        let path = ice_fill_path(3, 3, &board).expect("3x3 has a Hamiltonian path");
        assert_eq!(path.len(), 9);
        let unique = path.iter().copied().collect::<HashSet<_>>();
        assert_eq!(unique.len(), 9);
        for pair in path.windows(2) {
            assert_eq!(
                (pair[0].0.abs_diff(pair[1].0) + pair[0].1.abs_diff(pair[1].1)),
                1
            );
        }
    }

    #[test]
    fn ice_fill_rejects_missing_or_disconnected_cells() {
        assert_eq!(ice_fill_path(2, 2, &[true, false, false, true]), None);
        assert_eq!(ice_fill_path(2, 2, &[true, true, true]), None);
    }

    #[test]
    fn ice_path_bfs_slides_until_a_wall() {
        // The middle cell is the only landing point from either side.
        let open = [true, true, true, false, true, false, true, true, true];
        let path = ice_path_solution(3, 3, &open, (0, 0), (2, 0)).unwrap();
        assert_eq!(path, vec![(0, 0), (2, 0)]);
        assert_eq!(ice_path_solution(3, 3, &open, (0, 0), (1, 1)), None);
    }

    #[test]
    fn quiz_parser_keeps_question_and_three_answer_choices() {
        let parsed =
            parse_quiz_question("[NPC] Oruo the Omniscient: What is 2+2? A) 3 B) 4 C) 5").unwrap();
        assert_eq!(parsed.0, "What is 2+2?");
        assert_eq!(parsed.1, ["3", "4", "5"]);
    }

    #[test]
    fn quiz_chat_answer_uses_verified_corner_geometry_before_stands_spawn() {
        for rotation in 0..4 {
            let mut projection = test_room_projection("Quiz", rotation);
            (projection.pivot_x, projection.pivot_z) = match rotation {
                0 => (-168, -168),
                1 => (-136, -168),
                2 => (-136, -136),
                _ => (-168, -136),
            };
            let mut state = QuizState::default();
            update_quiz_from_chat(
                &mut state,
                &projection,
                (1, 1),
                "What is the name of the vendor in the Hub who sells stained glass?",
            );
            update_quiz_from_chat(&mut state, &projection, (1, 1), "ⓐ Wool Weaver");
            assert_eq!(state.answer, Some('a'));
            assert_eq!(state.status, SolverStatus::Suggested);
            assert_eq!(
                state.choices,
                quiz_choice_positions(&projection).unwrap().map(Some)
            );
            update_quiz_from_chat(&mut state, &projection, (1, 1), "ⓑ A different answer");
            assert_eq!(
                state.choices,
                quiz_choice_positions(&projection).unwrap().map(Some)
            );
            update_quiz_from_chat(
                &mut state,
                &projection,
                (1, 1),
                "How many Fairy Souls are there in Deep Caverns?",
            );
            assert_eq!(state.answer, None);
            assert_eq!(state.choices, [None; 3]);
            update_quiz_from_chat(&mut state, &projection, (1, 1), "ⓒ 22 Fairy Souls");
            assert_eq!(state.answer, Some('c'));
            assert_eq!(state.status, SolverStatus::Suggested);
        }
    }

    #[test]
    fn quiz_corner_positions_match_measured_stands_in_two_rotations() {
        let mut projection = test_room_projection("Quiz", 1);
        projection.origin_x = -72;
        projection.pivot_x = -42;
        assert_eq!(
            quiz_choice_positions(&projection),
            Some([[-48, 70, -148], [-51, 70, -153], [-48, 70, -158]])
        );
        projection.rotation = 2;
        projection.origin_x = -200;
        projection.origin_z = -104;
        projection.pivot_x = -170;
        projection.pivot_z = -74;
        assert_eq!(
            quiz_choice_positions(&projection),
            Some([[-190, 70, -80], [-185, 70, -83], [-180, 70, -80]])
        );
    }

    #[test]
    fn dungeon_hub_overrides_catacombs_mentions_and_exit_is_classified() {
        assert_eq!(
            tab_zone_kind("Area: Dungeon Hub\nParty: Catacombs F7\n"),
            Some("Dungeon Hub")
        );
        assert_eq!(
            tab_zone_kind("Area: The Catacombs\nSecrets Found: 5\n"),
            Some("Catacombs")
        );
        assert_eq!(tab_zone_kind("The Catacombs (F7)\n"), Some("Catacombs"));
        assert_eq!(
            tab_zone_kind("Area: Hub\nCatacombs party\n"),
            Some("Hors-Donjon")
        );
        assert_eq!(tab_zone_kind("Area: Private Island\n"), Some("Hors-Donjon"));
        assert_eq!(tab_zone_kind("Catacombs party\n"), None);
        assert_eq!(tab_zone_kind(""), None);
    }

    #[test]
    fn quiz_armor_stand_markers_preserve_unicode_choice_and_text() {
        assert_eq!(
            quiz_choice_marker(" ⓐ 12 Fairy Souls."),
            Some((0, "12 Fairy Souls."))
        );
        assert_eq!(
            quiz_choice_marker(" ⓑ 8 Fairy Souls."),
            Some((1, "8 Fairy Souls."))
        );
        assert_eq!(
            quiz_choice_marker(" ⓒ 14 Fairy Souls."),
            Some((2, "14 Fairy Souls."))
        );
        assert_eq!(
            quiz_answer("What is the status of Livid"),
            Some("master necromancer")
        );
    }

    #[test]
    fn teleport_maze_marks_only_arrival_pad_after_large_jump() {
        let mut state = TeleportMazeState {
            scope: Some((1, 1)),
            status: SolverStatus::Unknown,
            pads: vec![[0, 69, 0], [10, 69, 10]],
            visited: HashSet::new(),
        };
        record_teleport_jump(&mut state, [1.0, 69.0, 1.0], [10.5, 69.0, 10.5]);
        assert_eq!(state.status, SolverStatus::Suggested);
        assert_eq!(state.visited, HashSet::from([[10, 69, 10]]));
        record_teleport_jump(&mut state, [10.5, 69.0, 10.5], [11.0, 69.0, 10.5]);
        assert_eq!(state.visited.len(), 1);
    }

    #[test]
    fn water_board_recognizes_wool_and_terracotta_variants() {
        assert_eq!(water_board_color("minecraft:red_wool"), Some(0xffff3333));
        assert_eq!(
            water_board_color("minecraft:blue_terracotta"),
            Some(0xff3399ff)
        );
        assert_eq!(water_board_color("minecraft:lever"), None);
    }

    #[test]
    fn water_board_center_offsets_match_skyblocker_for_all_rotations() {
        assert_eq!(water_room_local([0, 56, 4]), [15, 56, 19]);
        assert_eq!(water_room_local([-1, 77, 12]), [14, 77, 27]);
        assert_eq!(water_room_local([1, 78, 12]), [16, 78, 27]);
        assert_eq!(water_room_local(WATER_LEVER_LOCALS[0]), [20, 61, 20]);
        assert_eq!(water_room_local(WATER_LEVER_LOCALS[6]), [15, 60, 5]);
        for rotation in 0..4 {
            let mut projection = test_room_projection("Water Board", rotation);
            projection.pivot_x += if rotation == 1 || rotation == 2 {
                30
            } else {
                0
            };
            projection.pivot_z += if rotation == 2 || rotation == 3 {
                30
            } else {
                0
            };
            for local in [[0, 56, 4], [-1, 77, 12], [1, 78, 12]]
                .into_iter()
                .chain(WATER_LEVER_LOCALS)
            {
                let [x, _, z] = project_room_block(&projection, water_room_local(local));
                assert!(
                    (-168..=-138).contains(&x) && (-168..=-138).contains(&z),
                    "{rotation}: {local:?} -> ({x},{z})"
                );
            }
        }
    }

    #[test]
    fn water_pending_respects_clicks_on_repeated_levers() {
        let mut state = WaterBoardState {
            sequence: vec![
                (6, 0.0, [0, 60, 0]),
                (1, 3.0, [1, 61, 1]),
                (1, 7.0, [1, 61, 1]),
            ],
            ..WaterBoardState::default()
        };
        assert_eq!(water_pending(&state).len(), 3);
        state.clicks[6] = 1;
        state.clicks[1] = 1;
        assert_eq!(water_pending(&state), vec![(1, 7.0, [1, 61, 1])]);
    }

    #[test]
    fn skyblocker_water_switch_pair_and_disagreeing_times() {
        assert_eq!(
            water_variant_from_switches(&HashSet::from([
                "minecraft:quartz_block",
                "minecraft:diamond_block",
                "minecraft:piston_head",
            ])),
            Some(2)
        );
        assert_eq!(
            water_variant_from_switches(&HashSet::from([
                "minecraft:gold_block",
                "minecraft:quartz_block",
                "minecraft:diamond_block",
            ])),
            None
        );
        let variant: serde_json::Value =
            serde_json::from_str(skyblocker_water_override(2, "023").unwrap()).unwrap();
        assert_eq!(variant["gold"], serde_json::json!([0.0, 2.8]));
        assert_eq!(variant["diamond"], serde_json::json!([7.8, 8.6]));
    }

    #[test]
    fn door_passage_opens_with_clear_eye_level_even_if_cap_remains() {
        assert!(!door_passable([false, true, false]));
        assert!(door_passable([true, true, false]));
        assert!(door_passable([false, true, true]));
        assert!(!door_passable([false, false, false]));
    }

    #[test]
    fn received_map_pixels_are_drawn_without_inventing_fog() {
        let mut pixels = vec![0; 128 * 128];
        pixels[0] = 4 << 2 | 2; // vanilla red at full brightness
        pixels[1] = 4 << 2 | 2;
        pixels[128] = 0;
        let runs = dungeon_map_runs(&pixels);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].rect, [8.0, 12.0, 2.0, 1.0]);
        assert_eq!(runs[0].color, 0xffff0000);
        assert!(dungeon_map_runs(&pixels[..100]).is_empty());
    }

    #[test]
    fn received_map_patches_preserve_unmodified_pixels_and_match_row_major_bytes() {
        let mut pixels = vec![0; 128 * 128];
        apply_client_map_patch(&mut pixels, [126, 126, 2, 2], &[18, 30, 34, 50]);
        assert_eq!(&pixels[126 * 128 + 126..127 * 128], &[18, 30]);
        assert_eq!(&pixels[127 * 128 + 126..128 * 128], &[34, 50]);
        apply_client_map_patch(&mut pixels, [127, 126, 1, 1], &[66]);
        assert_eq!(pixels[126 * 128 + 126], 18);
        assert_eq!(pixels[126 * 128 + 127], 66);
        assert_eq!(pixels[127 * 128 + 126], 34);
        assert_eq!(pixels.iter().filter(|&&pixel| pixel != 0).count(), 4);
        // Truncated bytes and patches outside the image cannot clobber it.
        apply_client_map_patch(&mut pixels, [127, 127, 2, 2], &[82]);
        apply_client_map_patch(&mut pixels, [200, 200, 2, 2], &[99; 4]);
        assert_eq!(pixels[16383], 82);
        assert_eq!(pixels.iter().filter(|&&pixel| pixel != 0).count(), 4);
    }

    #[test]
    fn native_map_snapshots_are_id_and_world_scoped_and_update_markers_without_pixels() {
        let level = mod_api::LevelRef::new(
            mod_api::WorldEpoch::new(1),
            mod_api::DimensionKey::OVERWORLD,
        );
        let next = mod_api::LevelRef::new(
            mod_api::WorldEpoch::new(2),
            mod_api::DimensionKey::OVERWORLD,
        );
        let make = |color| ClientMapSnapshot {
            data: mod_api::MapState {
                center: [0, 0],
                scale: 0,
                dimension: "minecraft:overworld".to_owned(),
                locked: false,
                tracking: true,
                unlimited: false,
                colors: vec![color; 128 * 128],
            },
            markers: Vec::new(),
        };
        let mut maps = ClientMapSnapshots::default();
        maps.observe(level, 1024, make(18));
        maps.observe(level, 1025, make(30));
        assert_eq!(maps.get(level, 1024).unwrap().data.colors[0], 18);
        assert!(maps.get(level, 1023).is_none());
        assert!(maps.get(next, 1024).is_none());
        let marker = ClientMapMarker {
            sprite: "map/decorations/frame".to_owned(),
            x: -128,
            z: 127,
            rotation: 4,
        };
        assert_eq!(marker.hud_position(), [8.0, 139.5]);
        let mut changed = make(18);
        changed.markers.push(marker.clone());
        maps.observe(level, 1024, changed);
        assert_eq!(maps.get(level, 1024).unwrap().markers, vec![marker]);
        assert_eq!(maps.get(level, 1024).unwrap().data.colors[0], 18);
        maps.observe(next, 1024, make(34));
        assert!(maps.get(next, 1025).is_none());
        assert_eq!(maps.get(next, 1024).unwrap().data.colors[0], 34);
    }

    #[test]
    fn minimap_rectangles_reconstruct_the_received_pixels_without_spilling() {
        let pixels = (0..128 * 128)
            .map(|index| if index % 129 == 0 { 18 } else { 0 })
            .collect::<Vec<_>>();
        let mut canvas = vec![0; 128 * 128];
        for run in dungeon_map_runs(&pixels) {
            let [x, y, width, height] = run.rect;
            assert_eq!(height, 1.0);
            assert!(x >= 8.0 && x + width <= 136.0);
            assert!(y >= 12.0 && y + height <= 140.0);
            for dx in 0..width as usize {
                let index = (y as usize - 12) * 128 + x as usize - 8 + dx;
                canvas[index] = run.color;
            }
        }
        for (index, &color) in canvas.iter().enumerate() {
            assert_eq!(color, if index % 129 == 0 { 0xffff0000 } else { 0 });
        }
    }

    #[test]
    fn ice_fill_fixed_board_starts_and_ends_on_skyblocker_cells() {
        let board = [false, true, true, true, true, true, true, true, false];
        let path = ice_fill_path_between(3, 3, &board, (1, 2), (1, 0))
            .expect("board with two blocked corners has a solution");
        assert_eq!(path.first(), Some(&(1, 2)));
        assert_eq!(path.last(), Some(&(1, 0)));
        assert_eq!(path.len(), 7);
        assert_eq!(packed_map_color(0), 0);
        assert_eq!(packed_map_color(4 << 2 | 2), 0xffff0000);
    }

    #[test]
    fn ice_fill_barrier_core_from_user_debug_matches_known_room() {
        // U dump, 2026-12-16 16:35:42 UTC, center (-25, -25).
        let signature = [
            "0".repeat(50),
            "Block{minecraft:stone}".repeat(2),
            "Block{minecraft:cobblestone}".to_owned(),
            "Block{minecraft:stone}".repeat(2),
            "Block{minecraft:air}".repeat(13),
            "Block{minecraft:barrier}".to_owned(),
            "Block{minecraft:polished_andesite}".to_owned(),
            "Block{minecraft:ice}".to_owned(),
            "Block{minecraft:air}".repeat(4),
            "Block{minecraft:cobblestone}".to_owned(),
            "Block{minecraft:stone}".repeat(8),
            "Block{minecraft:bedrock}".repeat(2),
            "0".repeat(43),
        ]
        .concat();
        assert_eq!(java_hash(&signature), -1936614296);
        assert_eq!(room_signature_hash(&signature), -1404774853);
        let original = signature.replace("Block{minecraft:barrier}", "Block{minecraft:air}");
        assert_eq!(room_signature_hash(&original), -1404774853);
        let unrelated = "Block{minecraft:stone}Block{minecraft:barrier}";
        assert_eq!(room_signature_hash(unrelated), java_hash(unrelated));
    }

    #[test]
    fn ice_fill_draws_only_red_paths_separated_by_stage() {
        let path = [
            [0, 70, 0],
            [1, 70, 0],
            [1, 70, 1],
            [2, 71, 3],
            [3, 71, 3],
            [4, 72, 5],
            [4, 72, 6],
        ];
        let mut lines = Vec::new();
        add_ice_fill_path(&mut lines, &path);
        assert_eq!(
            lines,
            vec![
                WorldLine::new(
                    [0.5, 70.08, 0.5],
                    [1.5, 70.08, 0.5],
                    0xffff0000,
                    3.0,
                    WorldDepth::ThroughWalls
                ),
                WorldLine::new(
                    [1.5, 70.08, 0.5],
                    [1.5, 70.08, 1.5],
                    0xffff0000,
                    3.0,
                    WorldDepth::ThroughWalls
                ),
                WorldLine::new(
                    [2.5, 71.08, 3.5],
                    [3.5, 71.08, 3.5],
                    0xffff0000,
                    3.0,
                    WorldDepth::ThroughWalls
                ),
                WorldLine::new(
                    [4.5, 72.08, 5.5],
                    [4.5, 72.08, 6.5],
                    0xffff0000,
                    3.0,
                    WorldDepth::ThroughWalls
                ),
            ]
        );
    }

    #[test]
    fn quiz_multiline_question_matches_reference_solution_prefix() {
        let question = [
            "What is the name of the vendor in the Hub who sells",
            "stained glass?",
        ]
        .join(" ");
        assert_eq!(quiz_solution_answers(&question), vec!["Wool Weaver"]);
    }

    #[test]
    fn tictactoe_minimax_returns_forced_winning_move() {
        let board = [b'O', b'O', 0, b'X', b'X', 0, 0, 0, 0];
        assert_eq!(ttt_best_moves(board), vec![2]);
    }

    #[test]
    fn ice_fill_rejects_large_search_without_recursing_unboundedly() {
        let board = vec![true; 513];
        assert_eq!(ice_fill_path(19, 27, &board), None);
    }
}

fn detect_projection(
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
    RoomDetection {
        room: Some(room.name.clone()),
        core: Some(core),
        rotation: projection.terracotta_found.then_some(projection.rotation),
        projection: Some(projection),
    }
}

fn projected_point(point: &Point, projection: &RoomProjection) -> [f64; 3] {
    let (x, z) = project_room_coords(point.x as f64, point.z as f64, projection);
    [x + 0.5, point.y as f64 + 0.5, z + 0.5]
}

fn point_in_room_bounds(at: [f64; 3], room: &RoomProjection) -> bool {
    room.terracotta_found
        && at.iter().all(|coordinate| coordinate.is_finite())
        && (room.origin_x as f64..(room.origin_x + room.width) as f64).contains(&at[0])
        && (room.origin_z as f64..(room.origin_z + room.height) as f64).contains(&at[2])
}

fn waypoint_in_projection(at: [f64; 3], room: &RoomProjection) -> bool {
    point_in_room_bounds(at, room) && entity_in_projection(at, room)
}

// Skyblocker DungeonMapUtils.relativeToActual anchors room-local points
// at getPhysicalCornerPos, never at Odin's blue clay.
fn project_room_coords(x: f64, z: f64, room: &RoomProjection) -> (f64, f64) {
    if !room.terracotta_found {
        // Never leak invalid coordinates into debug data or renderer buffers.
        return (room.origin_x as f64 + x, room.origin_z as f64 + z);
    }
    relative_to_actual(x, z, room.rotation, room.pivot_x, room.pivot_z)
}

fn relative_to_actual(x: f64, z: f64, rotation: u8, pivot_x: i32, pivot_z: i32) -> (f64, f64) {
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

fn projected_aabb(point: &Point, projection: &RoomProjection) -> ([f64; 3], [f64; 3]) {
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

fn waypoint_color(category: &str) -> u32 {
    match category {
        "ESSENCE" => 0xff2979ff,
        "CHEST" => 0xff00c853,
        "ITEM" => 0xff76ff03,
        "BAT" => 0xffffd600,
        "CRYPT" | "PRINCE" | "REDSTONE_KEY" => 0xffff1744,
        "ETHERWARP" => 0xffaa00ff,
        _ => 0xff00e5ff,
    }
}

fn waypoint_label(category: &str) -> Option<&'static str> {
    match category {
        "ESSENCE" => Some("Wither Essence"),
        "CHEST" => Some("Coffre"),
        "ITEM" => Some("Item"),
        "BAT" => Some("Bat"),
        "CRYPT" | "REDSTONE_KEY" => Some("Crypt"),
        "PRINCE" => Some("Prince"),
        "ETHERWARP" => None,
        _ => None,
    }
}

fn add_box(
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
    min: [f64; 3],
    max: [f64; 3],
    color: u32,
    depth: WorldDepth,
) {
    let c = [
        [min[0], min[1], min[2]],
        [min[0], max[1], min[2]],
        [max[0], max[1], min[2]],
        [max[0], min[1], min[2]],
        [min[0], min[1], max[2]],
        [min[0], max[1], max[2]],
        [max[0], max[1], max[2]],
        [max[0], min[1], max[2]],
    ];
    for face in [
        [0, 1, 2, 3],
        [4, 7, 6, 5],
        [0, 4, 5, 1],
        [3, 2, 6, 7],
        [0, 3, 7, 4],
        [1, 5, 6, 2],
    ] {
        quads.push(WorldQuad::new(
            [c[face[0]], c[face[1]], c[face[2]], c[face[3]]],
            (color & 0x00ff_ffff) | 0x2600_0000,
            depth,
        ));
    }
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
        lines.push(WorldLine::new(
            c[a],
            c[b],
            (color & 0x00ff_ffff) | 0xff00_0000,
            1.5,
            depth,
        ));
    }
}

fn write_room_debug(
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
            if projection.pivot_from_chests { "UNIQUE_CHEST_GEOMETRY" } else if projection.terracotta_found { "BLUE_TERRACOTTA" } else { "UNKNOWN" },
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

fn due_after(last: &Mutex<Option<Instant>>, interval: Duration) -> bool {
    let now = Instant::now();
    let mut previous = last.lock().unwrap();
    if previous.is_some_and(|then| now.duration_since(then) < interval) {
        return false;
    }
    *previous = Some(now);
    true
}

fn due_tile(
    last: &Mutex<Option<((i32, i32), Instant)>>,
    tile: (i32, i32),
    interval: Duration,
) -> bool {
    let now = Instant::now();
    let mut previous = last.lock().unwrap();
    if previous.is_some_and(|(before, then)| before == tile && now.duration_since(then) < interval)
    {
        return false;
    }
    *previous = Some((tile, now));
    true
}

fn zone_label(zone: &str) -> &'static str {
    let lower = zone.to_ascii_lowercase();
    if (lower.contains("catacombs") || lower.contains("dungeon")) && !lower.contains("dungeon hub")
    {
        "Catacombs"
    } else {
        "Hors-Donjon"
    }
}

fn vanilla_key_matches(host: &dyn ClientHost, mapping: &str, key: &str) -> bool {
    host.all_keybinds()
        .iter()
        .any(|b| b.owner.is_empty() && b.id == mapping && b.key == key)
}

#[mod_api::horizon_mod]
impl Hooks for State {
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut mod_api::InputKeyEvent<'_>) {
        if event.action != mod_api::KeyAction::Press || !host.playing() {
            return;
        }
        if event.key == "key.keyboard.f8" {
            *self.settings_screen.lock().unwrap() = None;
            host.mod_screen_open(SETTINGS_SCREEN_ID);
            return;
        }
        let config = self.config(host);
        if !config.class_ability
            || !self.in_skyblock.load(Ordering::Relaxed)
            || !self.zone.lock().unwrap().in_catacombs
        {
            return;
        }
        if let Some((key, modifiers)) = host.mod_key(MOD_ID, "class_ability")
            && event.key == key
            && event.modifiers == modifiers.bits
            && let Some(level) = host.local_player().and_then(|p| p.level(host))
            && self.dungeon_splits.lock().unwrap().started_in(level)
        {
            class_ability::request(level);
        }
    }

    fn extract_block_screen_effect(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ExtractBlockScreenEffectEvent,
    ) -> Flow {
        if self.config(host).filters.fire && event.effect == mod_api::BlockScreenEffect::Fire {
            event.cancelled = true;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("class_ability", "key.keyboard.v")
                .label("key.skyblock_core.class_ability"),
        );
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("toggle_waypoints", "key.keyboard.u")
                .label("key.skyblock_core.toggle_waypoints"),
        );
        // Explicit user-approved exception: these five manually pressed
        // bindings may send their fixed chat commands. All puzzle hooks remain
        // passive and do not send packets or click on the player's behalf.
        for (id, key, _) in SHORTCUTS {
            registrar.register_key_mapping(
                mod_api::KeyRegistration::new(id, key).label("key.skyblock_core.shortcut"),
            );
        }
    }

    fn register_gui_layers(&self, _: &RegistrationContext, event: &mut RegisterGuiLayersEvent<'_>) {
        event.layers.push(GuiLayer {
            id: "skyblock_core:dungeon_hud".to_owned(),
            placement: mod_api::GuiLayerPlacement::Above("minecraft:hotbar".to_owned()),
        });
    }

    fn screen_render_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenRenderPreEvent<'_>,
    ) -> Flow {
        if self.terminal_active(host) {
            let config = self.config(host);
            if config.terminals.custom_gui {
                self.terminals.lock().unwrap().render(
                    host,
                    event.draw,
                    event.screen,
                    &config.terminals,
                );
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        self.inventory.lock().unwrap().set_panel(event.screen.rect);
        if self.in_skyblock.load(Ordering::Relaxed) && self.item_browser.lock().unwrap().viewer() {
            let economy = self.economy.lock().unwrap();
            self.item_browser.lock().unwrap().render(
                host,
                event.draw,
                event.screen,
                &economy.market,
            );
            return Flow::Cancel;
        }
        if !self.leap_active(host) {
            return Flow::Continue;
        }
        let Some(menu) = host.screen_menu() else {
            return Flow::Continue;
        };
        let size = event.draw.size();
        *self.leap_size.lock().unwrap() = size;
        let scale = self.config(host).leap_scale;
        let party = self.leap_party.lock().unwrap();
        let targets = party.targets(host, menu);
        event.draw.fill([0.0, 0.0, size[0], size[1]], 0x88000000);
        for (index, role) in leap::slots(party.own).into_iter().enumerate() {
            let rect = leap::button(index, size, scale);
            let [x, y, w, h] = rect;
            let target = leap::target_for(&targets, role);
            let highlighted = leap::hit(rect, event.screen.mouse);
            let _ = event.draw.widget_button(
                rect,
                &Text::literal(""),
                target.is_some_and(|t| t.status.is_none()),
                highlighted,
            );
            let title = format!("{} · {}", index + 1, role.name());
            let tw = event.draw.text_width(&title);
            event
                .draw
                .text(&title, [x + (w - tw) / 2.0, y + 4.0], role.color(), true);
            if let Some(target) = target {
                if let Some(stack) = menu.slot(host, target.slot).flatten() {
                    event.draw.item_stack(
                        &stack,
                        [x + 6.0, y + (h - 24.0 * scale) / 2.0],
                        24.0 * scale,
                    );
                }
                event.draw.text(
                    &target.name,
                    [x + 32.0 * scale, y + h / 2.0 - 4.0],
                    0xffffffff,
                    true,
                );
                if let Some(status) = target.status {
                    let color = if status == "dead" {
                        0xffff0000
                    } else {
                        0xff808080
                    };
                    let width = event.draw.text_width(status);
                    event
                        .draw
                        .text(status, [x + (w - width) / 2.0, y + h - 13.0], color, true);
                    event.draw.fill(
                        rect,
                        if status == "dead" {
                            0x40df5050
                        } else {
                            0x40a0a0a0
                        },
                    );
                }
            } else {
                event
                    .draw
                    .text("—", [x + w / 2.0 - 3.0, y + h / 2.0], 0xff888888, true);
            }
        }
        Flow::Cancel
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(SETTINGS_SCREEN_ID) {
            if event.key == "key.keyboard.escape"
                && self
                    .settings_screen
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|screen| screen.drag_mode)
            {
                if let Some(screen) = self.settings_screen.lock().unwrap().as_mut() {
                    screen.drag_mode = false;
                }
                return Flow::Cancel;
            }
            return self.settings_input(host, |widgets| {
                widgets.key_pressed(host, event.key, event.modifiers)
            });
        }
        if self.terminal_active(host) {
            if event.key == "key.keyboard.escape"
                || vanilla_key_matches(host, "key.inventory", event.key)
            {
                return Flow::Continue;
            }
            let override_key = vanilla_key_matches(host, "key.drop", event.key)
                || host.all_keybinds().iter().any(|b| {
                    b.owner.is_empty() && b.id.starts_with("key.hotbar.") && b.key == event.key
                });
            if override_key && !event.repeat {
                let config = self.config(host);
                let mut solver = self.terminals.lock().unwrap();
                if let Some(slot) = solver.hovered(event.screen.mouse) {
                    solver.click(
                        host,
                        slot,
                        if event.modifiers & 2 != 0 { 1 } else { 0 },
                        &config.terminals,
                    );
                }
            }
            return Flow::Cancel;
        }
        if self.leap_active(host) {
            if let Some(index) = event
                .key
                .strip_prefix("key.keyboard.")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|i| (1..=5).contains(i))
            {
                if !event.repeat {
                    *self.leap_pending.lock().unwrap() =
                        host.screen_menu().map(|m| (m, Some(index - 1)));
                }
                return Flow::Cancel;
            }
            // Prevent native inventory hotbar/drop actions on a replaced menu.
            if event.key == "key.keyboard.escape"
                || vanilla_key_matches(host, "key.inventory", event.key)
            {
                *self.leap_pending.lock().unwrap() = host.screen_menu().map(|m| (m, None));
            }
            return Flow::Cancel;
        }
        if !self.in_skyblock.load(Ordering::Relaxed) || event.screen.id != "inventory" {
            return Flow::Continue;
        }
        {
            let economy = self.economy.lock().unwrap();
            if self.item_browser.lock().unwrap().key(
                host,
                event.key,
                event.modifiers,
                &economy.market,
            ) {
                return Flow::Cancel;
            }
        }
        let config = self.config(host);
        if config.item_protection
            && host.all_keybinds().iter().any(|b| {
                b.owner.is_empty()
                    && b.key == event.key
                    && (b.id.starts_with("key.hotbar.")
                        || matches!(b.id.as_str(), "key.swapOffhand" | "key.pickItem"))
            })
        {
            if let Some(menu) = host.screen_menu() {
                if self.inventory.lock().unwrap().block_sale_key(host, menu) {
                    return Flow::Cancel;
                }
            }
        }
        if config.item_protection && vanilla_key_matches(host, "key.drop", event.key) {
            if let Some(menu) = host.screen_menu() {
                if self.inventory.lock().unwrap().block_drop_key(host, menu) {
                    return Flow::Cancel;
                }
            }
        }
        // Do not steal L/O from anvil/search text fields.
        if event.screen.menu.is_some_and(|m| m.contains("anvil")) {
            return Flow::Continue;
        }
        if self.inventory.lock().unwrap().key(
            host,
            event.key,
            true,
            event.repeat,
            config.item_protection,
            config.slot_bindings,
        ) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_key_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenKeyReleasedPreEvent<'_>,
    ) -> Flow {
        if !self.in_skyblock.load(Ordering::Relaxed) || event.screen.id != "inventory" {
            return Flow::Continue;
        }
        let config = self.config(host);
        if self.inventory.lock().unwrap().key(
            host,
            event.key,
            false,
            false,
            config.item_protection,
            config.slot_bindings,
        ) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(SETTINGS_SCREEN_ID) {
            let (at, button, modifiers) = (event.screen.mouse, event.button, event.modifiers);
            let drag = self.settings_drag_press(host, at, button);
            if matches!(drag, Flow::Cancel) {
                return drag;
            }
            return self.settings_input(host, |widgets| {
                widgets.mouse_pressed(host, at, button, modifiers)
            });
        }
        if self.terminal_active(host) {
            // Let the writable container input hook handle this same press,
            // without a one-tick delay or falling through to vanilla clicks.
            return Flow::Continue;
        }
        self.inventory.lock().unwrap().set_panel(event.screen.rect);
        if self.in_skyblock.load(Ordering::Relaxed)
            && !self.leap_active(host)
            && event.screen.id == "inventory"
        {
            let economy = self.economy.lock().unwrap();
            if self.item_browser.lock().unwrap().click(
                host,
                &economy.market,
                event.screen.mouse,
                event.button,
            ) {
                return Flow::Cancel;
            }
        }
        if !self.leap_active(host) {
            return Flow::Continue;
        }
        if event.button == 0 {
            let size = *self.leap_size.lock().unwrap();
            let scale = self.config(host).leap_scale;
            let count = leap::slots(self.leap_party.lock().unwrap().own).len();
            if let Some(index) =
                (0..count).find(|&i| leap::hit(leap::button(i, size, scale), event.screen.mouse))
            {
                *self.leap_pending.lock().unwrap() = host.screen_menu().map(|m| (m, Some(index)));
            }
        }
        Flow::Cancel
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(SETTINGS_SCREEN_ID) {
            let (at, button) = (event.screen.mouse, event.button);
            let drag = self.settings_drag_move(host, at, button);
            if matches!(drag, Flow::Cancel) {
                return drag;
            }
            return self.settings_input(host, |widgets| widgets.mouse_dragged(host, at, button));
        }
        Flow::Continue
    }

    fn render_tooltip_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::RenderTooltipPreEvent<'_>,
    ) -> Flow {
        if self.leap_active(host)
            || (self.zone.lock().unwrap().in_catacombs
                && self.config(host).terminal_solvers
                && host
                    .screen_title()
                    .is_some_and(|t| terminal_kind(&clean_zone_text(&t)).is_some()))
            || (self.in_skyblock.load(Ordering::Relaxed)
                && self
                    .item_browser
                    .lock()
                    .unwrap()
                    .suppress_tooltip(host.cursor()))
            || (self.in_skyblock.load(Ordering::Relaxed)
                && host.screen_menu().is_some()
                && self.inventory.lock().unwrap().binding_down)
        {
            Flow::Cancel
        } else {
            if self.in_skyblock.load(Ordering::Relaxed)
                && host.screen_menu().is_some()
                && event.stack.is_some()
                && self.config(host).economy.enabled
                && event
                    .elements
                    .iter()
                    .all(|e| matches!(e, mod_api::TooltipElement::Text(..)))
            {
                let lines = event
                    .elements
                    .iter()
                    .filter_map(|e| match e {
                        mod_api::TooltipElement::Text(t, color) => {
                            let mut t = t.clone();
                            if *color != u32::MAX {
                                t.style.color = Some(format!("#{:06x}", (color >> 8) & 0xffffff));
                            }
                            Some(t)
                        }
                        _ => None,
                    })
                    .collect();
                *self.price_tooltip.lock().unwrap() = Some((lines, host.cursor()));
                return Flow::Cancel;
            }
            Flow::Continue
        }
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(SETTINGS_SCREEN_ID) {
            return self.settings_input(host, |widgets| widgets.char_typed(host, event.c));
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && event.screen.id == "inventory"
            && self.item_browser.lock().unwrap().char_typed(event.c)
        {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(SETTINGS_SCREEN_ID) {
            let drag = self.settings_drag_release(event.button);
            if matches!(drag, Flow::Cancel) {
                return drag;
            }
            return self.settings_input(host, |widgets| widgets.mouse_released(event.button));
        }
        if self.terminal_active(host) {
            return Flow::Continue;
        }
        if self.item_browser.lock().unwrap().release(event.button) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_mouse_scrolled_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        if self.in_skyblock.load(Ordering::Relaxed)
            && event.screen.id == "inventory"
            && self
                .item_browser
                .lock()
                .unwrap()
                .scroll(event.screen.mouse, event.scroll[1])
        {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut mod_api::ItemTooltipEvent<'_>) {
        if !self.in_skyblock.load(Ordering::Relaxed) {
            return;
        }
        let config = self.config(host);
        if !config.economy.enabled {
            return;
        }
        let economy = self.economy.lock().unwrap();
        let market = &economy.market;
        if config.economy.croesus
            && host
                .screen_title()
                .is_some_and(|t| chest_profit::croesus_title(&clean_zone_text(&t)))
        {
            let name = clean_zone_text(&event.stack.display_name_plain(host).unwrap_or_default());
            if chest_profit::chest_name(&name) {
                let lore = event
                    .stack
                    .lore(host)
                    .iter()
                    .map(|t| t.plain())
                    .collect::<Vec<_>>();
                let p = chest_profit::croesus(market, &lore, &config.economy);
                event
                    .lines
                    .push((Text::literal(p.label()), p.color().rotate_left(8)));
                if !p.missing.is_empty() {
                    event.lines.push((
                        Text::literal(format!("Unknown/stale: {}", p.missing.join(", "))),
                        0x5555ffff,
                    ));
                }
                return;
            }
        }
        if let Some(id) = economy::api_id(event.stack) {
            let settings = self.item_browser.lock().unwrap().settings.clone();
            let mut lines = market.price_lines(&id, event.stack.count(), &settings);
            if !market.bazaar.contains_key(&id) {
                let estimate = valuation::estimate(
                    market,
                    &economy::custom_data(event.stack),
                    event.stack.count(),
                );
                if estimate.total > 0.0 {
                    lines.push(format!(
                        "§6Est. Item Value: §e{} Coins{}",
                        economy::coins(estimate.total),
                        if estimate.missing.is_empty() {
                            ""
                        } else {
                            " (partial)"
                        }
                    ));
                }
            }
            if !lines.is_empty() {
                event.lines.push((Text::literal(""), 0xffffffff));
            }
            event
                .lines
                .extend(lines.into_iter().map(|s| (Text::literal(s), 0xffffffff)));
        }
    }

    fn screen_render_post(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenRenderPostEvent<'_>,
    ) {
        if host.mod_screen() == Some(SETTINGS_SCREEN_ID) {
            let [width, height] = event.draw.size();
            let mut screen_guard = self.settings_screen.lock().unwrap();
            let screen =
                screen_guard.get_or_insert_with(|| SettingsScreen::new(width, &self.config(host)));
            screen.width = width;
            screen.height = height;
            event.draw.fill([0.0, 0.0, width, height], 0xe50b0d14);
            event
                .draw
                .fill([screen.left - 18.0, 0.0, 640.0, height], 0xff151923);
            event
                .draw
                .fill([screen.left - 18.0, 0.0, 116.0, height], 0xff10131c);
            event
                .draw
                .text("SKYCORE", [screen.left, 8.0], 0xff8ca8ff, true);
            event.draw.text(
                match screen.category {
                    0 => "Dungeon",
                    1 => "HUD layout",
                    2 => "Bosses / M7",
                    _ => "Other",
                },
                [screen.left + 145.0, 52.0],
                0xffffffff,
                true,
            );
            if screen.category == 1 {
                for (label, y) in [
                    ("Map X", 130.0),
                    ("Map Y", 154.0),
                    ("Map scale", 178.0),
                    ("Splits X", 202.0),
                    ("Splits Y", 226.0),
                    ("Splits scale", 250.0),
                    ("Bars X", 274.0),
                    ("Bars Y", 298.0),
                    ("Bars scale", 322.0),
                ] {
                    event
                        .draw
                        .text(label, [screen.left, y + 5.0], 0xffc7cada, false);
                }
            }
            if screen.drag_mode {
                let config = self.config(host);
                let cards = [
                    (
                        "MINIMAP",
                        config.map_style.x,
                        config.map_style.y,
                        128.0 * config.map_style.scale,
                        128.0 * config.map_style.scale,
                        0xff4b73d1,
                    ),
                    (
                        "SPLITS",
                        config.splits_style.x,
                        config.splits_style.y,
                        170.0 * config.splits_style.scale,
                        90.0 * config.splits_style.scale,
                        0xff7c58c7,
                    ),
                    (
                        "HEALTH / MANA",
                        width / 2.0 - 91.0 + config.health_mana.x,
                        height - 44.0 + config.health_mana.y,
                        182.0 * config.health_mana.scale,
                        20.0 * config.health_mana.scale,
                        0xffc84955,
                    ),
                ];
                event.draw.text(
                    "Drag an element • Esc to return",
                    [screen.left + 145.0, height - 48.0],
                    0xffd5d9e8,
                    true,
                );
                for (label, x, y, w, h, color) in cards {
                    event.draw.fill([x, y, w, h], 0x50202030);
                    event.draw.fill([x, y, w, 2.0], color);
                    event.draw.text(label, [x + 5.0, y + 5.0], 0xffffffff, true);
                }
                return;
            }
            event.draw.text(
                "Changes are saved automatically",
                [screen.left, (height - 24.0).max(0.0)],
                0xff7f879d,
                true,
            );
            let _ = screen
                .widgets
                .draw(&mut *event.draw, host, event.screen.mouse);
            return;
        }
        if self.terminal_active(host) {
            return;
        }
        if self.in_skyblock.load(Ordering::Relaxed) && !self.leap_active(host) {
            let config = self.config(host);
            self.inventory.lock().unwrap().render(
                host,
                event.draw,
                config.item_protection,
                config.slot_bindings,
            );
            let economy = self.economy.lock().unwrap();
            if config.economy.enabled {
                self.chest_profit.lock().unwrap().render(
                    host,
                    event.draw,
                    event.screen,
                    &economy.market,
                    &config.economy,
                );
                self.item_browser.lock().unwrap().render(
                    host,
                    event.draw,
                    event.screen,
                    &economy.market,
                );
                if let Some((lines, at)) = self.price_tooltip.lock().unwrap().take() {
                    let _ = event.draw.gui_tooltip(&lines, at);
                }
            }
        }
        if !self.zone.lock().unwrap().in_catacombs
            || self.item_browser.lock().unwrap().viewer()
            || !self.config(host).terminal_solvers
        {
            return;
        }
        self.terminals.lock().unwrap().close();
    }

    fn screen_render_foreground(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenRenderForegroundEvent<'_>,
    ) {
        if self.terminal_active(host) {
            let config = self.config(host);
            if !config.terminals.custom_gui {
                self.terminals.lock().unwrap().render(
                    host,
                    event.draw,
                    event.screen,
                    &config.terminals,
                );
            }
        }
    }

    fn screen_closing(&self, _: &dyn ClientHost, _: &mut mod_api::ScreenClosingEvent<'_>) {
        terminals::set_gui_scale(false, &terminals::Settings::default());
        self.terminals.lock().unwrap().close();
        *self.price_tooltip.lock().unwrap() = None;
        self.item_browser.lock().unwrap().close();
        self.inventory.lock().unwrap().reset_input();
        *self.leap_pending.lock().unwrap() = None;
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        if event.layer != "skyblock_core:dungeon_hud" {
            return;
        }
        let in_catacombs = self.zone.lock().unwrap().in_catacombs;
        // Keep a small, unambiguous load indicator outside dungeons too: a
        // silent failure to receive client hooks must not look like a puzzle
        // with insufficient evidence.
        let hud_snapshot = self.hud.lock().unwrap();
        let stats = &hud_snapshot.stats;
        let config = self.config(host);
        let hud_style = config.health_mana;
        let [screen_width, screen_height] = event.draw.size();
        if hud_style.enabled {
            let x = screen_width / 2.0 - 91.0 + hud_style.x;
            let bar_width = 182.0 * hud_style.scale;
            let bar_height = 8.0 * hud_style.scale;
            let stat_line = format!(
                "{}{}{}{}{}",
                stats
                    .vitality
                    .map(|value| format!("❁ {value}  "))
                    .unwrap_or_default(),
                stats
                    .defense
                    .map(|value| format!("❈ {value}  "))
                    .unwrap_or_default(),
                stats
                    .health
                    .map(|(current, maximum)| format!("❤ {current}/{maximum}  "))
                    .unwrap_or_default(),
                stats
                    .mana
                    .map(|(current, maximum)| format!("✎ {current}/{maximum}"))
                    .unwrap_or_default(),
                if config.speed_hud {
                    stats
                        .speed
                        .map(|value| format!("  ✦ {value}"))
                        .unwrap_or_default()
                } else {
                    String::new()
                },
            );
            if hud_style.show_stats
                && (stats.health.is_some()
                    || stats.mana.is_some()
                    || stats.vitality.is_some()
                    || stats.defense.is_some()
                    || (config.speed_hud && stats.speed.is_some()))
            {
                event.draw.text(
                    &stat_line,
                    [x, screen_height - 58.0 + hud_style.y],
                    0xffffffff,
                    true,
                );
            }
            for (y, value, color) in [
                (
                    screen_height - 44.0 + hud_style.y,
                    stats.health.map(|(current, maximum)| (current, maximum)),
                    0xffdd3333,
                ),
                (
                    screen_height - 32.0 + hud_style.y,
                    stats.mana.map(|(current, maximum)| (current, maximum)),
                    0xff3366dd,
                ),
            ] {
                event.draw.fill([x, y, bar_width, bar_height], 0xaa202020);
                if let Some((current, maximum)) = value {
                    if maximum > 0 {
                        event.draw.fill(
                            [
                                x,
                                y,
                                bar_width * (current.min(maximum) as f32 / maximum as f32),
                                bar_height,
                            ],
                            color,
                        );
                    }
                }
            }
        }
        if config.held_item_hud
            && let Some(stack) = host.local_held_stack(mod_api::Hand::Main)
            && let Some(name) = stack.display_name_plain(host)
        {
            let label = format!("Held: {}", clean_zone_text(&name));
            let width = host.text_width(&Text::literal(&label)).unwrap_or(0) as f32;
            event.draw.text(
                &label,
                [screen_width / 2.0 - width / 2.0, screen_height - 20.0],
                0xffdddddd,
                true,
            );
        }
        if (config.armor_hud || config.equipment_hud)
            && let Some(player) = host.local_player()
            && let Some(living) = host.living(player.entity())
        {
            if config.armor_hud {
                for (index, slot) in [
                    mod_api::EquipmentSlot::Head,
                    mod_api::EquipmentSlot::Chest,
                    mod_api::EquipmentSlot::Legs,
                    mod_api::EquipmentSlot::Feet,
                ]
                .into_iter()
                .enumerate()
                {
                    if let Some(stack) = living.equipment(host, slot) {
                        event.draw.item_stack(
                            &stack,
                            [
                                screen_width - 22.0,
                                screen_height - 82.0 - index as f32 * 20.0,
                            ],
                            18.0,
                        );
                    }
                }
            }
            if config.equipment_hud {
                for (index, slot) in [
                    mod_api::EquipmentSlot::MainHand,
                    mod_api::EquipmentSlot::OffHand,
                ]
                .into_iter()
                .enumerate()
                {
                    if let Some(stack) = living.equipment(host, slot) {
                        event.draw.item_stack(
                            &stack,
                            [
                                screen_width - 42.0 - index as f32 * 20.0,
                                screen_height - 22.0,
                            ],
                            18.0,
                        );
                    }
                }
            }
        }
        drop(hud_snapshot);
        if !in_catacombs {
            return;
        }
        {
            let config = self.config(host);
            let floor = self.dungeon_splits.lock().unwrap().floor_number();
            blood_camp::hud(host, event.draw, &config.blood_camp, floor);
        }
        let boss_started = self.hud.lock().unwrap().boss_started;
        if self.config(host).dungeon_minimap && !boss_started {
            if let Some(image) = self.map_image.lock().unwrap().as_ref() {
                let style = self.config(host).map_style.clone();
                let mut draws = skyblocker_map_draws(image, &style, false);
                draws.pop();
                draws.extend(
                    self.map_context
                        .lock()
                        .unwrap()
                        .overlays(host, image, &style, false),
                );
                draws.push(mod_api::GuiDraw::Pop);
                let _ = event.draw.gui_paint(&draws);
            } else {
                // Never substitute a reconstructed plan for Skyblocker's map.
                event.draw.text(
                    "Carte : en attente des données",
                    [2.0, 2.0],
                    0xffaaaaaa,
                    true,
                );
            }
        }
        let style = config.map_style.clone();
        if config.run_timers {
            let style = config.splits_style.clone();
            let _ = self
                .dungeon_splits
                .lock()
                .unwrap()
                .draw(event.draw, &style, Instant::now());
        };
        let hud = self.hud.lock().unwrap();
        let map_bottom = style.y + 128.0 * style.scale;
        if !boss_started {
            let score = hud.score.as_deref().unwrap_or("—");
            let crypts = hud.crypts.as_deref().unwrap_or("Crypts: —");
            event.draw.text(
                &format!("Score: {score}"),
                [style.x, map_bottom + 4.0],
                0xffffffff,
                true,
            );
            event
                .draw
                .text(crypts, [style.x, map_bottom + 18.0], 0xffffcc55, true);
        }
        if config.run_timers {
            let [screen_width, screen_height] = event.draw.size();
            let mut y = if boss_started {
                screen_height - 120.0
            } else {
                map_bottom + 32.0
            };
            let x = if boss_started {
                screen_width / 2.0 - 70.0
            } else {
                style.x
            };
            for (name, started, duration) in &hud.timers {
                let left = duration.saturating_sub(started.elapsed()).as_secs_f32();
                event
                    .draw
                    .text(&format!("{name}: {left:.1}s"), [x, y], 0xffff7777, true);
                y += 14.0;
            }
        }
        if config.dungeon_alerts {
            if hud.announced_score >= 270 {
                let rank = if hud.announced_score >= 300 {
                    "S+ 300"
                } else {
                    "S 270"
                };
                event.draw.text(
                    rank,
                    [style.x + 72.0 * style.scale, map_bottom + 4.0],
                    0xff44ff77,
                    true,
                );
            }
            if hud
                .blood_ready_at
                .is_some_and(|at| at.elapsed() < Duration::from_secs(8))
            {
                event
                    .draw
                    .text("BLOOD READY", [135.0, 78.0], 0xffff5555, true);
            }
            if let Some((line, at)) = &hud.leap
                && at.elapsed() < Duration::from_secs(5)
            {
                event.draw.text(line, [135.0, 92.0], 0xff88ffff, true);
            }
        }
    }

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ClientChatReceivedEvent<'_>,
    ) -> Flow {
        let line = clean_zone_text(&event.message.plain());
        if !event.overlay && self.zone.lock().unwrap().in_catacombs {
            self.devices.lock().unwrap().chat(&line);
            if self.config(host).devices.arrows {
                self.devices.lock().unwrap().completion_chat(host, &line);
            }
        }
        if self.zone.lock().unwrap().in_catacombs && !event.overlay {
            let local = client_local_name(host).unwrap_or_default();
            self.leap_party.lock().unwrap().ghost(&line, &local);
        }
        self.dungeon_splits.lock().unwrap().chat(
            &line,
            event.overlay,
            self.zone.lock().unwrap().in_catacombs,
            Instant::now(),
        );
        if !event.overlay {
            blood_camp::chat(&line);
        }
        if event.overlay
            && let Some(room) = self.projection.lock().unwrap().as_ref()
        {
            self.map_context
                .lock()
                .unwrap()
                .observe_actionbar(&room.room, &line);
        }
        let overlay_count = event.overlay.then(|| secret_count(&line)).flatten();
        let count_increased = overlay_count.is_some_and(|count| {
            let mut hud = self.hud.lock().unwrap();
            let increased = hud.secret_count.is_some_and(|previous| count > previous);
            hud.secret_count = Some(count);
            increased
        });
        update_hud_from_line(&mut self.hud.lock().unwrap(), &line);
        update_dungeon_keys(&mut self.dungeon_keys.lock().unwrap(), &line);
        if self.config(host).puzzle_three_weirdos
            && let Some((npc, message)) = parse_npc_message(&line)
        {
            handle_weirdo_npc_message(host, self, npc, message);
        }
        if self.config(host).puzzle_quiz
            && self
                .projection
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|projection| projection.room == "Quiz")
            && (parse_quiz_question(&line).is_some()
                || line.contains('ⓐ')
                || line.contains('ⓑ')
                || line.contains('ⓒ')
                || line.contains('?'))
        {
            let projection = self.projection.lock().unwrap().clone();
            if let (Some(projection), Some(scope)) = (
                projection.as_ref(),
                projection.as_ref().and_then(projection_scope),
            ) {
                update_quiz_from_chat(&mut self.quiz.lock().unwrap(), projection, scope, &line);
            }
        }
        let lower = line.to_ascii_lowercase();
        if {
            let config = self.config(host);
            config.dungeon_secrets && config.waypoints.auto_hide_found
        } && (count_increased
            || lower.contains("you found a secret")
            || lower.contains("secret found")
            || lower.contains("secret!"))
        {
            let points = self.points.get_or_init(|| load_points(host, "secrets"));
            let projection = self.projection.lock().unwrap().clone();
            if let (Some(projection), Some(player)) = (projection, host.local_player()) {
                if let Some(position) = player.entity().position(host) {
                    if let Some(point) = points
                        .iter()
                        .filter(|point| {
                            point_room_matches(point, &projection.room)
                                && matches!(
                                    point.category.as_str(),
                                    "CHEST"
                                        | "ITEM"
                                        | "ESSENCE"
                                        | "BAT"
                                        | "CRYPT"
                                        | "PRINCE"
                                        | "REDSTONE_KEY"
                                )
                        })
                        .filter(|point| {
                            let at = projected_point(point, &projection);
                            (at[0] - position[0]).powi(2)
                                + (at[1] - position[1]).powi(2)
                                + (at[2] - position[2]).powi(2)
                                <= 36.0
                        })
                        .min_by(|a, b| {
                            let pa = projected_point(a, &projection);
                            let pb = projected_point(b, &projection);
                            let da = (pa[0] - position[0]).powi(2)
                                + (pa[1] - position[1]).powi(2)
                                + (pa[2] - position[2]).powi(2);
                            let db = (pb[0] - position[0]).powi(2)
                                + (pb[1] - position[1]).powi(2)
                                + (pb[2] - position[2]).powi(2);
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        })
                    {
                        self.hidden_waypoints
                            .lock()
                            .unwrap()
                            .insert(waypoint_key(point));
                    }
                }
            }
        }
        if lower.contains("entered the catacombs") {
            *self.leap_party.lock().unwrap() = leap::Party::default();
            {
                let mut zone = self.zone.lock().unwrap();
                zone.name = "Catacombs".to_owned();
                zone.in_catacombs = true;
            }
            *self.dungeon_keys.lock().unwrap() = DungeonKeys::default();
            self.reset_puzzle_solvers();
        } else if lower.contains("dungeon hub") {
            {
                let mut zone = self.zone.lock().unwrap();
                zone.name = "Dungeon Hub".to_owned();
                zone.in_catacombs = false;
            }
            self.reset_puzzle_solvers();
        }
        Flow::Continue
    }

    fn use_item_on_block(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut mod_api::UseItemOnBlockEvent<'_>,
    ) -> Flow {
        let mod_api::HostSide::Client(client) = host else {
            return Flow::Continue;
        };
        let config = self.config(client);
        if config.puzzle_boulder && event.phase == mod_api::UsePhase::Block {
            consume_boulder_click(&mut self.boulder.lock().unwrap(), event.click.pos);
        }
        if config.puzzle_water_board && event.phase == mod_api::UsePhase::Block {
            observe_water_click(&mut self.water_board.lock().unwrap(), event.click.pos);
        }
        if !config.dungeon_secrets || !config.waypoints.auto_hide_found {
            return Flow::Continue;
        }
        let Some(projection) = self.projection.lock().unwrap().clone() else {
            return Flow::Continue;
        };
        let points = self
            .points
            .get_or_init(|| load_points(client, &config.waypoints.mode));
        let click_position = [
            event.click.pos[0] as f64 + 0.5,
            event.click.pos[1] as f64 + 0.5,
            event.click.pos[2] as f64 + 0.5,
        ];
        hide_chest_or_essence_near(
            points,
            &projection,
            &mut self.hidden_waypoints.lock().unwrap(),
            click_position,
            4.5,
        );
        Flow::Continue
    }

    fn key_mapping_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::KeyMappingPreEvent<'_>,
    ) -> Flow {
        if event.pressed
            && event.mapping == "key.drop"
            && self.in_skyblock.load(Ordering::Relaxed)
            && self.config(host).item_protection
            && self
                .inventory
                .lock()
                .unwrap()
                .world_drop_blocked(host, self.zone.lock().unwrap().in_catacombs)
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn container_mouse_input_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ContainerMouseInputPreEvent,
    ) -> Flow {
        if self.terminal_active(host) {
            let config = self.config(host);
            if let mod_api::ContainerMouseInput::Button {
                button,
                pressed: true,
            } = event.input
            {
                let mut solver = self.terminals.lock().unwrap();
                if let Some(slot) = solver.hovered(host.cursor()) {
                    solver.click(host, slot, button, &config.terminals);
                    solver.flush(host);
                }
            }
            return Flow::Cancel;
        }
        if self.in_skyblock.load(Ordering::Relaxed) && self.item_browser.lock().unwrap().viewer() {
            return Flow::Cancel;
        }
        if self.leap_active(host) {
            return Flow::Cancel;
        }
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config(host);
            if self.inventory.lock().unwrap().mouse(
                host,
                event.menu,
                &event.input,
                event.modifiers,
                config.item_protection,
                config.slot_bindings,
            ) {
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    fn client_packet(&self, _host: &mut dyn ClientHost, event: &mut ClientPacketEvent<'_>) {
        let packet_id = event.packet.id.to_string();
        if packet_id.contains("map_item_data") {
            self.map_packets_seen.fetch_add(1, Ordering::Relaxed);
            if self.zone.lock().unwrap().in_catacombs {
                self.map_packets_seen_dungeon
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
        if packet_id.contains("score")
            || packet_id.contains("objective")
            || packet_id.contains("player_info")
        {
            self.hud.lock().unwrap().devices = Some("scoreboard/tab synchronisé".to_owned());
        }
    }

    fn command(&self, _: &mut dyn ClientHost, _: &mut CommandEvent<'_>) -> Flow {
        Flow::Continue
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if self.settings_close.swap(false, Ordering::AcqRel) {
            host.mod_screen_close(SETTINGS_SCREEN_ID);
        }
        {
            let config = self.config(host);
            let clear = self.zone.lock().unwrap().in_catacombs
                && !self.dungeon_splits.lock().unwrap().in_boss();
            blood_camp::scope(
                host.local_player().and_then(|p| p.level(host)),
                clear,
                &config.blood_camp,
            );
            for message in blood_camp::messages() {
                let _ = host.chat_line(Text::literal(format!("[Odin] {message}")));
            }
        }
        terminals::set_gui_scale(self.terminal_active(host), &self.config(host).terminals);
        if self.terminal_active(host) {
            self.terminals.lock().unwrap().flush(host);
        }
        self.inventory.lock().unwrap().flush_messages(host);
        let pending = self.leap_pending.lock().unwrap().take();
        if let Some((menu, index)) = pending {
            if host.screen_menu() == Some(menu) && self.leap_active(host) {
                if let Some(index) = index {
                    self.leap_click(host, index);
                } else {
                    let _ = menu.close(host);
                }
            }
        }
        if !CORE_TICK_SEEN.swap(true, Ordering::Relaxed) {
            eprintln!("skyblock_core: client_tick_post active (native mod loaded)");
        }
        let config = self.config(host);
        HIDE_FALLING_BLOCK_MODELS.store(config.filters.falling_blocks, Ordering::Relaxed);
        let points = self
            .points
            .get_or_init(|| load_points(host, &config.waypoints.mode));
        let rooms = self
            .rooms
            .get_or_init(|| load_rooms(host, &config.core_aliases));
        let _hud_timer = PhaseTimer::start(8);
        let tab_zone = tab_zone(host);
        update_hud_from_tab(&mut self.hud.lock().unwrap(), &tab_zone);
        update_dungeon_keys_from_tab(&mut self.dungeon_keys.lock().unwrap(), &tab_zone);
        drop(_hud_timer);
        if let Some(kind) = tab_zone_kind(&tab_zone) {
            let mut zone = self.zone.lock().unwrap();
            if kind == "Catacombs" {
                zone.name = kind.to_owned();
                zone.in_catacombs = true;
            } else {
                zone.name = kind.to_owned();
                zone.in_catacombs = false;
            }
        }
        if host.local_player().is_none() {
            let mut zone = self.zone.lock().unwrap();
            zone.in_catacombs = false;
            zone.name.clear();
        }
        let in_catacombs = self.zone.lock().unwrap().in_catacombs;
        let sidebar_skyblock =
            SKYBLOCK_SIDEBAR
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|(level, seen, skyblock)| {
                    *skyblock
                        && seen.elapsed() < Duration::from_secs(3)
                        && host.local_player().and_then(|p| p.level(host)) == Some(*level)
                });
        let skyblock = host.local_player().is_some()
            && (sidebar_skyblock || tab_zone.to_ascii_lowercase().contains("skyblock"));
        self.in_skyblock.store(skyblock, Ordering::Relaxed);
        self.devices
            .lock()
            .unwrap()
            .tick(host, in_catacombs, &config.devices);
        self.devices
            .lock()
            .unwrap()
            .flush_notification(host, &config.devices);
        self.economy
            .lock()
            .unwrap()
            .tick(host, skyblock, &config.economy);
        if skyblock && config.economy.enabled {
            self.item_browser
                .lock()
                .unwrap()
                .init(host, &config.economy);
        }
        self.inventory.lock().unwrap().publish_drop_guard(
            host,
            skyblock && config.item_protection,
            in_catacombs,
        );
        if in_catacombs {
            self.leap_party.lock().unwrap().observe(host);
            if self.leap_active(host) && !self.leap_party.lock().unwrap().own_alive {
                if let Some(menu) = host.screen_menu() {
                    let _ = menu.close(host);
                }
            }
        } else {
            *self.leap_party.lock().unwrap() = leap::Party::default();
        }
        if !skyblock || host.screen_menu().is_none() {
            self.inventory.lock().unwrap().reset_input();
        }
        self.dungeon_splits
            .lock()
            .unwrap()
            .tick(host, in_catacombs, &tab_zone, Instant::now());
        if in_catacombs
            && config.dungeon_minimap
            && !self.hud.lock().unwrap().boss_started
            && due_after(&self.last_map_update, Duration::from_millis(300))
        {
            let id = dungeon_map_id(host);
            let data = received_dungeon_map(host, id)
                .filter(|snapshot| snapshot.data.colors.len() == 128 * 128);
            let mut cached = self.map_image.lock().unwrap();
            match data {
                Some(snapshot) => {
                    let map = snapshot.data;
                    let (display, labels) = self
                        .map_context
                        .lock()
                        .unwrap()
                        .render_pixels_and_labels(host, &map.colors, &config.map_style);
                    let runs = dungeon_map_runs(&display);
                    *cached = Some(DungeonMapImage {
                        pixels: map.colors,
                        runs,
                        markers: snapshot.markers,
                        labels,
                    });
                }
                None => *cached = None,
            }
        }
        if in_catacombs {
            self.hud
                .lock()
                .unwrap()
                .run_started
                .get_or_insert_with(Instant::now);
            if config.dungeon_minimap && due_after(&self.last_party_scan, Duration::from_secs(1)) {
                let entities = dungeon_map_level(host)
                    .and_then(|level| {
                        level.entities_in(host, [-500.0, 0.0, -500.0], [500.0, 256.0, 500.0])
                    })
                    .unwrap_or_default();
                self.map_context
                    .lock()
                    .unwrap()
                    .observe_world(host, &entities);
            }
        }
        if in_catacombs && config.room_analysis {
            if let Some(player) = host.local_player() {
                if let Some(position) = player.entity().position(host) {
                    let tile = (dungeon_tile(position[0]), dungeon_tile(position[2]));
                    let locked = self
                        .projection
                        .lock()
                        .unwrap()
                        .clone()
                        .filter(|projection| projection.tiles.contains(&tile));
                    if locked.is_none()
                        && due_tile(&self.last_room_scan, tile, Duration::from_millis(500))
                    {
                        let detection = detect_projection(host, position, rooms, points);
                        *self.projection.lock().unwrap() = detection.projection.clone();
                        *self.room_detection.lock().unwrap() = detection;
                    } else if locked
                        .as_ref()
                        .is_some_and(|projection| needs_tile_refresh(projection, rooms))
                        && due_tile(&self.last_tile_refresh, tile, Duration::from_millis(400))
                        && let Some(level) = host.level("minecraft:overworld")
                    {
                        let mut projection = self.projection.lock().unwrap();
                        if let Some(projection) = projection.as_mut() {
                            refresh_projection_tiles(host, level, projection, rooms);
                            if !projection.terracotta_found {
                                refresh_projection_terracotta(
                                    host, level, projection, rooms, points,
                                );
                            }
                            let mut detection = self.room_detection.lock().unwrap();
                            detection.rotation =
                                projection.terracotta_found.then_some(projection.rotation);
                            detection.projection = Some(projection.clone());
                        }
                    }
                    if let Some(projection) = self.projection.lock().unwrap().clone() {
                        self.map_context.lock().unwrap().observe_room(&projection);
                        if let Some(level) = host.level("minecraft:overworld") {
                            {
                                let mut visited = self.explored_tiles.lock().unwrap();
                                for tile in &projection.tiles {
                                    visited.insert(*tile, projection.room.clone());
                                }
                            }
                            if due_after(&self.last_entity_scan, Duration::from_millis(250)) {
                                let keys = self.dungeon_keys.lock().unwrap();
                                let mut doors = scan_doors(host, level, &projection, &keys);
                                let blood_rush = self
                                    .hud
                                    .lock()
                                    .unwrap()
                                    .phase
                                    .as_ref()
                                    .is_some_and(|(phase, _)| *phase == "Blood");
                                if blood_rush
                                    && !projection.room.to_ascii_lowercase().contains("fairy")
                                    && let Some(fairy_door) =
                                        fairy_room_door(host, level, &projection, rooms, &doors)
                                {
                                    doors.insert(fairy_door, "fairy_entry");
                                }
                                *self.dungeon_doors.lock().unwrap() = doors;
                                if config.dungeon_secrets
                                    && config.waypoints.auto_hide_found
                                    && projection.terracotta_found
                                {
                                    let (min, max) = projection_entity_bounds(&projection);
                                    let current = level
                                        .entities_in(host, min, max)
                                        .unwrap_or_default()
                                        .into_iter()
                                        .filter_map(|entity| {
                                            let kind = entity.kind(host)?.id(host);
                                            if kind != "minecraft:item" && kind != "minecraft:bat" {
                                                return None;
                                            }
                                            Some((entity.id(), entity.position(host)?))
                                        })
                                        .collect::<HashMap<_, _>>();
                                    let mut previous = self.secret_entity_positions.lock().unwrap();
                                    let mut hidden = self.hidden_waypoints.lock().unwrap();
                                    for (id, position) in previous.drain() {
                                        if !current.contains_key(&id) {
                                            hide_secret_near(
                                                points,
                                                &projection,
                                                &mut hidden,
                                                position,
                                                3.5,
                                            );
                                        }
                                    }
                                    *previous = current;
                                }
                            }
                        }
                    }
                    let (projection_room, projection_scope) = {
                        let projection = self.projection.lock().unwrap();
                        match projection.as_ref() {
                            Some(projection) => {
                                (Some(projection.room.clone()), projection_scope(projection))
                            }
                            None => (None, None),
                        }
                    };
                    let detected_room = self.room_detection.lock().unwrap().room.clone();
                    let room = projection_room.as_deref().or(detected_room.as_deref());
                    let current_scope = projection_scope.or(Some(tile));
                    invalidate_weirdos_scope(
                        &mut self.weirdos.lock().unwrap(),
                        room,
                        current_scope,
                    );
                    let active_projection = self.projection.lock().unwrap().clone();
                    let _puzzle_timer = PhaseTimer::start(9);
                    {
                        let mut boulder = self.boulder.lock().unwrap();
                        invalidate_boulder_scope(&mut boulder, room, current_scope);
                        if !config.puzzle_boulder {
                            *boulder = BoulderState::default();
                            *self.last_boulder_scan.lock().unwrap() = None;
                        } else if room == Some("Boulder") {
                            let projection = active_projection.as_ref().filter(|projection| {
                                projection.room == "Boulder" && projection.terracotta_found
                            });
                            match projection {
                                None => {
                                    *boulder = BoulderState::default();
                                    *self.last_boulder_scan.lock().unwrap() = None;
                                }
                                Some(projection) => {
                                    if let Some(scope) = current_scope {
                                        if boulder.scope != Some(scope) {
                                            *boulder =
                                                scan_boulder_state(host, Some(projection), scope);
                                            *self.last_boulder_scan.lock().unwrap() =
                                                Some(Instant::now());
                                        } else if boulder.status
                                            == SolverStatus::InsufficientEvidence
                                            && due_after(
                                                &self.last_boulder_scan,
                                                Duration::from_millis(500),
                                            )
                                        {
                                            *boulder =
                                                scan_boulder_state(host, Some(projection), scope);
                                        }
                                    }
                                }
                            }
                        } else {
                            *self.last_boulder_scan.lock().unwrap() = None;
                        }
                    }
                    {
                        let mut beams = self.beams.lock().unwrap();
                        invalidate_beams_scope(&mut beams, room, current_scope);
                        if !config.puzzle_creeper_beams {
                            *beams = BeamsState::default();
                            *self.last_beams_scan.lock().unwrap() = None;
                        } else if room == Some("Creeper Beams") {
                            let projection = active_projection.as_ref().filter(|projection| {
                                projection.room == "Creeper Beams" && projection.terracotta_found
                            });
                            match projection {
                                None => {
                                    *beams = BeamsState::default();
                                    *self.last_beams_scan.lock().unwrap() = None;
                                }
                                Some(projection) => {
                                    if let Some(scope) = current_scope {
                                        if beams.scope != Some(scope) {
                                            *beams =
                                                scan_beams_state(host, Some(projection), scope);
                                            *self.last_beams_scan.lock().unwrap() =
                                                Some(Instant::now());
                                        } else if due_after(
                                            &self.last_beams_scan,
                                            Duration::from_millis(300),
                                        ) {
                                            *beams =
                                                scan_beams_state(host, Some(projection), scope);
                                        }
                                    }
                                }
                            }
                        } else {
                            *self.last_beams_scan.lock().unwrap() = None;
                        }
                    }
                    {
                        let mut quiz = self.quiz.lock().unwrap();
                        if room != Some("Quiz") || current_scope.is_none() || !config.puzzle_quiz {
                            *quiz = QuizState::default();
                            *self.last_quiz_scan.lock().unwrap() = None;
                        } else if let (Some(projection), Some(scope)) = (
                            active_projection.as_ref().filter(|projection| {
                                projection.room == "Quiz" && projection.terracotta_found
                            }),
                            current_scope,
                        ) && (quiz.scope != Some(scope)
                            || due_after(&self.last_quiz_scan, Duration::from_millis(300)))
                        {
                            let previous = quiz.clone();
                            let mut scanned = scan_quiz_state(host, projection, scope);
                            if previous.scope == Some(scope) && previous.answer.is_some() {
                                scanned.question = previous.question;
                                scanned.choices = [
                                    previous.choices[0].or(scanned.choices[0]),
                                    previous.choices[1].or(scanned.choices[1]),
                                    previous.choices[2].or(scanned.choices[2]),
                                ];
                                scanned.answer = previous.answer;
                                scanned.status = previous.status;
                                scanned.chat_answers = previous.chat_answers;
                            }
                            *quiz = scanned;
                            *self.last_quiz_scan.lock().unwrap() = Some(Instant::now());
                        }
                    }
                    {
                        let mut ice_fill = self.ice_fill.lock().unwrap();
                        if room != Some("Ice Fill")
                            || current_scope.is_none()
                            || !config.puzzle_ice_fill
                        {
                            *ice_fill = IceSolverState::default();
                            *self.last_ice_fill_scan.lock().unwrap() = None;
                        } else if let (Some(projection), Some(scope)) = (
                            active_projection.as_ref().filter(|projection| {
                                projection.room == "Ice Fill" && projection.terracotta_found
                            }),
                            current_scope,
                        ) && (ice_fill.scope != Some(scope)
                            || due_after(&self.last_ice_fill_scan, Duration::from_millis(300)))
                        {
                            *ice_fill = scan_ice_fill_state(host, projection, scope, &ice_fill);
                            *self.last_ice_fill_scan.lock().unwrap() = Some(Instant::now());
                        }
                    }
                    {
                        let mut water = self.water_board.lock().unwrap();
                        if room != Some("Water Board")
                            || current_scope.is_none()
                            || !config.puzzle_water_board
                        {
                            *water = WaterBoardState::default();
                            *self.last_water_scan.lock().unwrap() = None;
                        } else if let (Some(projection), Some(scope)) = (
                            active_projection.as_ref().filter(|projection| {
                                projection.room == "Water Board" && projection.terracotta_found
                            }),
                            current_scope,
                        ) && (water.scope != Some(scope)
                            || (water.status != SolverStatus::Suggested
                                && due_after(&self.last_water_scan, Duration::from_millis(500))))
                        {
                            // The piston wall/gate wool changes after the
                            // first lever click. Preserve the *initially
                            // verified* layout, as Skyblocker does, rather
                            // than clearing the solution every 500 ms.
                            *water = scan_water_board_state(host, projection, scope);
                            *self.last_water_scan.lock().unwrap() = Some(Instant::now());
                        }
                    }
                    {
                        let mut maze = self.teleport_maze.lock().unwrap();
                        if room != Some("Teleport Maze")
                            || current_scope.is_none()
                            || !config.puzzle_teleport_maze
                        {
                            *maze = TeleportMazeState::default();
                            *self.last_player_position.lock().unwrap() = None;
                        } else if let (Some(projection), Some(scope), Some(position)) = (
                            active_projection.as_ref().filter(|projection| {
                                projection.room == "Teleport Maze" && projection.terracotta_found
                            }),
                            current_scope,
                            Some(position),
                        ) {
                            if maze.scope != Some(scope) {
                                maze.scope = Some(scope);
                                maze.pads = scan_teleport_pads(host, projection);
                                maze.status = if maze.pads.is_empty() {
                                    SolverStatus::InsufficientEvidence
                                } else {
                                    SolverStatus::Unknown
                                };
                                maze.visited.clear();
                            }
                            if let Some(previous) = *self.last_player_position.lock().unwrap() {
                                record_teleport_jump(&mut maze, previous, position);
                            }
                            *self.last_player_position.lock().unwrap() = Some(position);
                        }
                    }
                    {
                        let mut tic_tac_toe = self.tic_tac_toe.lock().unwrap();
                        invalidate_tic_tac_toe_scope(&mut tic_tac_toe, room, current_scope);
                        if !config.puzzle_tic_tac_toe {
                            *tic_tac_toe = TicTacToeState::default();
                            *self.last_ttt_scan.lock().unwrap() = None;
                        } else if room == Some("Tic Tac Toe") {
                            let projection = active_projection.as_ref().filter(|projection| {
                                projection.room == "Tic Tac Toe" && projection.terracotta_found
                            });
                            match projection {
                                None => {
                                    *tic_tac_toe = TicTacToeState {
                                        scope: current_scope,
                                        status: SolverStatus::InsufficientEvidence,
                                        ..TicTacToeState::default()
                                    };
                                    *self.last_ttt_scan.lock().unwrap() = None;
                                }
                                Some(projection) => {
                                    if let Some(scope) = current_scope {
                                        if tic_tac_toe.scope != Some(scope) {
                                            *tic_tac_toe = scan_tic_tac_toe_state(
                                                host,
                                                Some(projection),
                                                scope,
                                            );
                                            *self.last_ttt_scan.lock().unwrap() =
                                                Some(Instant::now());
                                        } else if due_after(
                                            &self.last_ttt_scan,
                                            Duration::from_millis(500),
                                        ) {
                                            *tic_tac_toe = scan_tic_tac_toe_state(
                                                host,
                                                Some(projection),
                                                scope,
                                            );
                                        }
                                    }
                                }
                            }
                        } else {
                            *self.last_ttt_scan.lock().unwrap() = None;
                        }
                    }
                }
            }
        } else {
            *self.last_room_scan.lock().unwrap() = None;
            *self.last_tile_refresh.lock().unwrap() = None;
            *self.last_entity_scan.lock().unwrap() = None;
            *self.projection.lock().unwrap() = None;
            *self.room_detection.lock().unwrap() = RoomDetection::default();
            self.hidden_waypoints.lock().unwrap().clear();
            self.starred_entity_ids.lock().unwrap().clear();
            *self.starred_stand_count.lock().unwrap() = 0;
            self.secret_entity_positions.lock().unwrap().clear();
            self.explored_tiles.lock().unwrap().clear();
            *self.last_party_scan.lock().unwrap() = None;
            self.dungeon_doors.lock().unwrap().clear();
            *self.map_image.lock().unwrap() = None;
            *self.map_context.lock().unwrap() = map_style::MapHudContext::default();
            *self.last_map_update.lock().unwrap() = None;
            *self.dungeon_keys.lock().unwrap() = DungeonKeys::default();
            self.reset_puzzle_solvers();
            *self.hud.lock().unwrap() = HudState::default();
        }
        if in_catacombs && config.dungeon_star_scan && config.star_mobs {
            if due_after(&self.last_star_scan, Duration::from_millis(250)) {
                if let (Some(level), Some(position)) = (
                    host.level("minecraft:overworld"),
                    host.local_player().and_then(|p| p.entity().position(host)),
                ) {
                    let (stands, _, _, mobs) = scan_starred_entities(host, level, position);
                    *self.starred_stand_count.lock().unwrap() = stands;
                    *self.starred_entity_ids.lock().unwrap() = mobs;
                }
            }
        } else {
            *self.last_star_scan.lock().unwrap() = None;
            *self.starred_stand_count.lock().unwrap() = 0;
            self.starred_entity_ids.lock().unwrap().clear();
        }
        if host.consume_click(MOD_ID, "toggle_waypoints") {
            let mut visible = self.visible.lock().unwrap();
            *visible = !*visible;
            let state = if *visible { "ON" } else { "OFF" };
            if in_catacombs {
                if let Some(player) = host.local_player() {
                    if let Some(position) = player.entity().position(host) {
                        let detection = self.room_detection.lock().unwrap().clone();
                        let keys = self.dungeon_keys.lock().unwrap();
                        let hud = self.hud.lock().unwrap();
                        write_room_debug(
                            host,
                            rooms,
                            points,
                            position,
                            &detection,
                            &keys,
                            &hud,
                            self.map_packets_seen.load(Ordering::Relaxed),
                            self.map_packets_seen_dungeon.load(Ordering::Relaxed),
                            &self.dungeon_splits.lock().unwrap().debug(Instant::now()),
                        );
                    }
                }
            }
            let zone_state = self.zone.lock().unwrap();
            let zone = zone_state.name.clone();
            let in_catacombs = zone_state.in_catacombs;
            let config = self.config(host);
            let detection = self.room_detection.lock().unwrap().clone();
            let active = if in_catacombs {
                detection.projection.as_ref().map_or(0, |projection| {
                    points
                        .iter()
                        .filter(|point| {
                            point_room_matches(point, &projection.room)
                                && matches!(point.source, PointSource::Odin | PointSource::Stella)
                                && config
                                    .waypoints
                                    .categories
                                    .iter()
                                    .any(|category| category == &point.category)
                        })
                        .count()
                })
            } else {
                0
            };
            let room = detection.room.as_deref().unwrap_or("INCONNUE");
            let core = detection
                .core
                .map_or_else(|| "INCONNUE".to_owned(), |core| core.to_string());
            let rotation = detection.rotation.map_or_else(
                || "INCONNUE".to_owned(),
                |rotation| {
                    match rotation {
                        0 => "NORTH",
                        1 => "SOUTH",
                        2 => "WEST",
                        3 => "EAST",
                        _ => "?",
                    }
                    .to_owned()
                },
            );
            let _ = host.show_action_bar(Text::literal(format!(
                "[Waypoints] Room: {room} | Core: {core} | Rot: {rotation} | Points: {active} | {state} | Zone: {}",
                zone_label(&zone)
            )));
        }
        for (id, _, command) in SHORTCUTS {
            if host.consume_click(MOD_ID, id) {
                let _ = host.send_chat(command);
            }
        }
    }

    fn client_particle_added(
        &self,
        _context: &dyn mod_api::LoopContext,
        event: &mut ClientParticleAddedEvent<'_>,
    ) -> Flow {
        let config = self.config_from_loaded();
        let filters = &config.filters;
        let matches = mod_api::__private::particle_name(event.options.ty).is_some_and(|name| {
            particle_matches(name, filters)
                || drop_particle_matches(
                    name,
                    event.options.item.as_deref().unwrap_or(&[]),
                    filters,
                )
        });
        if matches {
            event.cancelled = true;
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn entity_outline(&self, host: &dyn ClientHost, event: &mut EntityOutlineEvent<'_>) {
        let _timer = PhaseTimer::start(5);
        ENTITY_OUTLINE_SEEN.store(true, Ordering::Relaxed);
        if host
            .local_player()
            .is_some_and(|player| player.entity().id() == event.entity_id)
        {
            if self.zone.lock().unwrap().in_catacombs {
                *event.outline = None;
            }
            return;
        }
        let config = self.config(host);
        {
            let entity = host.entity(event.entity_id);
            let name = entity.and_then(|e| e.name(host));
            let in_catacombs = self.zone.lock().unwrap().in_catacombs;
            if in_catacombs
                && config.livid_colors
                && name.as_deref().is_some_and(|name| {
                    clean_zone_text(name).to_ascii_lowercase().contains("livid")
                })
            {
                *event.outline = Some(0xffff55ff);
                return;
            }
            if in_catacombs
                && self.dungeon_splits.lock().unwrap().floor_number() == 7
                && config.dragon_boxes
                && event.kind == "minecraft:ender_dragon"
            {
                *event.outline = Some(0xffaa44);
                return;
            }
            if in_catacombs
                && let Some(color) = dungeon_special_outline(event.kind, name.as_deref(), &config)
            {
                *event.outline = Some(color);
                return;
            }
            if in_catacombs && config.star_mobs && config.dungeon_star_scan {
                if self
                    .starred_entity_ids
                    .lock()
                    .unwrap()
                    .contains(&event.entity_id)
                {
                    *event.outline = Some(0x00ffff);
                    return;
                }
            }
            let allowed = if in_catacombs && config.strict_dungeon_stars && config.dungeon_star_scan
            {
                self.starred_entity_ids
                    .lock()
                    .unwrap()
                    .contains(&event.entity_id)
            } else {
                true
            };
            if allowed {
                let glow_config = if in_catacombs {
                    Config {
                        star_mobs: config.star_mobs && config.dungeon_star_scan,
                        ..Config::default()
                    }
                } else {
                    config.clone()
                };
                if let Some(color) = glow_kind(event.kind, name.as_deref(), &glow_config) {
                    *event.outline = Some(color);
                }
            } else if in_catacombs {
                *event.outline = None;
            }
            if config.filters.dead
                && entity
                    .and_then(|e| host.living(e))
                    .and_then(|l| l.health(host))
                    .is_some_and(|h| h <= 0.0)
            {
                *event.outline = None;
            }
        }
    }

    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        let _timer = PhaseTimer::start(6);
        if event.stage != RenderLevelStage::AfterLevel {
            return;
        }
        let config = self.config(host);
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
        if in_catacombs {
            blood_camp::render(host, event, &mut lines, &mut quads);
            self.devices.lock().unwrap().render(
                host,
                event,
                &config.devices,
                &mut lines,
                &mut quads,
            );
            if self.dungeon_splits.lock().unwrap().floor_number() == 7
                && (config.dragon_boxes || config.dragon_tracer)
                && let Some(level) = host.level("minecraft:overworld")
                && let Some(dragons) =
                    level.entities_in(host, [-300.0, 0.0, -300.0], [300.0, 256.0, 300.0])
            {
                for dragon in dragons {
                    if dragon
                        .kind(host)
                        .is_none_or(|kind| kind.id(host) != "minecraft:ender_dragon")
                    {
                        continue;
                    }
                    let Some(at) = dragon.position(host) else {
                        continue;
                    };
                    if config.dragon_boxes {
                        add_box(
                            &mut lines,
                            &mut quads,
                            [at[0] - 2.0, at[1], at[2] - 2.0],
                            [at[0] + 2.0, at[1] + 4.0, at[2] + 2.0],
                            0xffffaa22,
                            WorldDepth::ThroughWalls,
                        );
                    }
                    if config.dragon_tracer {
                        lines.push(WorldLine::new(
                            [pos[0], pos[1] + 1.6, pos[2]],
                            [at[0], at[1] + 2.0, at[2]],
                            0xffffaa22,
                            2.0,
                            WorldDepth::ThroughWalls,
                        ));
                    }
                }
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
            let weirdos = self.weirdos.lock().unwrap().clone();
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
            let boulder = self.boulder.lock().unwrap().clone();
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
            let beams = self.beams.lock().unwrap().clone();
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
        if in_catacombs && config.puzzle_quiz && current_room.as_deref() == Some("Quiz") {
            let quiz = self.quiz.lock().unwrap().clone();
            if quiz.status == SolverStatus::Suggested {
                for (index, choice) in quiz.choices.iter().enumerate() {
                    if let Some([x, y, z]) = choice {
                        let correct = quiz.answer == Some((b'a' + index as u8) as char);
                        add_box(
                            &mut lines,
                            &mut quads,
                            [*x as f64 - 0.6, *y as f64 - 1.0, *z as f64 - 0.6],
                            [*x as f64 + 0.6, *y as f64 + 1.2, *z as f64 + 0.6],
                            if correct { 0xff00e676 } else { 0xffff1744 },
                            WorldDepth::ThroughWalls,
                        );
                    }
                }
            }
        }
        if in_catacombs && config.puzzle_ice_fill && current_room.as_deref() == Some("Ice Fill") {
            let ice = self.ice_fill.lock().unwrap().clone();
            if ice.status == SolverStatus::Suggested {
                add_ice_fill_path(&mut lines, &ice.path);
            }
        }
        if in_catacombs
            && config.puzzle_tic_tac_toe
            && current_room.as_deref() == Some("Tic Tac Toe")
        {
            let tic_tac_toe = self.tic_tac_toe.lock().unwrap().clone();
            if tic_tac_toe.status == SolverStatus::Suggested {
                for [x, y, z] in tic_tac_toe.best_moves {
                    add_tic_tac_toe_move(&mut lines, &mut quads, [x, y, z]);
                }
            }
        }
        if in_catacombs
            && config.puzzle_teleport_maze
            && current_room.as_deref() == Some("Teleport Maze")
        {
            let maze = self.teleport_maze.lock().unwrap().clone();
            for pad in maze.pads {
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
            let water = self.water_board.lock().unwrap().clone();
            if water.status == SolverStatus::Suggested {
                let pending = water_pending(&water);
                if let Some(&(index, delay, [x, y, z])) = pending.first() {
                    add_box(
                        &mut lines,
                        &mut quads,
                        [x as f64 - 0.2, y as f64 - 0.2, z as f64 - 0.2],
                        [x as f64 + 1.2, y as f64 + 1.2, z as f64 + 1.2],
                        0xff00e676,
                        WorldDepth::ThroughWalls,
                    );
                    if let Some((_, _, next)) = pending.get(1) {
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
                    let remaining = water
                        .started_at
                        .map_or(delay, |at| delay - at.elapsed().as_secs_f64());
                    let instruction = if remaining <= 0.0 {
                        "CLICK".to_owned()
                    } else if water.started_at.is_none() {
                        format!("après eau +{delay:.1}s")
                    } else {
                        format!("attendre {remaining:.1}s")
                    };
                    let _ = event.draw.text(&WorldText::new(
                        [x as f64 + 0.5, y as f64 + 1.35, z as f64 + 0.5],
                        format!("{}: {instruction}", water_lever_key(index)),
                        0xff00e676,
                        WorldDepth::ThroughWalls,
                    ));
                }
            }
        }
        for (&[x, y, z], &kind) in self.dungeon_doors.lock().unwrap().iter() {
            let (min, max) = door_bounds([x, y, z]);
            add_box(
                &mut lines,
                &mut quads,
                min,
                max,
                door_color(kind),
                WorldDepth::ThroughWalls,
            );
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
        let hidden = self.hidden_waypoints.lock().unwrap();
        if let Some(projection) = projection.as_ref().filter(|_| projection_ready) {
            for p in points.iter().filter(|p| {
                waypoints_visible
                    && config.dungeon_secrets
                    && config.waypoints.enabled
                    && point_room_matches(p, &projection.room)
                    && matches!(p.source, PointSource::Odin | PointSource::Stella)
                    && !hidden.contains(&waypoint_key(p))
                    && config.waypoints.categories.iter().any(|c| c == &p.category)
                    && (!config.waypoints.only_in_valid_zones
                        || (in_catacombs && point_is_in_zone(p.source, &zone)))
            }) {
                let at = projected_point(p, projection);
                if !waypoint_in_projection(at, projection) {
                    continue;
                }
                let d = [at[0] - pos[0], at[1] - pos[1], at[2] - pos[2]];
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > r2 {
                    continue;
                }
                let depth = if config.waypoints.through_walls {
                    WorldDepth::ThroughWalls
                } else {
                    WorldDepth::Tested
                };
                let color = waypoint_color(&p.category);
                let (min, max) = projected_aabb(p, projection);
                add_box(&mut lines, &mut quads, min, max, color, depth);
                if let Some(label) = waypoint_label(&p.category) {
                    let _ = event.draw.text(
                        &WorldText::new([at[0], max[1] + 0.35, at[2]], label, color, depth)
                            .scale(0.44)
                            .scale_with_distance()
                            .background(),
                    );
                }
            }
        }
        let _ = event.draw.lines(&lines);
        let _ = event.draw.quads(&quads);
    }
}
