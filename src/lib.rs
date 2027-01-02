// SPDX-License-Identifier: GPL-3.0-only
//! SkyBlock Core: client-side visual helpers for Horizon.
mod architect_draft;
mod auction_clipboard;
mod bin_price;
mod bindings;
mod config;
use config::{bool_field, config_from_value, load_config, read_json};
mod dungeon_puzzles;
mod dungeon_rooms;
mod puzzle_ice_fill;
mod puzzle_quiz;
mod puzzle_tic_tac_toe;
mod puzzle_water_board;
mod teleport_maze;
use dungeon_puzzles::{
    beams_render_pairs, blaze_stands, boulder_render_step, consume_boulder_click,
    handle_weirdo_npc_message, invalidate_beams_scope, invalidate_boulder_scope,
    invalidate_weirdos_scope, parse_npc_message, project_room_block, projection_scope,
    scan_beams_state, scan_boulder_state,
};
use dungeon_rooms::{
    detect_projection, door_bounds, door_color, dungeon_center, dungeon_origin, dungeon_tile,
    entity_in_projection, fairy_entry_door, hide_chest_or_essence_near, hide_secret_near,
    junction_kind, load_points, load_rooms, needs_tile_refresh, odin_clay_candidates,
    physical_corner, point_in_room_bounds, point_room_matches, possible_missing_tiles,
    project_room_coords, projected_aabb, projected_point, projection_complete,
    projection_entity_bounds, refresh_projection_terracotta, refresh_projection_tiles,
    refresh_slime_pivot, relative_to_actual, room_clay_probe, room_key, room_tile_count, scan_core,
    scan_doors, set_physical_corner, waypoint_in_projection, waypoint_key,
};
use puzzle_ice_fill::{add_ice_fill_path, scan_ice_fill_state};
use puzzle_quiz::QuizState;
use puzzle_tic_tac_toe::{
    add_tic_tac_toe_move, invalidate_tic_tac_toe_scope, scan_tic_tac_toe_state,
};
use puzzle_water_board::{
    observe_water_click, scan_water_board_state, water_board_color, water_lever_key, water_pending,
    water_room_local,
};
pub use teleport_maze::observe as observe_maze_teleport;
mod hud_parsing;
use hud_parsing::{
    clean_zone_text, point_is_in_zone, tab_zone, tab_zone_kind, update_dungeon_keys,
    update_dungeon_keys_from_tab, update_hud_from_tab,
};
mod dungeon_debug;
use dungeon_debug::write_room_debug;
mod blood_camp;
mod chat_compaction;
mod chat_copy;
mod chat_motion;
mod chat_tabs;
mod client_tick;
mod dungeon_render;
#[cfg(test)]
mod odin_clay_tests;
pub use chat_copy::{
    hovered_row as chat_copy_hovered_row, is_timestamp_node as is_chat_timestamp_node,
    observe as observe_chat_copy,
};
pub use chat_motion::{
    Settings as ChatMotionSettings, arrived as chat_message_arrived,
    input_frame as chat_input_frame, input_offset as chat_input_offset,
    message_offset as chat_message_offset, set_input_frame as set_chat_input_frame,
    settings as chat_motion_settings,
};
pub use chat_tabs::{
    clear_keyboard_focus as clear_chat_tab_focus, click as click_chat_tab,
    keyboard_ready as chat_tab_keyboard_ready, widgets as chat_tab_widgets,
};
pub use chat_tabs::{
    forget as forget_chat_tab_id, geometry as chat_tab_geometry, outgoing as chat_tab_outgoing,
    prune_due as chat_tabs_prune_due, refresh_due as chat_tabs_refresh_due,
    retain as retain_chat_tab_ids, visible as chat_tab_visible,
};
mod chat_timestamp;
mod croesus_overlay;
mod croesus_runs;
mod drt;
mod drt_fancy;
mod drt_style;
mod drt_ui;
pub use blood_camp::{
    active as blood_camp_active, head_kind as blood_head_kind, moved as observe_blood_movement,
    ping as blood_server_ping, retain as retain_blood_entities,
    take_title as take_blood_camp_title,
};
pub use chat_compaction::{
    LineId as ChatLineId, Merge as ChatCompaction, canonical_key_json as canonical_chat_key,
    clear as clear_chat_compaction, compact as compact_chat_line, counter as chat_counter,
    identify as identify_chat_line,
};
mod chest_profit;
mod command_completion;
pub use command_completion::suggest as skyblock_command_suggestions;
mod class_ability;
pub use class_ability::take as take_class_ability;
mod detexturify;
mod head_display_size;
pub use head_display_size::scale as gui_head_scale;
mod devices;
pub use detexturify::{
    configured as detexturify_configured, head_texture as detexturify_head_texture,
    model as detexturify_model,
};
static HIDE_BLOCK_PARTICLES: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
pub fn hide_block_particles() -> bool {
    HIDE_BLOCK_PARTICLES.load(Ordering::Relaxed)
}
mod boss_hud;
mod livid_helper;
pub use livid_helper::{
    WOOL as LIVID_WOOL, observe_blindness as observe_livid_blindness,
    observe_wool as observe_livid_wool,
};
mod odin_tick_timers;
pub use odin_tick_timers::observe_world_tick as odin_timer_world_tick;
pub use odin_tick_timers::observed_chat as odin_timer_chat;
pub use odin_tick_timers::server_ping as odin_timer_ping;
mod party_finder_classes;
mod terracotta_timer;
pub use terracotta_timer::{
    clear_terracotta_timer, observe_terracotta_pot, observes_terracotta_timer,
    terracotta_server_ping,
};
mod ability_overlays;
pub use ability_overlays::observe_held_ability;
mod boss_overlays;
mod dragons;
pub use dragons::{
    m7_dragon_server_ping, m7_dragon_statue_at, observe_m7_dragon_health,
    observe_m7_dragon_particles, observe_m7_dragon_position, observe_m7_dragon_spawn,
    observe_m7_dragon_spray, observe_m7_dragon_statue_gone, observing_m7_dragons,
    remove_m7_dragon_entity, reset_m7_dragon_packets, take_m7_dragon_title,
};
mod dungeon_score;
mod dungeon_splits;
mod duplex_audio;
mod economy;
mod profile_viewer;
pub use economy::is_market_cache_file;
mod enchant_palette;
mod inventory;
mod inventory_perf;
mod item_browser;
pub mod item_crash_cache;
mod item_tooltips;
pub mod lava_to_water;
mod leap;
mod leap_slots;
mod leap_ui;
mod loadout_highlight;
mod map_style;
mod menu_fps;
mod prism_audio;
pub mod prism_crosshair;
mod prism_hud;
mod skyblock_election;
pub use prism_hud::observe_prism_tab_key;
mod zoom;
pub use devices::{observe_active_device_name, take_device_completion_title};
pub use menu_fps::override_limit as menu_fps_override;
pub use terminals::claim_manual_terminal_clone;
pub use terminals::gui_scale_override as terminal_gui_scale_override;
mod player_outline;
mod protection;
mod server_absorption;
mod settings_paint;
mod settings_schema;
mod settings_ui;
mod storage_pages;
mod storage_viewer;
pub use settings_paint::{
    Command as SettingsPaintCommand, Frame as SettingsPaintFrame, metrics as settings_metrics,
    take as take_settings_frame,
};
mod inventory_buttons;
mod mask_hud;
mod party_finder;
mod party_helper;
pub use party_helper::{party_display_skin_names, update_party_display_skins};
mod public_item_data;
mod skysoft_actionbar;
pub use mask_hud::ping as mask_server_ping;
pub use mask_hud::take_alert as take_mask_alert;
mod skysoft_hud;
pub use skysoft_hud::{chat_compaction_enabled, chat_search_enabled};
mod skysoft_hud_draw;
mod skysoft_server_info;
pub use skysoft_server_info::{
    observe_hud_fps, observe_server_pong, observe_server_time, reset_server_time,
    should_send_server_ping,
};
mod skysoft_layout;
mod skysoft_pet;
mod skysoft_pet_render;
pub use skysoft_hud::{
    Snapshot as SkysoftHudSnapshot, active as skysoft_hud_active, chat_timestamp_prefix,
    current_chat_history_limit, heart_stack_height as skysoft_heart_stack_height,
    observe_hearts as observe_skysoft_hearts, observe_snapshot as observe_skysoft_snapshot,
    snapshot_due as skysoft_snapshot_due, stable_heart_y as skysoft_stable_heart_y,
    stop_heart_bobbing as skysoft_stop_heart_bobbing,
};
mod terminals;
mod tooltip_pan;
mod valuation;
#[cfg(test)]
mod visual_filters_tests;
pub use devices::block_completed_arrow;
pub use devices::{device_block_position, observe_device_block, observe_device_frames};
pub use protection::WorldDropDecision;

static CLIENT_IDENTITY: Mutex<Option<(mod_api::LevelRef, String)>> = Mutex::new(None);
static SERVER_ABSORPTION: Mutex<server_absorption::Tracker<(mod_api::LevelRef, i32)>> =
    Mutex::new(server_absorption::Tracker::new());

pub fn observe_server_absorption(level: mod_api::LevelRef, entity: i32, amount: f32) {
    SERVER_ABSORPTION
        .lock()
        .unwrap()
        .observe((level, entity), amount);
}

pub fn clear_server_absorption() {
    SERVER_ABSORPTION.lock().unwrap().clear();
}

pub fn server_absorption_amount(level: mod_api::LevelRef, entity: i32, fallback: f32) -> f32 {
    SERVER_ABSORPTION
        .lock()
        .unwrap()
        .displayed((level, entity), fallback)
}

/// Read from the connected remote profile, not the server-only PlayerRef::name.
pub fn observe_client_identity(level: mod_api::LevelRef, name: &str) {
    let mut identity = CLIENT_IDENTITY.lock().unwrap();
    if !matches!(&*identity, Some((scope, current)) if *scope == level && current == name) {
        *identity = Some((level, name.to_owned()));
    }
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

pub use prism_hud::{observe_sidebar as observe_prism_sidebar, observe_tab_skins};

/// Passive scoreboard observer shared by dungeon timers and inventory availability.
pub fn observe_dungeon_sidebar(level: mod_api::LevelRef, lines: &[String]) {
    dungeon_splits::observe_sidebar(level, lines);
    dungeon_score::sidebar(level, lines);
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
static HIDE_LIGHTNING: AtomicBool = AtomicBool::new(true);
static FALLING_MODEL_CALLS: AtomicU64 = AtomicU64::new(0);
static CLIENT_MAPS: OnceLock<Mutex<ClientMapSnapshots>> = OnceLock::new();
static TIC_TAC_TOE_FRAMES: Mutex<Option<TicTacToeFrameSnapshot>> = Mutex::new(None);
static ITEM_FRAME_SCOPE: Mutex<Option<(mod_api::LevelRef, bool, bool)>> = Mutex::new(None);

pub fn dungeon_frame_observers(level: mod_api::LevelRef) -> (bool, bool) {
    ITEM_FRAME_SCOPE
        .lock()
        .unwrap()
        .filter(|(scope, _, _)| *scope == level)
        .map_or((false, false), |(_, maps, arrows)| (maps, arrows))
}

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

pub fn hide_lightning() -> bool {
    HIDE_LIGHTNING.load(Ordering::Relaxed)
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
    if columns.is_empty() {
        return;
    }
    let visible_width = (columns.end - columns.start) as usize;
    for row in rows {
        let Ok(start) = usize::try_from(row * i64::from(width) + columns.start) else {
            break;
        };
        let Some(source) = patch.get(start..) else {
            break;
        };
        let count = source.len().min(visible_width);
        let offset = ((i64::from(y) + row) * 128 + i64::from(x) + columns.start) as usize;
        pixels[offset..offset + count].copy_from_slice(&source[..count]);
    }
}

/// Passive native observer: copy the held-map store and apply the pending server
/// patch to that copy. The game then handles the unchanged packet normally.
/// No room-derived pixels and no packets cancelled, modified, requested or sent.
pub fn observe_client_map<'a>(
    level: mod_api::LevelRef,
    id: i32,
    data: mod_api::MapState,
    markers: Vec<ClientMapMarker>,
    skins: impl IntoIterator<Item = (u32, &'a str)>,
) {
    let mut maps = CLIENT_MAPS.get_or_init(Default::default).lock().unwrap();
    maps.observe(level, id, ClientMapSnapshot { data, markers });
    for (id, skin) in skins {
        if maps.skins.get(&id).is_none_or(|current| current != skin) {
            maps.skins.insert(id, skin.to_owned());
        }
    }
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
                "LEVER",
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
    enabled: bool,
    x: f32,
    y: f32,
    scale: f32,
    outline: bool,
    fancy: bool,
    background_blur: bool,
    show_self_head: bool,
    show_room_labels: bool,
    hide_checkmarks: bool,
}

impl Default for DungeonMapStyle {
    fn default() -> Self {
        // SkyBlock Enhanced (Hypixel)/config/skyblocker.json, dungeons.dungeonMap.
        Self {
            enabled: true,
            x: 2.0,
            y: 2.0,
            scale: 1.4,
            outline: true,
            fancy: true,
            background_blur: false,
            show_self_head: true,
            show_room_labels: true,
            hide_checkmarks: true,
        }
    }
}

#[derive(Default)]
struct ConfigStore(std::sync::RwLock<Option<std::sync::Arc<Config>>>);
impl ConfigStore {
    fn get(&self) -> Option<std::sync::Arc<Config>> {
        self.0.read().unwrap().clone()
    }
    fn get_or_init(&self, init: impl FnOnce() -> Config) -> std::sync::Arc<Config> {
        if let Some(config) = self.get() {
            return config;
        }
        let config = std::sync::Arc::new(init());
        self.0.write().unwrap().get_or_insert(config).clone()
    }
    fn replace(&self, config: Config) {
        *self.0.write().unwrap() = Some(std::sync::Arc::new(config));
    }
}

#[derive(Clone, Debug)]
struct Config {
    blood_camp: blood_camp::Settings,
    terminals: terminals::Settings,
    devices: devices::Settings,
    economy: economy::Settings,
    drt: drt::Settings,
    leap_menu: bool,
    skysoft_pet: bool,
    skysoft_information: skysoft_server_info::Settings,
    custom_scoreboard: bool,
    custom_tab: bool,
    mute_duplex: bool,
    skysoft_layout: serde_json::Value,
    stop_heart_bobbing: bool,
    masks: mask_hud::Settings,
    inventory_buttons: bool,
    party_finder: party_finder::Settings,
    party_finder_classes: party_finder_classes::Settings,
    party_helper: party_helper::Settings,
    leap_scale: f32,
    leap_map: bool,
    leap_keybinds: bool,
    item_protection: bool,
    slot_bindings: bool,
    croesus_runs: bool,
    tooltip_scroll: bool,
    enchant_colors: bool,
    profile_viewer: bool,
    storage_previews: bool,
    storage_overlay: storage_viewer::Settings,
    auction_clipboard: bool,
    class_ability: bool,
    filters: Filters,
    waypoints: WaypointConfig,
    star_mobs: bool,
    slayer_bosses: bool,
    player_classes: bool,
    strict_dungeon_stars: bool,
    room_analysis: bool,
    room_clear_alerts: bool,
    dungeon_star_scan: bool,
    dungeon_secrets: bool,
    puzzle_blaze: bool,
    puzzle_three_weirdos: bool,
    puzzle_tic_tac_toe: bool,
    puzzle_boulder: bool,
    puzzle_creeper_beams: bool,
    puzzle_quiz: bool,
    draft_reminder: bool,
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
    dragons: dragons::Settings,
    fairy_entrance: FairyEntranceSettings,
    dungeon_hud: DungeonHudSettings,
    boss_overlays: boss_overlays::Settings,
    ability_overlays: ability_overlays::Settings,
    map_style: DungeonMapStyle,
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
            skysoft_pet: false,
            skysoft_information: skysoft_server_info::Settings::load(
                &serde_json::Value::Null,
                skysoft_hud::information_config(),
            ),
            skysoft_layout: serde_json::Value::Null,
            custom_scoreboard: true,
            custom_tab: true,
            mute_duplex: true,
            stop_heart_bobbing: true,
            masks: mask_hud::Settings::default(),
            inventory_buttons: true,
            party_finder: party_finder::Settings::default(),
            party_finder_classes: party_finder_classes::Settings::default(),
            party_helper: party_helper::Settings::default(),
            leap_scale: 1.2,
            leap_map: true,
            leap_keybinds: true,
            item_protection: true,
            slot_bindings: true,
            croesus_runs: true,
            drt: drt::Settings::default(),
            tooltip_scroll: true,
            enchant_colors: true,
            profile_viewer: true,
            storage_previews: true,
            storage_overlay: storage_viewer::Settings::default(),
            auction_clipboard: true,
            class_ability: true,
            filters: Filters::default(),
            waypoints: WaypointConfig::default(),
            star_mobs: false,
            slayer_bosses: false,
            player_classes: false,
            strict_dungeon_stars: false,
            room_analysis: true,
            room_clear_alerts: true,
            dungeon_star_scan: true,
            dungeon_secrets: true,
            puzzle_blaze: true,
            puzzle_three_weirdos: true,
            puzzle_tic_tac_toe: true,
            puzzle_boulder: true,
            puzzle_creeper_beams: true,
            puzzle_quiz: true,
            draft_reminder: true,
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
            dragons: dragons::Settings::default(),
            fairy_entrance: FairyEntranceSettings::default(),
            dungeon_hud: DungeonHudSettings::default(),
            boss_overlays: boss_overlays::Settings::default(),
            ability_overlays: ability_overlays::Settings::default(),
            map_style: DungeonMapStyle::default(),
            // Odin 0.4.2's unambiguous new Ice Fill signature. Its other new
            // signature is also listed for Withermancer and must not override it.
            core_aliases: HashMap::from([(-1936614296, "Ice Fill".to_owned())]),
        }
    }
}

#[derive(Clone, Debug)]
struct FairyEntranceSettings {
    enabled: bool,
    color: u32,
}

type DungeonHudSettings = dungeon_score::Settings;

impl Default for FairyEntranceSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            color: 0xffff1493,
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
    pending: HashMap<String, dungeon_puzzles::WeirdoClue>,
    retry_at: Option<Instant>,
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
    entrance: Option<([i32; 2], i32)>,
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

fn skyblocker_map_draws(image: &DungeonMapImage, style: &DungeonMapStyle) -> Vec<mod_api::GuiDraw> {
    use mod_api::{GuiDraw, client::hud_layout::PoseOp};
    let mut draws = vec![GuiDraw::Push(vec![
        PoseOp::Translate(style.x, style.y),
        PoseOp::Scale(style.scale, style.scale),
    ])];
    if style.background_blur {
        draws.push(GuiDraw::Fill {
            x0: 0,
            y0: 0,
            x1: 128,
            y1: 128,
            color: 0x66000000,
        });
    }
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

#[derive(Clone, Default)]
struct DungeonKeys {
    wither: bool,
    blood: bool,
    blood_open: bool,
    wither_tab_present: bool,
    blood_tab_present: bool,
}

#[derive(Default)]
struct HudState {
    score: Option<String>,
    secrets: Option<String>,
    devices: Option<String>,
    timers: Vec<(String, Instant, Duration)>,
    secret_count: Option<u32>,
    announced_score: u32,
    blood_ready_at: Option<Instant>,
    run_started: Option<Instant>,
    phase: Option<(&'static str, Instant)>,
    splits: Vec<(&'static str, Duration)>,
    leap: Option<(String, Instant)>,
}

struct State {
    prism_hud: Mutex<prism_hud::View>,
    terminals: Mutex<terminals::Solver>,
    devices: Mutex<devices::Devices>,
    item_tooltips: Mutex<item_tooltips::Tooltips>,
    storage_viewer: Mutex<storage_viewer::Viewer>,
    economy: Mutex<economy::Economy>,
    item_browser: Mutex<item_browser::Browser>,
    chest_profit: Mutex<chest_profit::View>,
    config: ConfigStore,
    settings: Mutex<settings_ui::Screen>,
    pending_profile: Mutex<Option<String>>,
    pending_drt: Mutex<Option<drt_ui::Page>>,
    finder_classes: Mutex<party_finder_classes::Finder>,
    chat_world: Mutex<Option<mod_api::LevelRef>>,
    points: OnceLock<Vec<Point>>,
    points_by_room: OnceLock<HashMap<String, Vec<usize>>>,
    rooms: OnceLock<Vec<RoomInfo>>,
    inventory: Mutex<inventory::Inventory>,
    leap_party: Mutex<leap::Party>,
    leap_pending: Mutex<Option<(mod_api::MenuRef, Option<leap_ui::Intent>)>>,
    leap_view: Mutex<Option<leap_ui::View>>,
    leap_native_menu: Mutex<Option<mod_api::MenuRef>>,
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
    secret_entity_positions: Mutex<HashMap<u32, ([f64; 3], &'static str)>>,
    explored_tiles: Mutex<HashMap<(i32, i32), String>>,
    last_party_scan: Mutex<Option<Instant>>,
    dungeon_doors: Mutex<HashMap<[i32; 3], &'static str>>,
    last_door_scan: Mutex<Option<((i32, i32), Instant)>>,
    fairy_entry: Mutex<Option<[i32; 3]>>,
    map_image: Mutex<Option<DungeonMapImage>>,
    map_context: Mutex<map_style::MapHudContext>,
    dungeon_splits: Mutex<dungeon_splits::Splits>,
    dragons: Mutex<dragons::Tracker>,
    boss_candidates: Mutex<boss_overlays::Candidates>,
    last_map_update: Mutex<Option<Instant>>,
    map_packets_seen: AtomicU64,
    map_packets_seen_dungeon: AtomicU64,
    weirdos: Mutex<WeirdosState>,
    boulder: Mutex<BoulderState>,
    beams: Mutex<BeamsState>,
    tic_tac_toe: Mutex<TicTacToeState>,
    quiz: Mutex<QuizState>,
    draft_reminder: Mutex<architect_draft::Reminder>,
    ice_fill: Mutex<IceSolverState>,
    ice_path: Mutex<IceSolverState>,
    teleport_maze: Mutex<teleport_maze::Maze>,
    last_ice_fill_scan: Mutex<Option<Instant>>,
    water_board: Mutex<WaterBoardState>,
    last_water_scan: Mutex<Option<Instant>>,
    last_boulder_scan: Mutex<Option<Instant>>,
    last_beams_scan: Mutex<Option<Instant>>,
    last_ttt_scan: Mutex<Option<Instant>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            prism_hud: Mutex::new(prism_hud::View::default()),
            terminals: Mutex::new(terminals::Solver::default()),
            devices: Mutex::new(devices::Devices::default()),
            item_tooltips: Mutex::new(item_tooltips::Tooltips::default()),
            storage_viewer: Mutex::new(storage_viewer::Viewer::default()),
            economy: Mutex::new(economy::Economy::default()),
            item_browser: Mutex::new(item_browser::Browser::default()),
            chest_profit: Mutex::new(chest_profit::View::default()),
            config: ConfigStore::default(),
            settings: Mutex::new(settings_ui::Screen::default()),
            pending_profile: Mutex::new(None),
            pending_drt: Mutex::new(None),
            finder_classes: Mutex::new(party_finder_classes::Finder::default()),
            chat_world: Mutex::new(None),
            points: OnceLock::new(),
            points_by_room: OnceLock::new(),
            rooms: OnceLock::new(),
            inventory: Mutex::new(inventory::Inventory::default()),
            leap_party: Mutex::new(leap::Party::default()),
            leap_pending: Mutex::new(None),
            leap_view: Mutex::new(None),
            leap_native_menu: Mutex::new(None),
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
            last_door_scan: Mutex::new(None),
            fairy_entry: Mutex::new(None),
            map_image: Mutex::new(None),
            map_context: Mutex::new(map_style::MapHudContext::default()),
            dungeon_splits: Mutex::new(dungeon_splits::Splits::default()),
            dragons: Mutex::new(dragons::Tracker::default()),
            boss_candidates: Mutex::new(boss_overlays::Candidates::default()),
            last_map_update: Mutex::new(None),
            map_packets_seen: AtomicU64::new(0),
            map_packets_seen_dungeon: AtomicU64::new(0),
            weirdos: Mutex::new(WeirdosState::default()),
            boulder: Mutex::new(BoulderState::default()),
            beams: Mutex::new(BeamsState::default()),
            tic_tac_toe: Mutex::new(TicTacToeState::default()),
            quiz: Mutex::new(QuizState::default()),
            draft_reminder: Mutex::new(architect_draft::Reminder::default()),
            ice_fill: Mutex::new(IceSolverState::default()),
            ice_path: Mutex::new(IceSolverState::default()),
            teleport_maze: Mutex::default(),
            last_ice_fill_scan: Mutex::new(None),
            water_board: Mutex::new(WaterBoardState::default()),
            last_water_scan: Mutex::new(None),
            last_boulder_scan: Mutex::new(None),
            last_beams_scan: Mutex::new(None),
            last_ttt_scan: Mutex::new(None),
        }
    }
}

impl State {
    fn terminal_active(&self, host: &dyn ClientHost) -> bool {
        self.zone.lock().unwrap().in_catacombs
            && self.config.get().is_none_or(|c| c.terminal_solvers)
            && host.screen_menu().is_some()
            && host.screen_title().is_some_and(|t| {
                terminal_kind(&clean_zone_text(&t)).is_some_and(|kind| {
                    kind != TerminalKind::Melody
                        || self.config.get().is_none_or(|c| c.terminals.melody)
                })
            })
    }

    fn custom_terminal_active(&self, host: &dyn ClientHost) -> bool {
        self.config.get().is_some_and(|c| c.terminals.custom_gui) && self.terminal_active(host)
    }

    fn spirit_leap_open(&self, host: &dyn ClientHost) -> bool {
        host.screen_title()
            .is_some_and(|s| clean_zone_text(&s).trim() == "Spirit Leap")
            && host.screen_menu().is_some()
    }

    fn leap_menu_open(&self, host: &dyn ClientHost) -> bool {
        self.config.get().is_none_or(|c| c.leap_menu) && self.spirit_leap_open(host)
    }

    fn leap_active(&self, host: &dyn ClientHost) -> bool {
        self.leap_menu_open(host)
            && host.screen_menu().is_some_and(|menu| {
                self.leap_view
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|view| view.is_for(menu))
            })
    }

    fn leap_intent(&self, host: &dyn ClientHost, index: usize) -> Option<leap_ui::Intent> {
        let menu = host.screen_menu()?;
        self.leap_view.lock().unwrap().as_ref()?.key(menu, index)
    }

    fn leap_click(&self, host: &mut dyn ClientHost, intent: &leap_ui::Intent) {
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let slot = {
            let party = self.leap_party.lock().unwrap();
            party
                .targets(host, menu)
                .and_then(|targets| intent.slot(host, &targets))
        };
        let submitted = slot.is_some_and(|slot| {
            menu.click(
                host,
                &[mod_api::MenuClick::Pickup {
                    slot: Some(slot),
                    button: mod_api::MouseButton::Left,
                }],
            )
        });
        if !submitted {
            *self.leap_native_menu.lock().unwrap() = Some(menu);
            *self.leap_view.lock().unwrap() = None;
        }
    }

    fn reset_puzzle_solvers(&self) {
        *self.weirdos.lock().unwrap() = WeirdosState::default();
        *self.boulder.lock().unwrap() = BoulderState::default();
        *self.beams.lock().unwrap() = BeamsState::default();
        *self.tic_tac_toe.lock().unwrap() = TicTacToeState::default();
        *self.ice_fill.lock().unwrap() = IceSolverState::default();
        *self.ice_path.lock().unwrap() = IceSolverState::default();
        *self.teleport_maze.lock().unwrap() = teleport_maze::Maze::default();
        teleport_maze::clear_packets();
        *self.last_ice_fill_scan.lock().unwrap() = None;
        *self.water_board.lock().unwrap() = WaterBoardState::default();
        *self.last_water_scan.lock().unwrap() = None;
        *self.last_boulder_scan.lock().unwrap() = None;
        *self.last_beams_scan.lock().unwrap() = None;
        *self.last_ttt_scan.lock().unwrap() = None;
    }
}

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

fn starred_mob_match(stand: [f64; 3], mobs: &[(u32, [f64; 3])]) -> (usize, Option<u32>) {
    let mut count = 0;
    let mut fallback = [(0, f64::INFINITY); 2];
    let mut strict = fallback;
    let insert = |nearest: &mut [(u32, f64); 2], candidate: (u32, f64)| {
        if candidate.1 < nearest[0].1 {
            nearest[1] = nearest[0];
            nearest[0] = candidate;
        } else if candidate.1 < nearest[1].1 {
            nearest[1] = candidate;
        }
    };
    for &(id, at) in mobs {
        let [dx, dy, dz] = std::array::from_fn(|i| stand[i] - at[i]);
        let xz2 = dx * dx + dz * dz;
        if xz2 <= 36.0 && dy.abs() <= 4.0 {
            count += 1;
            let candidate = (id, xz2 + dy * dy);
            insert(&mut fallback, candidate);
            if starred_label_near_mob(at, stand) {
                insert(&mut strict, candidate);
            }
        }
    }
    let [(id, distance), (_, second)] = if strict[0].1.is_finite() {
        strict
    } else {
        fallback
    };
    // At 6 blocks the marker can belong to another moving miniboss.
    // Refuse to associate it when another living target is comparably close.
    (
        count,
        (distance.is_finite() && second - distance > 1.0).then_some(id),
    )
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
    let mut stands = Vec::new();
    let mut mobs = Vec::new();
    for entity in entities {
        let Some(kind) = entity.kind(host).map(|kind| kind.id(host)) else {
            continue;
        };
        if kind == "minecraft:armor_stand" {
            if entity.name(host).is_some_and(|name| name.contains('✯'))
                && let Some(at) = entity.position(host)
            {
                stands.push(at);
            }
        } else if Some(entity.id()) != local_id
            && dungeon_mob_kind(&kind)
            && let Some(at) = entity.position(host)
        {
            mobs.push((entity.id(), at));
        }
    }
    let mut candidate_count = 0;
    let result = stands
        .iter()
        .filter_map(|&at| {
            let (count, id) = starred_mob_match(at, &mobs);
            candidate_count += count;
            id
        })
        .collect();
    (stands.len(), mobs.len(), candidate_count, result)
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

fn glow_kind(kind: &str, name: Option<&str>, star_mobs: bool, slayer_bosses: bool) -> Option<u32> {
    if !star_mobs && !slayer_bosses {
        return None;
    }
    let lower = kind.to_ascii_lowercase();
    if star_mobs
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
            .any(|mob| {
                name.unwrap_or("")
                    .as_bytes()
                    .windows(mob.len())
                    .any(|part| part.eq_ignore_ascii_case(mob.as_bytes()))
            }))
    {
        // entity_outline is vanilla's team colour contract: 0xRRGGBB.
        return Some(0xff00ff);
    }
    if slayer_bosses
        && ["slayer", "revenant", "tarantula", "sven", "voidling"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return Some(0xff0000);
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

fn waypoint_color(category: &str) -> u32 {
    match category {
        "ESSENCE" => 0xff0000ff,
        "CHEST" => 0xffffff00,
        "ITEM" => 0xff00ff00,
        "BAT" => 0xff808080,
        "CRYPT" | "PRINCE" | "REDSTONE_KEY" => 0xffff0000,
        "ETHERWARP" => 0xffaa00ff,
        _ => 0xff00ffff,
    }
}

fn waypoint_label(category: &str) -> Option<&'static str> {
    match category {
        "ESSENCE" => Some("Wither"),
        "CHEST" => Some("Chest"),
        "ITEM" => Some("Item"),
        "BAT" => Some("Bat"),
        "CRYPT" => Some("Crypt"),
        "REDSTONE_KEY" => Some("Redstone Key"),
        "LEVER" => Some("Lever"),
        "PRINCE" => Some("Prince"),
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
    let c = box_corners(min, max);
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
    box_edges(lines, c, color, depth);
}

fn box_corners(min: [f64; 3], max: [f64; 3]) -> [[f64; 3]; 8] {
    [
        [min[0], min[1], min[2]],
        [min[0], max[1], min[2]],
        [max[0], max[1], min[2]],
        [max[0], min[1], min[2]],
        [min[0], min[1], max[2]],
        [min[0], max[1], max[2]],
        [max[0], max[1], max[2]],
        [max[0], min[1], max[2]],
    ]
}

fn box_edges(lines: &mut Vec<WorldLine>, c: [[f64; 3]; 8], color: u32, depth: WorldDepth) {
    outline_edges(lines, c, color, depth, 1.5);
}

fn outline_edges(
    lines: &mut Vec<WorldLine>,
    c: [[f64; 3]; 8],
    color: u32,
    depth: WorldDepth,
    width: f32,
) {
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
            width,
            depth,
        ));
    }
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
    fn chat_history_capacity(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ChatHistoryCapacityEvent,
    ) -> Option<u32> {
        self.config.get_or_init(|| load_config(host));
        Some(event.vanilla.max(skysoft_hud::current_chat_history_limit()))
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut mod_api::InputKeyEvent<'_>) {
        if event.action != mod_api::KeyAction::Press || !host.playing() {
            return;
        }
        if host
            .mod_key(MOD_ID, "settings")
            .is_some_and(|(key, modifiers)| event.key == key && event.modifiers == modifiers.bits)
        {
            if host.mod_screen() == Some(MOD_ID) {
                self.settings.lock().unwrap().close(host);
                host.mod_screen_close(MOD_ID);
                return;
            }
            self.settings.lock().unwrap().reset();
            let _ = host.mod_screen_open(MOD_ID);
            return;
        }
        let config = self.config.get_or_init(|| load_config(host));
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
        if self.config.get_or_init(|| load_config(host)).filters.fire
            && event.effect == mod_api::BlockScreenEffect::Fire
        {
            event.cancelled = true;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn zoom(&self, host: &dyn ClientHost, _: &mut mod_api::ZoomEvent) -> Option<mod_api::Zoom> {
        self.config.get_or_init(|| load_config(host));
        let (key, _) = host.mod_key(MOD_ID, "zoom")?;
        let factor = zoom::factor(host.is_key_down(&key))?;
        Some(mod_api::Zoom {
            factor,
            smooth: true,
            turn: 1.0 / factor,
        })
    }

    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("tab_hud_modifier", "key.keyboard.m")
                .label("key.skyblock_core.tab_hud_modifier"),
        );
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("zoom", "key.keyboard.left.control")
                .label("key.skyblock_core.zoom"),
        );
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("class_ability", "key.keyboard.v")
                .label("key.skyblock_core.class_ability"),
        );
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("toggle_waypoints", "key.keyboard.u")
                .label("key.skyblock_core.toggle_waypoints"),
        );
        registrar.register_key_mapping(
            mod_api::KeyRegistration::new("settings", "key.keyboard.f8")
                .label("key.skyblock_core.settings"),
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
        if let Some(config) = self.config.get().filter(|config| config.drt.fancy)
            && drt_fancy::draw(
                host,
                event.draw,
                event.screen,
                &self.economy.lock().unwrap().market,
                &config.drt,
            )
        {
            return Flow::Cancel;
        }
        let _profile = inventory_perf::Sample::start(
            inventory_perf::Pass::Pre,
            event.screen.id == "inventory",
        );
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config.get_or_init(|| load_config(host));
            self.item_browser
                .lock()
                .unwrap()
                .apply_visibility(&config.economy);
        }
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config.get_or_init(|| load_config(host));
            if config.storage_previews
                && config.storage_overlay.enabled
                && storage_viewer::Viewer::is_storage_screen(host)
            {
                let _profile = inventory_perf::Sample::start(
                    inventory_perf::Pass::Storage,
                    event.screen.id == "inventory",
                );
                let mut storage = self.storage_viewer.lock().unwrap();
                storage.configure(&config.storage_overlay);
                storage.observe(host, false, true);
                storage.render(host, event.draw, event.screen.mouse);
                return Flow::Cancel;
            }
        }
        if self.terminal_active(host) {
            let config = self.config.get_or_init(|| load_config(host));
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
            let _profile = inventory_perf::Sample::start(
                inventory_perf::Pass::Catalogue,
                event.screen.id == "inventory",
            );
            let economy = self.economy.lock().unwrap();
            self.item_browser.lock().unwrap().render(
                host,
                event.draw,
                event.screen,
                &economy.market,
                4.0,
            );
            return Flow::Cancel;
        }
        if !self.leap_menu_open(host) {
            *self.leap_view.lock().unwrap() = None;
            return Flow::Continue;
        }
        let Some(menu) = host.screen_menu() else {
            return Flow::Continue;
        };
        if *self.leap_native_menu.lock().unwrap() == Some(menu) {
            return Flow::Continue;
        }
        let size = event.draw.size();
        let config = self.config.get_or_init(|| load_config(host));
        let scale = config.leap_scale;
        let party = self.leap_party.lock().unwrap();
        let Some(targets) = party.targets(host, menu) else {
            *self.leap_view.lock().unwrap() = None;
            return Flow::Continue;
        };
        let assigned = party.menu_assignments(&targets);
        if !leap::overlay_ready(&targets, &assigned) {
            *self.leap_view.lock().unwrap() = None;
            return Flow::Continue;
        }
        let show_map = config.leap_map && !self.dungeon_splits.lock().unwrap().in_boss();
        let image = self.map_image.lock().unwrap();
        let context = self.map_context.lock().unwrap();
        let view = leap_ui::render(
            host,
            event.draw,
            menu,
            size,
            event.screen.mouse,
            scale,
            show_map,
            party.own,
            &assigned,
            &targets,
            &context,
            image.as_ref(),
        );
        let rendered = view.is_some();
        *self.leap_view.lock().unwrap() = view;
        if rendered {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if event.key != "key.keyboard.escape"
            && self
                .config
                .get()
                .is_some_and(|config| config.drt.enabled && config.drt.fancy)
            && drt_fancy::active(host)
        {
            return Flow::Cancel;
        }
        if event.screen.id == "chat"
            && chat_copy::keyboard_code(event.key).is_some_and(|code| chat_copy::copy(host, code))
        {
            return Flow::Cancel;
        }
        if event.screen.id == "chat" && chat_tabs::key(event.key, event.modifiers) {
            return Flow::Cancel;
        }
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            return if self
                .settings
                .lock()
                .unwrap()
                .key(host, event.key, event.modifiers)
            {
                Flow::Cancel
            } else {
                Flow::Continue
            };
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && self
                .config
                .get()
                .is_some_and(|config| config.storage_previews && config.storage_overlay.enabled)
            && storage_viewer::Viewer::is_storage_screen(host)
            && (vanilla_key_matches(host, "key.drop", event.key)
                || self.storage_viewer.lock().unwrap().hotbar_key(
                    host,
                    event.screen.mouse,
                    event.key,
                    event.repeat,
                ))
        {
            return Flow::Cancel;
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
                let config = self.config.get_or_init(|| load_config(host));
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
                .filter(|i| (1..=4).contains(i))
            {
                if !event.repeat && self.config.get().is_none_or(|c| c.leap_keybinds) {
                    *self.leap_pending.lock().unwrap() = host.screen_menu().and_then(|m| {
                        self.leap_intent(host, index - 1)
                            .map(|intent| (m, Some(intent)))
                    });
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
        let config = self.config.get_or_init(|| load_config(host));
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
        if event.screen.id == "chat" {
            chat_tabs::key_released(event.key);
        }
        if !self.in_skyblock.load(Ordering::Relaxed) || event.screen.id != "inventory" {
            return Flow::Continue;
        }
        let config = self.config.get_or_init(|| load_config(host));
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
        if matches!(event.screen.id, "chat" | "inventory")
            && event.button == 0
            && self
                .config
                .get()
                .is_some_and(|config| config.drt.enabled && config.drt.hud)
            && let Some(open_loot) = drt::click_hud(event.screen.mouse)
        {
            if open_loot {
                *self.pending_drt.lock().unwrap() = Some(drt_ui::Page::Loot);
            }
            return Flow::Cancel;
        }
        if event.screen.id == "inventory"
            && host.hud_mode() == mod_api::HudMode::AllVisible
            && !self.custom_terminal_active(host)
            && !self.item_browser.lock().unwrap().viewer()
            && self.config.get().is_some_and(|c| c.party_helper.roster_hud)
            && party_helper::display_click(host, event.screen, event.button)
        {
            return Flow::Cancel;
        }
        if event.screen.id == "chat" {
            chat_tabs::clear_keyboard_focus();
        }
        if event.screen.id == "chat" && chat_tabs::click(event.screen.mouse, event.button) {
            return Flow::Cancel;
        }
        if event.screen.id == "chat" && chat_copy::copy(host, event.button) {
            return Flow::Cancel;
        }
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            if self
                .settings
                .lock()
                .unwrap()
                .mouse_pressed(host, event.screen.mouse, event.button)
            {
                return Flow::Cancel;
            }
            return Flow::Cancel;
        }
        if self.custom_terminal_active(host) {
            return Flow::Continue;
        }
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config.get_or_init(|| load_config(host));
            let storage_screen = config.storage_previews
                && config.storage_overlay.enabled
                && storage_viewer::Viewer::is_storage_screen(host);
            if storage_screen {
                // ContainerMouseInputPre owns the live menu and consumes these
                // coordinates before vanilla can see the hidden slots.
                return Flow::Continue;
            }
            let browser = self.item_browser.lock().unwrap();
            let reserved = browser
                .layout
                .map(|l| [l.panel[0], 0.0, l.panel[2], l.search[1] + 24.0]);
            let allowed = !browser.viewer();
            drop(browser);
            if allowed
                && !storage_screen
                && inventory_buttons::click(
                    host,
                    event.screen,
                    event.button,
                    true,
                    reserved,
                    config.inventory_buttons,
                )
            {
                return Flow::Cancel;
            }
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
            && !storage_viewer::Viewer::is_storage_screen(host)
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
            if let Some(menu) = host.screen_menu()
                && let Some(intent) = self
                    .leap_view
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|view| view.click(menu, event.screen.mouse))
            {
                *self.leap_pending.lock().unwrap() = Some((menu, Some(intent)));
            }
        }
        Flow::Cancel
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        if self.in_skyblock.load(Ordering::Relaxed)
            && self.config.get().is_some_and(|c| {
                c.storage_previews
                    && c.storage_overlay.enabled
                    && storage_viewer::Viewer::is_storage_screen(host)
            })
        {
            return Flow::Continue;
        }
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            self.settings
                .lock()
                .unwrap()
                .mouse_dragged(event.screen.mouse);
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn render_tooltip_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::RenderTooltipPreEvent<'_>,
    ) -> Flow {
        if self.in_skyblock.load(Ordering::Relaxed)
            && self
                .config
                .get()
                .is_some_and(|c| c.storage_previews && c.storage_overlay.enabled)
            && self
                .storage_viewer
                .lock()
                .unwrap()
                .suppress_tooltip(host, host.cursor())
        {
            return Flow::Cancel;
        }
        if self.leap_active(host)
            || (self.zone.lock().unwrap().in_catacombs
                && self.config.get().is_none_or(|c| c.terminal_solvers)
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
                && self.config.get().is_some_and(|c| {
                    c.economy.enabled || c.tooltip_scroll || c.enchant_colors || c.storage_previews
                })
                && event
                    .elements
                    .iter()
                    .all(|e| matches!(e, mod_api::TooltipElement::Text(..)))
            {
                let _profile = inventory_perf::Sample::start(inventory_perf::Pass::Tooltip, true);
                let mut lines: Vec<Text> = event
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
                if self.config.get().is_some_and(|c| c.enchant_colors)
                    && let Some(stack) = event.stack
                {
                    item_tooltips::color_enchants(host, event.draw, stack, &mut lines);
                }
                let preview = if self.config.get().is_some_and(|c| c.storage_previews)
                    && let Some(stack) = event.stack
                {
                    let economy = self.economy.lock().unwrap();
                    self.storage_viewer.lock().unwrap().tooltip_for(
                        host,
                        stack,
                        host.cursor(),
                        &economy.market,
                        &mut lines,
                    )
                } else {
                    None
                };
                self.item_tooltips
                    .lock()
                    .unwrap()
                    .capture(host, lines, host.cursor(), preview);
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
        if event.screen.id == "chat" && chat_tabs::char_typed(event.c) {
            return Flow::Cancel;
        }
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            self.settings.lock().unwrap().char_typed(host, event.c);
            return Flow::Cancel;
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
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            self.settings.lock().unwrap().mouse_released(host);
            return Flow::Cancel;
        }
        if self.custom_terminal_active(host) {
            return Flow::Continue;
        }
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config.get_or_init(|| load_config(host));
            let storage_screen = config.storage_previews
                && config.storage_overlay.enabled
                && storage_viewer::Viewer::is_storage_screen(host);
            if storage_screen {
                return Flow::Continue;
            }
            let browser = self.item_browser.lock().unwrap();
            let reserved = browser
                .layout
                .map(|l| [l.panel[0], 0.0, l.panel[2], l.search[1] + 24.0]);
            let allowed = !browser.viewer();
            drop(browser);
            if allowed
                && !storage_screen
                && inventory_buttons::click(
                    host,
                    event.screen,
                    event.button,
                    false,
                    reserved,
                    config.inventory_buttons,
                )
            {
                return Flow::Cancel;
            }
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
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            self.settings.lock().unwrap().scroll(
                host,
                event.screen.mouse,
                event.scroll[1],
                event.scroll[0],
            );
            return Flow::Cancel;
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && self.config.get().is_some_and(|c| c.tooltip_scroll)
            && self.item_tooltips.lock().unwrap().scroll(
                event.screen.mouse,
                [event.scroll[0] as f32, event.scroll[1] as f32],
                event.modifiers & 1 != 0,
            )
        {
            return Flow::Cancel;
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && self
                .config
                .get()
                .is_some_and(|c| c.storage_previews && c.storage_overlay.enabled)
            && self
                .storage_viewer
                .lock()
                .unwrap()
                .scroll(host, event.screen.mouse, event.scroll[1])
        {
            return Flow::Cancel;
        }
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
        let config = self.config.get_or_init(|| load_config(host));
        party_finder_classes::color_levels(
            host,
            event.stack,
            event.lines,
            &config.party_finder_classes,
        );
        if let Some(line) = self.finder_classes.lock().unwrap().missing_line(
            host,
            event.stack,
            &config.party_finder_classes,
        ) {
            event.lines.push((Text::literal(""), u32::MAX));
            event.lines.push((line, u32::MAX));
        }
        if !config.economy.enabled {
            return;
        }
        let _profile = inventory_perf::Sample::start(
            inventory_perf::Pass::EconomyTooltip,
            inventory_perf::enabled() && host.screen_menu().is_some(),
        );
        let economy = self.economy.lock().unwrap();
        let market = &economy.market;
        if let Some(line) = chest_profit::tooltip(host, event.stack, market, &config.economy) {
            event.lines.push((line, u32::MAX));
            return;
        }
        let settings = self.item_browser.lock().unwrap().settings.clone();
        let mut inventory = self.inventory.lock().unwrap();
        event
            .lines
            .extend_from_slice(inventory.hover_prices.lines(event.stack, market, &settings));
    }

    fn screen_render_post(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenRenderPostEvent<'_>,
    ) {
        let in_inventory = event.screen.id == "inventory";
        let _profile = inventory_perf::Sample::start(inventory_perf::Pass::Post, in_inventory);
        auction_clipboard::render(event.draw);
        if self.leap_menu_open(host)
            && !self.leap_active(host)
            && let Some(menu) = host.screen_menu()
            && let Some(targets) = self.leap_party.lock().unwrap().targets(host, menu)
        {
            leap_ui::native_roles(host, event.draw, menu, &targets);
        }
        if event.screen.id == "chat" {
            chat_tabs::render(event.draw, event.screen.mouse);
            return;
        }
        // Horizon's native mod screen is intentionally empty; draw the complete
        // Stella-style UI after the screen pass, as the native screen contract
        // specifies. Drawing it in Render.Pre can be lost when the empty screen
        // is rebuilt during resize/open transitions.
        if event.screen.id == "mod" && host.mod_screen() == Some(MOD_ID) {
            let economy = self.economy.lock().unwrap();
            self.settings.lock().unwrap().render(
                host,
                event.draw,
                event.screen.mouse,
                &economy.market,
            );
            return;
        }
        if self.custom_terminal_active(host) {
            return;
        }
        let party_bottom = if in_inventory
            && host.hud_mode() == mod_api::HudMode::AllVisible
            && !self.item_browser.lock().unwrap().viewer()
        {
            let config = self.config.get_or_init(|| load_config(host));
            let bottom =
                party_helper::display_hud(event.draw, &config.party_helper, Some(event.screen));
            party_finder::helper_hud(
                event.draw,
                &config.party_finder,
                bottom,
                self.finder_classes.lock().unwrap().listings(host),
                Some(event.screen),
            )
        } else {
            4.0
        };
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config.get_or_init(|| load_config(host));
            let storage_screen = config.storage_previews
                && config.storage_overlay.enabled
                && storage_viewer::Viewer::is_storage_screen(host);
            let browser = self.item_browser.lock().unwrap();
            let reserved = browser
                .layout
                .map(|l| [l.panel[0], 0.0, l.panel[2], l.search[1] + 24.0]);
            let allowed = !browser.viewer();
            drop(browser);
            if storage_screen {
                return;
            }
            if allowed {
                inventory_buttons::render(
                    host,
                    event.draw,
                    event.screen,
                    reserved,
                    config.inventory_buttons,
                );
            }
        }
        if self.terminal_active(host) {
            return;
        }
        if self.in_skyblock.load(Ordering::Relaxed) && !self.leap_active(host) {
            let config = self.config.get_or_init(|| load_config(host));
            let economy = self.economy.lock().unwrap();
            if config.economy.enabled {
                let _profile =
                    inventory_perf::Sample::start(inventory_perf::Pass::Economy, in_inventory);
                self.chest_profit.lock().unwrap().render(
                    host,
                    event.draw,
                    event.screen,
                    &economy.market,
                    &config.economy,
                );
            }
            if config.economy.item_list_enabled() {
                let _profile =
                    inventory_perf::Sample::start(inventory_perf::Pass::Catalogue, in_inventory);
                self.item_browser.lock().unwrap().render(
                    host,
                    event.draw,
                    event.screen,
                    &economy.market,
                    party_bottom,
                );
            }
            let _profile =
                inventory_perf::Sample::start(inventory_perf::Pass::Tooltip, in_inventory);
            self.item_tooltips
                .lock()
                .unwrap()
                .render(event.draw, config.tooltip_scroll);
        }
        if !self.zone.lock().unwrap().in_catacombs
            || self.item_browser.lock().unwrap().viewer()
            || !self
                .config
                .get()
                .is_none_or(|config| config.terminal_solvers)
        {
            return;
        }
        self.terminals.lock().unwrap().close();
    }

    fn screen_render_background(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenRenderBackgroundEvent<'_>,
    ) {
        if self.in_skyblock.load(Ordering::Relaxed)
            && let Some(title) = event.screen.title
        {
            let title = clean_zone_text(&title.plain());
            loadout_highlight::draw(host, event.draw, title.trim());
            skysoft_pet::draw_active_pet(host, event.draw, title.trim());
            if self.config.get().is_some_and(|c| c.croesus_runs) {
                croesus_overlay::render_runs(host, event.draw, true);
            }
            if let Some(config) = self.config.get().filter(|c| {
                c.economy.enabled && c.economy.croesus && chest_profit::croesus_title(title.trim())
            }) {
                let economy = self.economy.lock().unwrap();
                self.chest_profit.lock().unwrap().render_highlights(
                    host,
                    event.draw,
                    &economy.market,
                    &config.economy,
                );
            }
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && self
                .config
                .get()
                .is_some_and(|c| c.party_finder_classes.enabled)
        {
            self.finder_classes.lock().unwrap().draw(host, event.draw);
        }
    }

    fn screen_render_foreground(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ScreenRenderForegroundEvent<'_>,
    ) {
        let in_inventory = event.screen.id == "inventory";
        let _profile =
            inventory_perf::Sample::start(inventory_perf::Pass::Foreground, in_inventory);
        // Foreground is after the slots, BEFORE tooltips and the dragged stack.
        // Protection/bind decorations must never cover an item's description.
        if event.screen.title.is_some_and(|title| {
            let title = clean_zone_text(&title.plain());
            drt::croesus_page(&title)
                || drt::offer_menu(&title)
                || chest_profit::reward_title(&title)
        }) {
            let config = self.config.get_or_init(|| load_config(host));
            drt_ui::chest_overlay(
                host,
                event.draw,
                event.screen,
                &self.economy.lock().unwrap().market,
                &config.drt,
            );
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && !self.terminal_active(host)
            && !self.leap_active(host)
        {
            let config = self.config.get_or_init(|| load_config(host));
            let storage_screen = config.storage_previews
                && config.storage_overlay.enabled
                && storage_viewer::Viewer::is_storage_screen(host);
            if config.auction_clipboard {
                auction_clipboard::prepare(host, &self.economy.lock().unwrap().market);
            }
            if !storage_screen {
                self.inventory.lock().unwrap().render(
                    host,
                    event.draw,
                    config.item_protection,
                    config.slot_bindings,
                );
            }
            if config.croesus_runs {
                croesus_overlay::render_runs(host, event.draw, false);
            }
            if config.storage_previews
                && !storage_screen
                && event.screen.title.is_some_and(|title| {
                    storage_pages::Page::from_title(&clean_zone_text(&title.plain())).is_some()
                })
            {
                let _profile =
                    inventory_perf::Sample::start(inventory_perf::Pass::Storage, in_inventory);
                let mut storage = self.storage_viewer.lock().unwrap();
                storage.observe(host, false, false);
            }
        }
        if self.terminal_active(host) {
            let config = self.config.get_or_init(|| load_config(host));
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

    fn screen_closing(&self, host: &dyn ClientHost, _: &mut mod_api::ScreenClosingEvent<'_>) {
        party_helper::close_display();
        {
            let mut storage = self.storage_viewer.lock().unwrap();
            if self.in_skyblock.load(Ordering::Relaxed)
                && self.config.get().is_some_and(|c| c.storage_previews)
                && storage_viewer::Viewer::is_storage_screen(host)
            {
                storage.observe(host, true, false);
            }
            storage.close_overlay();
        }
        self.settings.lock().unwrap().close(host);
        terminals::set_gui_scale(false, &terminals::Settings::default());
        self.terminals.lock().unwrap().close();
        self.item_tooltips.lock().unwrap().clear();
        self.item_browser.lock().unwrap().close();
        self.inventory.lock().unwrap().reset_input();
        *self.leap_pending.lock().unwrap() = None;
        *self.leap_view.lock().unwrap() = None;
        *self.leap_native_menu.lock().unwrap() = None;
    }

    fn gui_layer_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::GuiLayerPreEvent<'_>,
    ) -> Flow {
        if self.in_skyblock.load(Ordering::Relaxed)
            && matches!(
                event.layer,
                "minecraft:scoreboard_sidebar" | "minecraft:tab_list"
            )
        {
            let config = self.config.get_or_init(|| load_config(host));
            let rendered = match event.layer {
                "minecraft:scoreboard_sidebar" if config.custom_scoreboard => {
                    self.prism_hud.lock().unwrap().sidebar(host, event.draw)
                }
                "minecraft:tab_list"
                    if config.custom_tab
                        && host.playing()
                        && host.is_down(MOD_ID, "tab_hud_modifier")
                        && prism_hud::player_list_down() =>
                {
                    self.prism_hud.lock().unwrap().tab(host, event.draw)
                }
                _ => false,
            };
            if rendered {
                event.cancelled = true;
            }
        }
        if skysoft_hud::layer_pre(host, event.layer, event.draw) {
            event.cancelled = true;
        }
        Flow::Continue
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        if event.layer != "skyblock_core:dungeon_hud" {
            return;
        }
        let _profile = inventory_perf::Sample::start(
            inventory_perf::Pass::Hud,
            inventory_perf::enabled() && host.screen_menu().is_some(),
        );
        if host.screen_menu().is_none() {
            auction_clipboard::render(event.draw);
        }
        let config = self.config.get_or_init(|| load_config(host));
        skysoft_hud::render(host, event.draw, config.skysoft_information);
        if host.playing() {
            let bottom = party_helper::display_hud(event.draw, &config.party_helper, None);
            party_finder::helper_hud(event.draw, &config.party_finder, bottom, None, None);
        }
        mask_hud::render(host, event.draw, &config.masks);
        let in_catacombs = self.zone.lock().unwrap().in_catacombs;
        drt::hud(
            event.draw,
            &config.drt,
            self.in_skyblock.load(Ordering::Relaxed),
            in_catacombs,
            host.screen_title()
                .is_some_and(|title| title == "Inventory" || title == "Chat"),
        );
        if host.playing()
            && let Some(level) = dungeon_map_level(host)
        {
            odin_tick_timers::hud(event.draw, &config.boss_overlays.hud.ticks, level);
            if self.dungeon_splits.lock().unwrap().floor_number() == 5 {
                livid_helper::hud(event.draw, level, &config.boss_overlays.hud.livid);
            }
        }
        if !in_catacombs {
            return;
        }
        if config.room_clear_alerts && host.playing() {
            self.map_context.lock().unwrap().draw_room_alert(event.draw);
        }
        if config.puzzle_quiz
            && host.playing()
            && let Some(level) = dungeon_map_level(host)
            && let Some((index, answer)) = self.quiz.lock().unwrap().answer(level)
        {
            let label = format!("Quiz : {} {answer}", ['A', 'B', 'C'][index]);
            let x = (event.draw.size()[0] - event.draw.text_width(&label)) * 0.5;
            event
                .draw
                .text(&label, [x.max(0.0), 24.0], 0xff55ff55, true);
        }
        {
            let config = self.config.get_or_init(|| load_config(host));
            let splits = self.dungeon_splits.lock().unwrap();
            let floor = splits.floor_number();
            splits.draw_boss_hud(host, event.draw);
            drop(splits);
            blood_camp::hud(host, event.draw, &config.blood_camp, floor);
            dragons::hud(&self.dragons.lock().unwrap(), event.draw, &config.dragons);
        }
        if self
            .config
            .get()
            .is_none_or(|config| config.dungeon_minimap && config.map_style.enabled)
        {
            if let Some(image) = self.map_image.lock().unwrap().as_ref() {
                let style = self
                    .config
                    .get()
                    .map(|config| config.map_style.clone())
                    .unwrap_or_default();
                let mut draws = skyblocker_map_draws(image, &style);
                draws.pop();
                draws.extend(
                    self.map_context
                        .lock()
                        .unwrap()
                        .overlays(host, image, &style),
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
        if self.config.get().is_none_or(|config| config.run_timers) {
            let style = self
                .config
                .get()
                .map(|config| config.splits_style.clone())
                .unwrap_or_default();
            self.dungeon_splits
                .lock()
                .unwrap()
                .draw(event.draw, &style, Instant::now());
        };
        let config = self.config.get_or_init(|| load_config(host));
        dungeon_score::render(event.draw, &config.dungeon_hud);
    }

    fn entity_event_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::EntityEventReceivedEvent,
    ) {
        if event.event == 3 && self.zone.lock().unwrap().in_catacombs {
            dungeon_score::entity_death(host, event.entity);
            if let Some(config) = self.config.get() {
                self.dragons
                    .lock()
                    .unwrap()
                    .died(host, &config.dragons, event.entity.id());
            }
        }
    }

    fn client_level_load(
        &self,
        _host: &mut dyn ClientHost,
        _event: &mut mod_api::ClientLevelLoadEvent<'_>,
    ) {
        odin_tick_timers::reset();
        self.reset_puzzle_solvers();
        *self.dungeon_keys.lock().unwrap() = DungeonKeys::default();
        *self.last_door_scan.lock().unwrap() = None;
        self.dungeon_doors.lock().unwrap().clear();
        *self.fairy_entry.lock().unwrap() = None;
        *self.leap_party.lock().unwrap() = leap::Party::default();
    }

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ClientChatReceivedEvent<'_>,
    ) -> Flow {
        if event.system && !event.overlay {
            skysoft_hud::pet_chat(&event.message);
        }
        let line = clean_zone_text(&event.message.plain());
        if event.system && !event.overlay {
            command_completion::observe_friends(&event.message, &line);
            mask_hud::chat(host, &line);
            let dungeon = self.zone.lock().unwrap().in_catacombs;
            let skyblock = self.in_skyblock.load(Ordering::Relaxed);
            if skyblock || dungeon {
                let config = self.config.get_or_init(|| load_config(host));
                drt::chat(host, &line, &config.drt, dungeon);
            }
            if skyblock {
                let config = self.config.get_or_init(|| load_config(host));
                let local = client_local_name(host).unwrap_or_default();
                party_finder::chat(host, &line, &config.party_finder, &local);
                party_helper::chat(host, &event.message, &line, dungeon, &config.party_helper);
                if dungeon {
                    dungeon_score::chat(&line);
                    self.dragons
                        .lock()
                        .unwrap()
                        .chat(host, &config.dragons, &line);
                }
            }
        }
        if event.overlay {
            skysoft_hud::actionbar(&line);
        }
        if !event.overlay && self.zone.lock().unwrap().in_catacombs {
            self.devices.lock().unwrap().chat(&line);
            if self.config.get().is_none_or(|c| c.devices.arrows) {
                self.devices.lock().unwrap().completion_chat(host, &line);
            }
        }
        if self.zone.lock().unwrap().in_catacombs && !event.overlay {
            let local = client_local_name(host).unwrap_or_default();
            self.leap_party.lock().unwrap().ghost(&line, &local);
        }
        self.dungeon_splits.lock().unwrap().observe_chat(
            &line,
            event.system,
            event.overlay,
            self.zone.lock().unwrap().in_catacombs,
            Instant::now(),
        );
        if !event.overlay {
            blood_camp::chat(&line);
        }
        if event.overlay
            && let Some(room) = self.projection.lock().unwrap().as_ref()
            && let Some(position) = host
                .local_player()
                .and_then(|player| player.entity().position(host))
            && room
                .tiles
                .contains(&(dungeon_tile(position[0]), dungeon_tile(position[2])))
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
        if self
            .config
            .get()
            .is_none_or(|config| config.puzzle_three_weirdos)
            && let Some((npc, message)) = parse_npc_message(&line)
        {
            handle_weirdo_npc_message(host, self, npc, message);
        }
        if event.system
            && !event.overlay
            && self.zone.lock().unwrap().in_catacombs
            && let Some(level) = dungeon_map_level(host)
        {
            let config = self.config.get_or_init(|| load_config(host));
            if config.puzzle_quiz {
                self.quiz.lock().unwrap().observe(level, &line);
            }
            if config.draft_reminder && !self.dungeon_splits.lock().unwrap().in_boss() {
                self.draft_reminder
                    .lock()
                    .unwrap()
                    .observe(host, level, &line);
            }
        }
        let lower = line.to_ascii_lowercase();
        if self
            .config
            .get()
            .is_none_or(|config| config.dungeon_secrets && config.waypoints.auto_hide_found)
            && (count_increased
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
            *self.quiz.lock().unwrap() = QuizState::default();
            *self.leap_party.lock().unwrap() = leap::Party::default();
            {
                let mut zone = self.zone.lock().unwrap();
                zone.name = "Catacombs".to_owned();
                zone.in_catacombs = true;
            }
            *self.dungeon_keys.lock().unwrap() = DungeonKeys::default();
            *self.last_door_scan.lock().unwrap() = None;
            self.dungeon_doors.lock().unwrap().clear();
            *self.fairy_entry.lock().unwrap() = None;
            self.explored_tiles.lock().unwrap().clear();
            self.hidden_waypoints.lock().unwrap().clear();
            self.secret_entity_positions.lock().unwrap().clear();
            self.reset_puzzle_solvers();
        } else if event.system
            && !event.overlay
            && matches!(
                lower.trim(),
                "dungeon hub" | "area: dungeon hub" | "you are now in the dungeon hub!"
            )
        {
            *self.quiz.lock().unwrap() = QuizState::default();
            {
                let mut zone = self.zone.lock().unwrap();
                zone.name = "Dungeon Hub".to_owned();
                zone.in_catacombs = false;
            }
            self.reset_puzzle_solvers();
        }
        if event.overlay
            && skysoft_hud::replaces_server_stats()
            && let Some(message) = skysoft_actionbar::filter(&event.message)
        {
            // All passive observers above see the original server message.
            // An empty overlay clears stale stats instead of leaving them visible.
            *event.message = message;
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
        let config = self.config.get_or_init(|| load_config(client));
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
            && self.config.get().is_none_or(|c| c.item_protection)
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
        if let Some(config) = self.config.get()
            && drt_fancy::mouse(host, event.menu, &event.input, &config.drt)
        {
            return Flow::Cancel;
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && self
                .config
                .get()
                .is_some_and(|config| config.storage_previews && config.storage_overlay.enabled)
            && storage_viewer::Viewer::is_storage_screen(host)
        {
            let mouse = host.cursor();
            let mut storage = self.storage_viewer.lock().unwrap();
            match event.input {
                mod_api::ContainerMouseInput::Button {
                    button,
                    pressed: true,
                } => {
                    storage.click(host, mouse, button, event.modifiers);
                }
                mod_api::ContainerMouseInput::Button {
                    button,
                    pressed: false,
                } => {
                    storage.release(host, mouse, button);
                }
                mod_api::ContainerMouseInput::Drag { button, .. } => {
                    storage.drag(host, mouse, button)
                }
                _ => {}
            }
            storage.activate_pending(host);
            return Flow::Cancel;
        }
        if self.terminal_active(host) {
            let config = self.config.get_or_init(|| load_config(host));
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
        if self.spirit_leap_open(host) {
            return Flow::Continue;
        }
        if self.in_skyblock.load(Ordering::Relaxed) {
            let config = self.config.get_or_init(|| load_config(host));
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
            if config.economy.enabled
                && config.economy.croesus
                && matches!(
                    event.input,
                    mod_api::ContainerMouseInput::Button {
                        button: 0 | 1,
                        pressed: true,
                    }
                )
            {
                self.chest_profit
                    .lock()
                    .unwrap()
                    .observe_click(host, event.menu);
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

    fn container_click_sent(
        &self,
        host: &dyn ClientHost,
        event: &mut mod_api::ContainerClickSentEvent<'_>,
    ) {
        if self.in_skyblock.load(Ordering::Relaxed)
            && let Some(config) = self.config.get()
        {
            drt::click(host, event.click, &config.drt);
        }
        if self.in_skyblock.load(Ordering::Relaxed)
            && self.config.get().is_some_and(|c| c.auction_clipboard)
        {
            auction_clipboard::sent(host, event.click);
        }
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::RegisterClientCommandsEvent<'_>,
    ) {
        event.commands.extend([
            mod_api::Command::new("pv"),
            mod_api::Command::new("pv <player:word>"),
            mod_api::Command::new("drt"),
            mod_api::Command::new("drt <page:word>"),
        ]);
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let mut words = event.command.split_whitespace();
        let command = words.next();
        if command == Some("drt") {
            let page = drt_ui::Page::from_command(words.next()).filter(|_| words.next().is_none());
            if let Some(page) = page {
                *self.pending_drt.lock().unwrap() = Some(page);
            } else {
                let _ = host.chat_line(Text::literal(
                    "Usage: /drt [runs|loot|croesus|overlay|config|move]",
                ));
            }
            event.cancelled = true;
            return Flow::Cancel;
        }
        if command != Some("pv") {
            return Flow::Continue;
        }
        if !self.config.get_or_init(|| load_config(host)).profile_viewer {
            let _ = host.chat_line(Text::literal("Profile Viewer is disabled in F8."));
            event.cancelled = true;
            return Flow::Cancel;
        }
        let player = words
            .next()
            .map(str::to_owned)
            .or_else(|| client_local_name(host));
        if let Some(player) = player.filter(|name| profile_viewer::valid_name(name))
            && words.next().is_none()
        {
            *self.pending_profile.lock().unwrap() = Some(player);
        } else {
            let _ = host.chat_line(Text::literal("Usage: /pv [Minecraft username]"));
        }
        event.cancelled = true;
        Flow::Cancel
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.tick_client(host);
    }

    fn play_sound(&self, _: &dyn mod_api::LoopContext, event: &mut mod_api::PlaySoundEvent<'_>) {
        if self.in_skyblock.load(Ordering::Relaxed)
            && event.sound.as_ref().is_some_and(duplex_audio::is_follow_up)
            && self.config.get().is_some_and(|config| config.mute_duplex)
        {
            *event.sound = None;
            return;
        }
        prism_audio::tune(event, || self.zone.lock().unwrap().in_catacombs);
    }

    fn client_particle_added(
        &self,
        _context: &dyn mod_api::LoopContext,
        event: &mut ClientParticleAddedEvent<'_>,
    ) -> Flow {
        let config = self.config.get();
        let filters = config.as_ref().map(|config| &config.filters);
        let defaults = Filters::default();
        let filters = filters.unwrap_or(&defaults);
        let matches = mod_api::__private::particle_name(event.options.ty).is_some_and(|name| {
            if name == "minecraft:witch"
                && event.velocity == [0.0; 3]
                && config
                    .as_ref()
                    .is_some_and(|c| c.ability_overlays.tracks_gyro())
            {
                ability_overlays::witch_particle(event.position[1]);
            }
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
        let config = self.config.get();
        let in_catacombs = self.zone.lock().unwrap().in_catacombs;
        if event.kind == "minecraft:ender_dragon"
            && in_catacombs
            && config
                .as_ref()
                .is_some_and(|c| c.dragons.enabled && c.dragons.outline)
            && let Some(level) = dungeon_map_level(host)
            && let Some(color) = self.dragons.lock().unwrap().outline(level, event.entity_id)
        {
            *event.outline = Some(color);
            return;
        }
        if event.outline.is_none()
            && config.as_ref().is_none_or(|config| {
                !config.slayer_bosses
                    && !config.star_mobs
                    && !(in_catacombs
                        && (config.player_classes
                            || config.highlight_secret_bats
                            || config.highlight_hidden_mobs))
            })
        {
            return;
        }
        if player_outline::is_npc(event.kind, None) {
            *event.outline = None;
            return;
        }
        let entity = host.entity(event.entity_id);
        let name = entity.and_then(|e| e.name(host));
        let plain_name = name.as_deref().map(hud_parsing::borrow_clean_zone_text);
        // Clear inherited outlines as well: NPCs must not keep a team outline.
        if player_outline::is_npc(event.kind, plain_name.as_deref()) {
            *event.outline = None;
            return;
        }
        if player_outline::is_player(event.kind) {
            let enabled = config.as_ref().is_some_and(|c| c.player_classes);
            let local = host
                .local_player()
                .is_some_and(|player| player.entity().id() == event.entity_id);
            let role = if in_catacombs && enabled && !local {
                name.as_deref()
                    .and_then(|name| self.leap_party.lock().unwrap().outline_role(name))
            } else {
                None
            };
            *event.outline =
                player_outline::color(in_catacombs, enabled, local, role.map(leap::Role::name));
            return;
        }
        if let Some(config) = config {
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
                let star_mobs = config.star_mobs && (!in_catacombs || config.dungeon_star_scan);
                if let Some(color) =
                    glow_kind(event.kind, name.as_deref(), star_mobs, config.slayer_bosses)
                {
                    *event.outline = Some(color);
                }
            } else if in_catacombs {
                *event.outline = None;
            }
            if config.filters.dead
                && event.outline.is_some()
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
        self.draw_dungeon_world(host, event);
    }
}
