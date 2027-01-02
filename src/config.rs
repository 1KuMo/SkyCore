//! Configuration decoding and instance overrides.

use super::*;

pub(super) fn read_json(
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
    // A remote world may not expose its data pack stack to the client.
    let bundled: &[u8] = match resource_name {
        ROOMS_PATH => include_bytes!("../data/skyblock_core/rooms.json"),
        ODIN_PATH => include_bytes!("../data/skyblock_core/odin_waypoints.json"),
        ODIN_CLEAR_PATH => include_bytes!("../data/skyblock_core/odin_clear_waypoints.json"),
        "skyblock_core:stella_routes.json" => {
            include_bytes!("../data/skyblock_core/stella_routes.json")
        }
        _ => {
            eprintln!("skyblock_core: data not found: {resource_name}");
            return None;
        }
    };
    serde_json::from_slice(bundled).ok()
}

pub(super) fn bool_field(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    default: bool,
) -> bool {
    object
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(default)
}

pub(super) fn load_config(host: &dyn ClientHost) -> Config {
    skysoft_hud::load_information_config(host);
    let config = Config::default();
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
    config_from_value(&value)
}

pub(super) fn config_from_value(value: &serde_json::Value) -> Config {
    prism_crosshair::configure(
        value["visuals"]["prism_crosshair"]
            .as_bool()
            .unwrap_or(true),
    );
    lava_to_water::configure(value["visuals"]["lava_to_water"].as_bool().unwrap_or(false));
    zoom::configure(
        value["zoom"]["enabled"].as_bool().unwrap_or(true),
        value["zoom"]["factor"].as_f64().unwrap_or(4.0) as f32,
    );
    menu_fps::configure(
        value["performance"]["uncapped_menus"]
            .as_bool()
            .unwrap_or(true),
    );
    let mut config = Config::default();
    config.drt = drt::Settings::load(&value["drt"]);
    config.profile_viewer = value["profile_viewer"]["enabled"].as_bool().unwrap_or(true);
    command_completion::configure(
        value["chat_tools"]["command_completion"]
            .as_bool()
            .unwrap_or(true),
        config.profile_viewer,
    );
    skysoft_hud::configure_chat_tools(&value["chat_tools"]);
    config.croesus_runs = value["inventory_features"]["croesus_runs"]
        .as_bool()
        .unwrap_or(true);
    head_display_size::configure(&value["inventory_features"]["head_display_size"]);
    config.tooltip_scroll = value["inventory_features"]["tooltip_scroll"]
        .as_bool()
        .unwrap_or(true);
    config.enchant_colors = value["inventory_features"]["enchant_colors"]
        .as_bool()
        .unwrap_or(true);
    config.storage_previews = value["inventory_features"]["storage_previews"]
        .as_bool()
        .unwrap_or(true);
    config.storage_overlay =
        storage_viewer::Settings::from_json(&value["inventory_features"]["storage_overlay"]);
    config.auction_clipboard = value["inventory_features"]["auction_clipboard"]
        .as_bool()
        .unwrap_or(true);
    config.skysoft_pet = value["skysoft_pet"]["enabled"]
        .as_bool()
        .unwrap_or_else(skysoft_hud::imported_pet_enabled);
    config.skysoft_information = skysoft_server_info::Settings::load(
        &value["skysoft_information"],
        skysoft_hud::information_config(),
    );
    config.skysoft_layout = value["skysoft_layout"].clone();
    config.custom_scoreboard = value["prism_hud"]["scoreboard"].as_bool().unwrap_or(true);
    config.custom_tab = value["prism_hud"]["tab"].as_bool().unwrap_or(true);
    config.mute_duplex = value["audio"]["mute_duplex"].as_bool().unwrap_or(true);
    config.masks = mask_hud::Settings::load(&value["mask_hud"]);
    config.inventory_buttons = value["inventory_buttons"]["enabled"]
        .as_bool()
        .unwrap_or(true);
    config.party_finder = party_finder::Settings::load(&value["party_finder"]);
    config.party_finder_classes =
        party_finder_classes::Settings::load(&value["party_finder_classes"]);
    config.party_helper = party_helper::Settings::load(&value["party_helper"]);
    config.ability_overlays = ability_overlays::Settings::load(&value["ability_overlays"]);
    config.stop_heart_bobbing = value["skysoft_hearts"]["stop_bobbing"]
        .as_bool()
        .unwrap_or(true);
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
        config.leap_map = bool_field(o, "show_map", true);
        config.leap_keybinds = bool_field(o, "keybinds", true);
        config.leap_scale = o
            .get("scale")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(1.2)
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
        config.map_style.enabled = bool_field(o, "enabled", true);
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
        config.map_style.background_blur = bool_field(o, "background_blur", false);
        config.map_style.show_self_head = bool_field(o, "show_self_head", true);
        config.map_style.show_room_labels = bool_field(o, "show_room_labels", true);
        config.map_style.hide_checkmarks = bool_field(o, "hide_checkmarks", true);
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
        config.room_clear_alerts = bool_field(o, "room_clear_alerts", true);
        config.dungeon_star_scan = bool_field(o, "starred_mobs", true);
        config.dungeon_secrets = bool_field(o, "secrets", true);
        config.highlight_secret_bats = bool_field(o, "highlight_secret_bats", true);
        config.highlight_hidden_mobs = bool_field(o, "highlight_hidden_mobs", true);
        config.dungeon_minimap = bool_field(o, "minimap", true);
        config.dragons =
            dragons::Settings::load(o.get("m7_dragons").unwrap_or(&serde_json::Value::Null));
        if let Some(fairy) = o
            .get("fairy_entrance")
            .and_then(serde_json::Value::as_object)
        {
            config.fairy_entrance.enabled = bool_field(fairy, "enabled", true);
            config.fairy_entrance.color = fairy
                .get("color")
                .and_then(serde_json::Value::as_str)
                .and_then(|value| {
                    u32::from_str_radix(
                        value
                            .trim()
                            .strip_prefix("0x")
                            .or_else(|| value.trim().strip_prefix('#'))
                            .unwrap_or(value.trim()),
                        16,
                    )
                    .ok()
                })
                .unwrap_or(0xffff1493);
        }
    }
    config.dungeon_hud = dungeon_score::Settings::load(value);
    config.boss_overlays = boss_overlays::Settings::load(
        value
            .get("boss_overlays")
            .unwrap_or(&serde_json::Value::Null),
    );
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
        config.draft_reminder = bool_field(o, "draft_reminder", true);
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
    HIDE_LIGHTNING.store(config.filters.lightning, Ordering::Relaxed);
    config
}
