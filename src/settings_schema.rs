//! Existing SkyblockCore options, presented by Stella's category/subcategory UI.
use std::collections::HashMap;
#[derive(Clone, Copy)]
pub enum Kind {
    Toggle,
    TextToggle { on: &'static str, off: &'static str },
    HudEditor(&'static str),
    InventoryButtonsEditor,
    DrtPage(crate::drt_ui::Page),
    Number { min: f32, max: f32, step: f32 },
}
pub struct Item {
    pub label: &'static str,
    pub path: &'static str,
    pub kind: Kind,
}
pub struct Group {
    pub label: &'static str,
    pub main: Option<&'static str>,
    pub items: Vec<Item>,
}
pub struct Panel {
    pub label: &'static str,
    pub groups: Vec<Group>,
}
pub(super) fn search_index(panels: &[Panel]) -> HashMap<(&'static str, &'static str), String> {
    let mut index = HashMap::new();
    for group in panels.iter().flat_map(|panel| &panel.groups) {
        index.insert(
            (group.label, ""),
            format!("{} ", group.label).to_lowercase(),
        );
        for item in &group.items {
            index.insert(
                (item.label, item.path),
                format!("{} {}", item.label, item.path).to_lowercase(),
            );
        }
    }
    index
}
fn toggle(label: &'static str, path: &'static str) -> Item {
    Item {
        label,
        path,
        kind: Kind::Toggle,
    }
}
fn slider(label: &'static str, path: &'static str, min: f32, max: f32, step: f32) -> Item {
    Item {
        label,
        path,
        kind: Kind::Number { min, max, step },
    }
}
fn group(label: &'static str, main: Option<&'static str>, items: Vec<Item>) -> Group {
    Group { label, main, items }
}
pub fn panels() -> Vec<Panel> {
    let mut panels = vec![
        Panel {
            label: "Dungeons",
            groups: vec![
                group(
                    "Room Analysis",
                    Some("/dungeon_features/room_analysis"),
                    vec![],
                ),
                group(
                    "Starred Mobs",
                    Some("/dungeon_features/starred_mobs"),
                    vec![],
                ),
                group(
                    "Puzzle Solvers",
                    None,
                    vec![
                        toggle("Blaze", "/puzzle_solvers/blaze"),
                        toggle("Three Weirdos", "/puzzle_solvers/three_weirdos"),
                        toggle("Tic Tac Toe", "/puzzle_solvers/tic_tac_toe"),
                        toggle("Boulder", "/puzzle_solvers/boulder"),
                        toggle("Creeper Beams", "/puzzle_solvers/creeper_beams"),
                        toggle("Quiz", "/puzzle_solvers/quiz"),
                        toggle("Draft Reminder", "/puzzle_solvers/draft_reminder"),
                        toggle("Ice Fill", "/puzzle_solvers/ice_fill"),
                        toggle("Ice Path", "/puzzle_solvers/ice_path"),
                        toggle("Water Board", "/puzzle_solvers/water_board"),
                        toggle("Teleport Maze", "/puzzle_solvers/teleport_maze"),
                    ],
                ),
                group(
                    "Terminals",
                    Some("/dungeon_features/terminal_solvers"),
                    vec![
                        toggle("Melody", "/terminals/melody"),
                        toggle("Rubix Left Only", "/terminals/rubix_left_only"),
                        toggle("Client Prediction", "/terminals/client_prediction"),
                        slider("Normal Scale", "/terminals/normal_term_size", 1.0, 6.0, 1.0),
                        slider("Melody Scale", "/terminals/melody_scale", 1.0, 3.0, 0.1),
                        slider("Slot Gap", "/terminals/slot_gap", 0.0, 8.0, 1.0),
                        slider("Corner Radius", "/terminals/roundness", 0.0, 15.0, 1.0),
                        Item {
                            label: "Custom Terminal Interface",
                            path: "/terminals/render_type",
                            kind: Kind::TextToggle {
                                on: "CUSTOM_GUI",
                                off: "ODIN",
                            },
                        },
                        toggle("Maximize Custom Terminals", "/terminals/maximize"),
                        slider(
                            "Terminal Zoom Factor",
                            "/terminals/maximize_factor",
                            1.0,
                            3.0,
                            0.1,
                        ),
                    ],
                ),
                group(
                    "Devices",
                    None,
                    vec![
                        toggle("Simon Says", "/devices/simon_says"),
                        toggle("Arrow Align", "/devices/arrow_align"),
                        toggle("Block Completed Arrows", "/devices/block_completed_arrow"),
                        toggle("Arrows Device", "/devices/arrows_device"),
                        toggle("Completion Alert", "/devices/completion_alert"),
                    ],
                ),
                group("Class Ability", Some("/class_ability/enabled"), vec![]),
                group(
                    "Fairy Entrance",
                    Some("/dungeon_features/fairy_entrance/enabled"),
                    vec![],
                ),
                group("Alerts", Some("/dungeon_features/alerts"), vec![]),
                group(
                    "Room Clear Alerts",
                    Some("/dungeon_features/room_clear_alerts"),
                    vec![],
                ),
            ],
        },
        Panel {
            label: "HUD & Layout",
            groups: vec![
                group("Custom Scoreboard", Some("/prism_hud/scoreboard"), vec![]),
                group("Skyblocker Custom Tab", Some("/prism_hud/tab"), vec![]),
                group(
                    "SkySoft Server Info",
                    Some("/skysoft_information/server_info"),
                    vec![
                        toggle("FPS", "/skysoft_information/fps"),
                        toggle("Ping", "/skysoft_information/ping"),
                        toggle("TPS", "/skysoft_information/tps"),
                        Item {
                            label: "Move / Resize",
                            path: "/skysoft_layout/server_info",
                            kind: Kind::HudEditor("server_info"),
                        },
                    ],
                ),
                group(
                    "SkySoft Local Clock",
                    Some("/skysoft_information/clock"),
                    vec![Item {
                        label: "Move / Resize",
                        path: "/skysoft_layout/local_clock",
                        kind: Kind::HudEditor("local_clock"),
                    }],
                ),
                group(
                    "Zoom",
                    Some("/zoom/enabled"),
                    vec![slider("Factor", "/zoom/factor", 1.5, 10.0, 0.5)],
                ),
                group(
                    "Uncapped Menus",
                    Some("/performance/uncapped_menus"),
                    vec![],
                ),
                group(
                    "Dungeon Score",
                    Some("/dungeon_hud/enabled"),
                    vec![
                        toggle("Score", "/dungeon_hud/score"),
                        toggle("Crypts", "/dungeon_hud/crypts"),
                        toggle("Use Stella Formula", "/dungeon_hud/stella_formula"),
                        toggle("270 Score Alert", "/dungeon_hud/alert_270"),
                        toggle("300 Score Alert", "/dungeon_hud/alert_300"),
                        toggle("Score Alert Sound", "/dungeon_hud/alert_sound"),
                        slider("Scale", "/dungeon_hud/scale", 0.5, 4.0, 0.1),
                    ],
                ),
                group(
                    "Dungeon Splits",
                    Some("/dungeon_features/run_timers"),
                    vec![
                        toggle("Minimal", "/dungeon_splits/minimal"),
                        toggle("Draw Border", "/dungeon_splits/draw_border"),
                        toggle("Draw Title", "/dungeon_splits/draw_title"),
                        slider("Scale", "/dungeon_splits/scale", 0.5, 4.0, 0.1),
                        slider(
                            "Background Opacity",
                            "/dungeon_splits/background_opacity",
                            0.0,
                            1.0,
                            0.05,
                        ),
                    ],
                ),
                group(
                    "Blood Camp",
                    Some("/blood_camp/enabled"),
                    vec![
                        toggle("Assist", "/blood_camp/assist"),
                        toggle("Line", "/blood_camp/line"),
                        toggle("Time Left", "/blood_camp/time_left"),
                        toggle("Move Alert", "/blood_camp/move_alert"),
                        toggle("Move HUD", "/blood_camp/move_hud"),
                        toggle("Watcher Bar", "/blood_camp/watcher_bar"),
                        slider("HUD Scale", "/blood_camp/hud_scale", 0.2, 5.0, 0.1),
                        slider("Offset (ms)", "/blood_camp/offset_ms", -200.0, 200.0, 5.0),
                    ],
                ),
                group(
                    "Spirit Leap",
                    Some("/spirit_leap/enabled"),
                    vec![
                        toggle("Show Map", "/spirit_leap/show_map"),
                        toggle("Keys 1–4", "/spirit_leap/keybinds"),
                        slider("Scale", "/spirit_leap/scale", 0.5, 2.0, 0.1),
                    ],
                ),
                group("SkySoft Pet", Some("/skysoft_pet/enabled"), vec![]),
            ],
        },
        Panel {
            label: "Boss Overlays",
            groups: vec![
                group(
                    "Boss Overlays",
                    Some("/boss_overlays/enabled"),
                    vec![
                        toggle("Boxes", "/boss_overlays/boxes"),
                        toggle("Titles", "/boss_overlays/titles"),
                        toggle("Health", "/boss_overlays/health"),
                        toggle("Tracers", "/boss_overlays/tracers"),
                    ],
                ),
                group(
                    "Thorn Mob Counter",
                    Some("/boss_overlays/thorn_counter"),
                    vec![toggle("Include F4", "/boss_overlays/thorn_include_f4")],
                ),
                group(
                    "Terracotta Timer",
                    Some("/boss_overlays/terracotta_timer"),
                    vec![],
                ),
                group(
                    "Livid Helper",
                    Some("/boss_overlays/livid_helper/enabled"),
                    vec![
                        toggle("Invulnerability Timer", "/boss_overlays/livid_helper/timer"),
                        Item {
                            label: "Move / Resize",
                            path: "/boss_overlays/livid_helper",
                            kind: Kind::HudEditor("boss_overlays/livid_helper"),
                        },
                    ],
                ),
                group(
                    "Odin Tick Timers",
                    Some("/boss_overlays/odin_tick_timers/enabled"),
                    vec![
                        toggle(
                            "Display in Ticks",
                            "/boss_overlays/odin_tick_timers/display_in_ticks",
                        ),
                        toggle("Show Unit", "/boss_overlays/odin_tick_timers/show_symbol"),
                        toggle("Show Prefix", "/boss_overlays/odin_tick_timers/show_prefix"),
                    ],
                ),
                group(
                    "M7 Dragons",
                    Some("/dungeon_features/m7_dragons/enabled"),
                    vec![
                        toggle("Timer", "/dungeon_features/m7_dragons/timer"),
                        toggle("Timer Unit", "/dungeon_features/m7_dragons/timer_symbol"),
                        toggle("Boxes", "/dungeon_features/m7_dragons/boxes"),
                        toggle("Tracer", "/dungeon_features/m7_dragons/tracer"),
                        toggle("Title", "/dungeon_features/m7_dragons/title"),
                        toggle("Health", "/dungeon_features/m7_dragons/health"),
                        toggle("Dragon Outline", "/dungeon_features/m7_dragons/outline"),
                        toggle(
                            "Death Confirmation",
                            "/dungeon_features/m7_dragons/confirm_death",
                        ),
                        toggle(
                            "Spawn Message",
                            "/dungeon_features/m7_dragons/announce_spawn",
                        ),
                        toggle(
                            "Lifetime Message",
                            "/dungeon_features/m7_dragons/announce_lifetime",
                        ),
                        toggle(
                            "Ice Spray Message",
                            "/dungeon_features/m7_dragons/announce_spray",
                        ),
                        toggle("HUD", "/dungeon_features/m7_dragons/hud"),
                        slider(
                            "HUD Scale",
                            "/dungeon_features/m7_dragons/hud_scale",
                            0.2,
                            5.0,
                            0.1,
                        ),
                    ],
                ),
            ],
        },
        Panel {
            label: "Map & Waypoints",
            groups: vec![
                group(
                    "Dungeon Map",
                    Some("/dungeon_map/enabled"),
                    vec![
                        toggle("Fancy Map", "/dungeon_map/fancy"),
                        toggle("Background Blur", "/dungeon_map/background_blur"),
                        toggle("Show Minimap", "/dungeon_features/minimap"),
                        toggle("Room Labels", "/dungeon_map/show_room_labels"),
                        toggle("Hide Checkmarks", "/dungeon_map/hide_checkmarks"),
                        toggle("Outline", "/dungeon_map/show_outline"),
                        toggle("Self Head", "/dungeon_map/show_self_head"),
                        slider("Scale", "/dungeon_map/scale", 0.25, 4.0, 0.05),
                    ],
                ),
                group(
                    "Waypoints",
                    Some("/waypoints/enabled"),
                    vec![
                        toggle("Secrets", "/dungeon_features/secrets"),
                        toggle("Hide Found", "/waypoints/auto_hide_found"),
                        toggle("Through Walls", "/waypoints/through_walls"),
                        toggle("Only in Matching Zones", "/waypoints/only_in_valid_zones"),
                        slider(
                            "Render Radius",
                            "/waypoints/render_radius",
                            16.0,
                            256.0,
                            8.0,
                        ),
                    ],
                ),
            ],
        },
        Panel {
            label: "Visuals",
            groups: vec![
                group("EntityCrosshair", Some("/visuals/prism_crosshair"), vec![]),
                group("Mute Duplex Shot Sound", Some("/audio/mute_duplex"), vec![]),
                group("Lava to Water", Some("/visuals/lava_to_water"), vec![]),
                group(
                    "Etherwarp Overlay",
                    Some("/ability_overlays/etherwarp"),
                    vec![
                        toggle(
                            "Show Failed Target",
                            "/ability_overlays/etherwarp_show_fail",
                        ),
                        toggle("Through Walls", "/ability_overlays/etherwarp_through_walls"),
                    ],
                ),
                group(
                    "Gyro Wand",
                    Some("/ability_overlays/gyro"),
                    vec![
                        toggle("Show Cooldown", "/ability_overlays/gyro_cooldown"),
                        toggle("Depth Check", "/ability_overlays/gyro_depth"),
                    ],
                ),
                group(
                    "Render Filters",
                    None,
                    vec![
                        toggle(
                            "Block Break Particles",
                            "/render_filters/block_break_particles",
                        ),
                        toggle("Crop Drop Particles", "/render_filters/crop_drop_particles"),
                        toggle(
                            "Block Drop Particles",
                            "/render_filters/block_drop_particles",
                        ),
                        toggle("Explosion Particles", "/render_filters/explosion_particles"),
                        toggle("Hide Lightning", "/render_filters/lightning"),
                        toggle("Falling Blocks", "/render_filters/falling_blocks"),
                        toggle("XP Orbs", "/render_filters/xp_orbs"),
                        toggle("Fire Overlay", "/render_filters/fire_overlay"),
                        toggle("Dead Mobs", "/render_filters/dead_mobs"),
                    ],
                ),
                group(
                    "Entity Highlights",
                    None,
                    vec![
                        toggle("Secret Bats", "/dungeon_features/highlight_secret_bats"),
                        toggle("Hidden Mobs", "/dungeon_features/highlight_hidden_mobs"),
                        toggle("Slayer Bosses", "/entity_glow/slayer_bosses"),
                        toggle("Player Classes", "/entity_glow/player_class_glow"),
                    ],
                ),
                group("Detexturify", Some("/detexturify/enabled"), vec![]),
            ],
        },
        Panel {
            label: "Inventory & Economy",
            groups: vec![
                group(
                    "Item Protection",
                    Some("/inventory_features/item_protection"),
                    vec![],
                ),
                group(
                    "Slot Bindings",
                    Some("/inventory_features/slot_bindings"),
                    vec![],
                ),
                group(
                    "Bigger Heads",
                    Some("/inventory_features/head_display_size/enabled"),
                    vec![slider(
                        "Head Size (%)",
                        "/inventory_features/head_display_size/percent",
                        50.0,
                        200.0,
                        5.0,
                    )],
                ),
                group(
                    "Economy",
                    Some("/economy/enabled"),
                    vec![
                        toggle("Item List", "/economy/item_list"),
                        slider("Item List Columns", "/economy/columns", 1.0, 30.0, 1.0),
                        slider("Item List Rows (0 = Auto)", "/economy/rows", 0.0, 30.0, 1.0),
                        toggle("Chest Profit", "/economy/chest_profit"),
                        toggle("Croesus Profit", "/economy/croesus_profit"),
                        toggle("Croesus Run States", "/inventory_features/croesus_runs"),
                        toggle("Scrollable Tooltips", "/inventory_features/tooltip_scroll"),
                        toggle("Enchant Colors", "/inventory_features/enchant_colors"),
                        toggle(
                            "Ender Chest / Backpack Previews",
                            "/inventory_features/storage_previews",
                        ),
                        toggle(
                            "Auction Lowest BIN Clipboard",
                            "/inventory_features/auction_clipboard",
                        ),
                        toggle("Include Essence", "/economy/include_essence"),
                        toggle("Include Kismet", "/economy/include_kismet"),
                        toggle("NPC Sell Price", "/economy/npc_sell_price"),
                        toggle("Bazaar Sell Price", "/economy/bazaar_sell_price"),
                        toggle("Bazaar Buy Price", "/economy/bazaar_buy_price"),
                    ],
                ),
                group(
                    "Storage Overlay",
                    Some("/inventory_features/storage_overlay/enabled"),
                    vec![
                        slider(
                            "Pages Per Row",
                            "/inventory_features/storage_overlay/maxPagePerRow",
                            1.0,
                            8.0,
                            1.0,
                        ),
                        slider(
                            "Slots Per Row",
                            "/inventory_features/storage_overlay/pageWidth",
                            2.0,
                            18.0,
                            1.0,
                        ),
                        slider(
                            "Card Gap",
                            "/inventory_features/storage_overlay/cardSpacing",
                            0.0,
                            32.0,
                            1.0,
                        ),
                        slider(
                            "Slot Size",
                            "/inventory_features/storage_overlay/slotSize",
                            9.0,
                            32.0,
                            1.0,
                        ),
                        slider(
                            "Scroll Speed",
                            "/inventory_features/storage_overlay/overlayScrollSpeed",
                            1.0,
                            64.0,
                            1.0,
                        ),
                        toggle(
                            "Show Empty Slots Count",
                            "/inventory_features/storage_overlay/showEmptySlotCount",
                        ),
                    ],
                ),
            ],
        },
    ];
    for (label, elements) in [
        (
            "SkySoft Inventory",
            vec![
                ("Hotbar", "hotbar"),
                ("Armor", "armor"),
                ("Item Name", "selected_item"),
            ],
        ),
        (
            "SkySoft Resources",
            vec![
                ("Health", "health"),
                ("Mana", "mana"),
                ("Experience", "experience"),
                ("Speed", "speed"),
                ("Pet", "pet"),
                ("HP Text", "health_text"),
            ],
        ),
    ] {
        panels.push(Panel {
            label,
            groups: elements
                .into_iter()
                .map(|(label, key)| {
                    let toggle_path = match key {
                        "hotbar" => "/skysoft_layout/hotbar/enabled",
                        "armor" => "/skysoft_layout/armor/enabled",
                        "selected_item" => "/skysoft_layout/selected_item/enabled",
                        "health" => "/skysoft_layout/health/enabled",
                        "mana" => "/skysoft_layout/mana/enabled",
                        "experience" => "/skysoft_layout/experience/enabled",
                        "speed" => "/skysoft_layout/speed/enabled",
                        "pet" => "/skysoft_pet/enabled",
                        "health_text" => "/skysoft_layout/health_text/enabled",
                        _ => unreachable!(),
                    };
                    group(
                        label,
                        Some(toggle_path),
                        vec![Item {
                            label: "Move / Resize",
                            path: "/skysoft_layout",
                            kind: Kind::HudEditor(key),
                        }],
                    )
                })
                .collect(),
        });
    }
    panels.last_mut().unwrap().groups.push(group(
        "Steady Hearts",
        Some("/skysoft_hearts/stop_bobbing"),
        vec![],
    ));
    panels.last_mut().unwrap().groups.push(group(
        "SkySoft Player HUD",
        Some("/skysoft_layout/player/enabled"),
        vec![],
    ));
    panels[6].groups.push(group(
        "Inventory Buttons",
        Some("/inventory_buttons/enabled"),
        vec![Item {
            label: "Create / Edit Buttons",
            path: "/inventory_buttons",
            kind: Kind::InventoryButtonsEditor,
        }],
    ));
    panels.push(Panel {
        label: "Party & Masks",
        groups: vec![
            group(
                "Odin Mask Timers",
                Some("/mask_hud/enabled"),
                vec![
                    toggle("Local Proc Alert", "/mask_hud/alert"),
                    toggle("Dungeons Only", "/mask_hud/dungeons_only"),
                    toggle("Boss Only", "/mask_hud/boss_only"),
                    toggle("Spirit Mask", "/mask_hud/spirit"),
                    toggle("Bonzo Mask", "/mask_hud/bonzo"),
                    toggle("Phoenix Pet", "/mask_hud/phoenix"),
                    slider("Scale", "/mask_hud/scale", 0.2, 5.0, 0.1),
                    Item {
                        label: "Move / Resize",
                        path: "/mask_hud",
                        kind: Kind::HudEditor("mask_hud"),
                    },
                ],
            ),
            group(
                "Odin Party Finder",
                Some("/party_finder/enabled"),
                vec![
                    toggle("Stats Display", "/party_finder/stats_display"),
                    toggle("Manual Kick Line", "/party_finder/send_kick_line"),
                    toggle("Party Finder Helper HUD", "/party_finder/helper_hud"),
                    Item {
                        label: "Move Finder HUD",
                        path: "/skysoft_layout/party_finder_helper",
                        kind: Kind::HudEditor(crate::skysoft_layout::PARTY_FINDER),
                    },
                    slider(
                        "Default Finder Right Margin",
                        "/party_finder/helper_right",
                        0.0,
                        320.0,
                        1.0,
                    ),
                    slider(
                        "Default Finder Top Margin",
                        "/party_finder/helper_top",
                        0.0,
                        240.0,
                        1.0,
                    ),
                ],
            ),
            group(
                "SkyHanni Party Finder",
                Some("/party_finder_classes/enabled"),
                vec![
                    toggle(
                        "Colored Class Level",
                        "/party_finder_classes/colored_class_level",
                    ),
                    toggle("Mark Missing Class", "/party_finder_classes/mark_missing"),
                    toggle("Show Missing Classes", "/party_finder_classes/show_missing"),
                ],
            ),
        ],
    });
    panels.last_mut().unwrap().groups.extend([
        group(
            "SkySoft Party Display",
            Some("/party_helper/roster_hud"),
            vec![
                toggle("Show Pending Invites", "/party_helper/roster_invites"),
                toggle("Background", "/party_helper/display_background"),
                toggle("Lootshare Checkmarks", "/party_helper/display_lootshare"),
                Item {
                    label: "Move Party HUD",
                    path: "/skysoft_layout/party_display",
                    kind: Kind::HudEditor(crate::skysoft_layout::PARTY_DISPLAY),
                },
                slider(
                    "Default Right Margin",
                    "/party_helper/display_right_margin",
                    0.0,
                    320.0,
                    1.0,
                ),
                slider(
                    "Default Top Margin",
                    "/party_helper/display_top_margin",
                    0.0,
                    240.0,
                    1.0,
                ),
            ],
        ),
        group(
            "Noamm Party Helper",
            Some("/party_helper/enabled"),
            vec![
                toggle("Party Commands", "/party_helper/party_commands"),
                toggle("Leader Only", "/party_helper/leader_only"),
                toggle("Reinvite Requests", "/party_helper/reinvite"),
                toggle("Track Downtime", "/party_helper/downtime"),
            ],
        ),
        group(
            "Noamm Auto Requeue",
            Some("/party_helper/auto_requeue"),
            vec![
                toggle("Check Party", "/party_helper/check_party"),
                slider(
                    "Minimum Party Size",
                    "/party_helper/minimum_party_size",
                    1.0,
                    5.0,
                    1.0,
                ),
                slider(
                    "Delay (seconds)",
                    "/party_helper/delay_seconds",
                    1.0,
                    10.0,
                    1.0,
                ),
                toggle("Feedback", "/party_helper/feedback"),
                toggle("Use /instancerequeue", "/party_helper/instance_requeue"),
            ],
        ),
        group(
            "Party Chat Shortcuts",
            None,
            crate::party_helper::commands::OPTIONS
                .into_iter()
                .map(|(label, path, _)| toggle(label, path))
                .chain([
                    toggle(
                        "Allow Member Management Commands",
                        "/party_helper/chat_shortcuts/remote_management",
                    ),
                    toggle(
                        "Share My Coordinates (!coords)",
                        "/party_helper/chat_shortcuts/coords",
                    ),
                ])
                .collect(),
        ),
    ]);
    panels.push(Panel {
        label: "Chat & Profiles",
        groups: vec![
            group(
                "Chat",
                Some("/chat_tools/search"),
                vec![
                    slider(
                        "Session History",
                        "/chat_tools/history_limit",
                        100.0,
                        16_384.0,
                        1.0,
                    ),
                    toggle("Chat Tabs", "/chat_tools/tabs"),
                    toggle("Timestamps", "/chat_tools/timestamps"),
                    toggle("Copy Chat", "/chat_tools/copy"),
                    toggle("Compact Duplicates", "/chat_tools/compact"),
                    toggle("Chat Animations", "/chat_tools/animation"),
                ],
            ),
            group(
                "Profile Viewer (/pv)",
                Some("/profile_viewer/enabled"),
                vec![],
            ),
            group(
                "Command Autocomplete",
                Some("/chat_tools/command_completion"),
                vec![],
            ),
        ],
    });
    panels.push(Panel {
        label: "Dungeon Run Tracker",
        groups: vec![
            group(
                "DRT Window",
                None,
                vec![
                    Item {
                        label: "Overview",
                        path: "/drt/overview",
                        kind: Kind::DrtPage(crate::drt_ui::Page::Overview),
                    },
                    Item {
                        label: "Runs",
                        path: "/drt/runs",
                        kind: Kind::DrtPage(crate::drt_ui::Page::Runs),
                    },
                    Item {
                        label: "Loot",
                        path: "/drt/loot",
                        kind: Kind::DrtPage(crate::drt_ui::Page::Loot),
                    },
                    Item {
                        label: "Croesus",
                        path: "/drt/croesus_view",
                        kind: Kind::DrtPage(crate::drt_ui::Page::Croesus),
                    },
                    Item {
                        label: "Overlay",
                        path: "/drt/overlay",
                        kind: Kind::DrtPage(crate::drt_ui::Page::Overlay),
                    },
                    Item {
                        label: "Settings",
                        path: "/drt/settings",
                        kind: Kind::DrtPage(crate::drt_ui::Page::Settings),
                    },
                ],
            ),
            group(
                "Tracking",
                Some("/drt/tracking"),
                vec![
                    toggle("Enabled", "/drt/enabled"),
                    toggle("Essence Counts Toward Profit", "/drt/essence"),
                    toggle("Bazaar Sell Offer Pricing", "/drt/bazaar_order"),
                ],
            ),
            group(
                "HUD",
                Some("/drt/hud"),
                vec![
                    toggle("Always Visible", "/drt/hud_always"),
                    Item {
                        label: "Move / Resize HUD",
                        path: "/drt/hud",
                        kind: Kind::HudEditor("drt"),
                    },
                ],
            ),
            group(
                "Reward Chests",
                None,
                vec![
                    toggle("Croesus Overlay", "/drt/croesus"),
                    toggle("Fancy Menu", "/drt/fancy"),
                ],
            ),
        ],
    });
    let boss = panels
        .iter_mut()
        .find(|panel| panel.label == "Boss Overlays")
        .unwrap();
    boss.groups
        .extend(crate::odin_tick_timers::TIMERS.map(|timer| {
            let mut items = vec![Item {
                label: "Move / Resize",
                path: timer.toggle,
                kind: Kind::HudEditor(timer.layout),
            }];
            if timer.key == "goldor" {
                items.push(slider(
                    "Advance Cue (ticks)",
                    "/boss_overlays/odin_tick_timers/goldor_advance_ticks",
                    0.0,
                    59.0,
                    1.0,
                ));
            }
            group(timer.label, Some(timer.toggle), items)
        }));
    panels
}
