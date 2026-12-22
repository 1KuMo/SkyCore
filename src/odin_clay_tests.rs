use super::hud_parsing::dungeon_score_from_parts;

use super::dungeon_puzzles::{
    WeirdoClue, beam_color, beam_pairs, blaze_max_health, boulder_grid_key, boulder_steps_for_grid,
    classify_weirdo_message, quiz_answer, quiz_choice_marker, quiz_choice_positions,
    quiz_solution_answers, record_weirdo_clue, sort_blazes, weirdo_chest_position,
};
use super::dungeon_rooms::{
    apply_core_aliases, chest_pivot_from_blocks, door_passable, java_hash, room_signature_hash,
    room_tile_matches,
};
use super::puzzle_ice_fill::{ice_fill_path, ice_fill_path_between, ice_path_solution};
use super::puzzle_tic_tac_toe::{
    tic_tac_toe_map_player, tic_tac_toe_state_from_frames, tic_tac_toe_state_from_maps,
    ttt_best_moves,
};
use super::puzzle_water_board::{
    WATER_LEVER_LOCALS, skyblocker_water_override, water_variant_from_switches,
};

#[test]
fn slime_loaded_chest_replay_selects_sw_instead_of_the_opposite_blue_corner() {
    use super::*;
    let room = RoomInfo {
        name: "Slime".into(),
        cores: vec![878407749],
        shape: "1x3".into(),
        width: 32,
        height: 96,
    };
    let tiles = HashSet::from([(5, 3), (5, 4), (5, 5)]);
    let chest = Point {
        x: 65,
        y: 87,
        z: 16,
        category: "CHEST".into(),
        color: 0,
        source: PointSource::Odin,
        room: "Slime".into(),
        aabb: None,
    };
    let points = [chest];
    let selected = chest_pivot_from_blocks(&room, &tiles, &points, |at| Some(at == [-24, 87, -75]));
    assert_eq!(selected, Some((3, -40, -104, 32, 96)));
    assert_eq!(relative_to_actual(74., 15., 3, -40, -10), (-25., -84.));
    // A tie or unreadable winner is not permission to invent a facing.
    assert_eq!(
        chest_pivot_from_blocks(&room, &tiles, &points, |at| Some(
            at == [-24, 87, -75] || at == [-26, 87, -39]
        )),
        None
    );
    assert_eq!(
        chest_pivot_from_blocks(&room, &tiles, &points, |at| if at == [-24, 87, -75] {
            None
        } else {
            Some(false)
        }),
        None
    );
}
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
        starred_mob_match(stand, &[(42, [0.0, 70.0, 0.0])]).1,
        Some(42)
    );
    assert_eq!(
        starred_mob_match(stand, &[(42, [0.0, 70.0, 0.0]), (43, [0.1, 70.0, 0.0])]).1,
        None
    );
    assert_eq!(
        starred_mob_match([7.0, 72.0, 0.0], &[(42, [0.0, 70.0, 0.0])]).1,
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
    update_dungeon_keys_from_tab(&mut keys, "keys: wither");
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
    update_dungeon_keys_from_tab(&mut keys, "keys: wither");
    assert!(!keys.wither, "stale tab must not resurrect a used key");
    update_dungeon_keys_from_tab(&mut keys, "keys: none");
    update_dungeon_keys_from_tab(&mut keys, "keys: wither");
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
        serde_json::from_str(include_str!("../data/skyblock_core/odin_waypoints.json")).unwrap();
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
        ..Default::default()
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
        ..Default::default()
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
        ..Default::default()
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
    assert_eq!(
        hud.splits.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        vec!["Blood", "Boss", "Maxor"]
    );
    update_hud_from_line(&mut hud, "[BOSS] Maxor: There you are!");
    assert_eq!(hud.splits.len(), 3);
    update_hud_from_tab(&mut hud, "dungeon score: 269\n");
    assert_eq!(hud.announced_score, 0);
    update_hud_from_tab(&mut hud, "dungeon score: 270\n");
    assert_eq!(hud.announced_score, 270);
    update_hud_from_tab(&mut hud, "dungeon score: 300\n");
    assert_eq!(hud.announced_score, 300);
    update_hud_from_tab(&mut hud, "floor 7    dungeon score: 286    secrets: 9");
    assert_eq!(hud.score.as_deref(), Some("286"));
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
        maps[0].1 = Some(33);
        maps.push(maps[0]);
        let duplicate = tic_tac_toe_state_from_maps((4, 4), &projection, &maps);
        assert_eq!(duplicate.status, SolverStatus::InsufficientEvidence);
        assert!(duplicate.best_moves.is_empty());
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
    assert!(lines.iter().all(|l| {
        [l.from, l.to].iter().all(|p| {
            (-50.0..=-49.0).contains(&p[0])
                && (72.0..=73.0).contains(&p[1])
                && (-57.0..=-56.0).contains(&p[2])
        })
    }));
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
        tab_zone_kind("area: dungeon hub\nparty: catacombs f7\n"),
        Some("Dungeon Hub")
    );
    assert_eq!(
        tab_zone_kind("area: the catacombs\nsecrets found: 5\n"),
        Some("Catacombs")
    );
    assert_eq!(tab_zone_kind("the catacombs (f7)\n"), Some("Catacombs"));
    assert_eq!(
        tab_zone_kind("area: hub\ncatacombs party\n"),
        Some("Hors-Donjon")
    );
    assert_eq!(tab_zone_kind("area: private island\n"), Some("Hors-Donjon"));
    assert_eq!(tab_zone_kind("catacombs party\n"), None);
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
    assert_eq!(water_pending(&state).count(), 3);
    state.clicks[6] = 1;
    state.clicks[1] = 1;
    assert_eq!(
        water_pending(&state).collect::<Vec<_>>(),
        vec![(1, 7.0, [1, 61, 1])]
    );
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

    let mut clipped = vec![0; 128 * 128];
    apply_client_map_patch(&mut clipped, [-1, 0, 3, 2], &[1, 2, 3, 4, 5]);
    assert_eq!(&clipped[..3], &[2, 3, 0]);
    assert_eq!(&clipped[128..131], &[5, 0, 0]);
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
