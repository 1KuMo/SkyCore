//! Client tick orchestration and bounded state refreshes.

use super::*;

impl State {
    pub(super) fn tick_client(&self, host: &mut dyn ClientHost) {
        if self.config.get().is_some_and(|c| c.storage_previews) {
            let mut storage = self.storage_viewer.lock().unwrap();
            if self.in_skyblock.load(Ordering::Relaxed) {
                storage.activate_pending(host);
            }
            storage.flush_closed(host);
        }
        inventory_buttons::tick(host);
        chat_copy::feedback(host);
        {
            let level = host.local_player().and_then(|p| p.level(host));
            if level.is_none() {
                clear_server_absorption();
            }
            let mut world = self.chat_world.lock().unwrap();
            if *world != level {
                *world = level;
                chat_compaction::clear();
                chat_tabs::clear();
            }
        }
        let (update, close) = {
            let mut settings = self.settings.lock().unwrap();
            (settings.take_update(), settings.take_close())
        };
        if let Some(value) = update {
            self.config.replace(config_from_value(&value));
        }
        if close && host.mod_screen() == Some(MOD_ID) {
            host.mod_screen_close(MOD_ID);
        }
        let profile = self.pending_profile.lock().unwrap().take();
        if let Some(player) = profile
            && host.mod_screen_open(MOD_ID)
        {
            let mut link = Text::literal(format!("Open {player}'s profile on SkyCrypt"));
            link.style.color = Some("aqua".into());
            link.style.underlined = Some(true);
            link.style.click = Some(mod_api::text::TextClick::OpenUrl(format!(
                "https://sky.shiiyu.moe/stats/{player}"
            )));
            let _ = host.chat_line(link);
            self.settings
                .lock()
                .unwrap()
                .open_profile(profile_viewer::Viewer::new(player));
        }
        let drt_page = self.pending_drt.lock().unwrap().take();
        if let Some(page) = drt_page
            && host.mod_screen_open(MOD_ID)
        {
            self.settings.lock().unwrap().open_drt(page);
        }
        {
            let config = self.config.get_or_init(|| load_config(host));
            ability_overlays::scope(
                host.local_player()
                    .and_then(|p| p.level(host))
                    .filter(|_| config.ability_overlays.tracks_gyro()),
            );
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
        terminals::set_gui_scale(
            self.terminal_active(host),
            &self.config.get_or_init(|| load_config(host)).terminals,
        );
        if self.terminal_active(host) {
            self.terminals.lock().unwrap().flush(host);
        }
        self.inventory.lock().unwrap().flush_messages(host);
        let pending = self.leap_pending.lock().unwrap().take();
        if let Some((menu, action)) = pending {
            if host.screen_menu() == Some(menu) && self.leap_menu_open(host) {
                if let Some(intent) = action {
                    self.leap_click(host, &intent);
                } else {
                    let _ = menu.close(host);
                }
            }
        }
        if !CORE_TICK_SEEN.swap(true, Ordering::Relaxed) {
            eprintln!("skyblock_core: client_tick_post active (native mod loaded)");
        }
        let config = self.config.get_or_init(|| load_config(host));
        skysoft_server_info::set_ping_enabled(
            config.skysoft_information.server_info && config.skysoft_information.ping,
        );
        HIDE_FALLING_BLOCK_MODELS.store(config.filters.falling_blocks, Ordering::Relaxed);
        let points = self
            .points
            .get_or_init(|| load_points(host, &config.waypoints.mode));
        let rooms = self
            .rooms
            .get_or_init(|| load_rooms(host, &config.core_aliases));
        let _hud_timer = PhaseTimer::start(8);
        let tab = host.client_session().client_tab_list();
        let tab_zone = hud_parsing::tab_zone_snapshot(tab.as_ref());
        let lower_tab = tab_zone.to_ascii_lowercase();
        update_hud_from_tab(&mut self.hud.lock().unwrap(), &lower_tab);
        update_dungeon_keys_from_tab(&mut self.dungeon_keys.lock().unwrap(), &lower_tab);
        drop(_hud_timer);
        let sidebar_dungeon = dungeon_map_level(host)
            .and_then(dungeon_splits::observed_floor)
            .is_some();
        let tab_zone_kind = tab_zone_kind(&lower_tab);
        let observed_zone = if sidebar_dungeon && tab_zone_kind != Some("Dungeon Hub") {
            Some("Catacombs")
        } else {
            tab_zone_kind
        };
        if let Some(kind) = observed_zone {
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
        if !in_catacombs || !config.puzzle_quiz {
            *self.quiz.lock().unwrap() = QuizState::default();
        }
        let floor = self.dungeon_splits.lock().unwrap().floor_number();
        let boss_level = if in_catacombs
            && floor != 0
            && ((config.boss_overlays.enabled
                && (config.boss_overlays.boxes
                    || config.boss_overlays.titles
                    || config.boss_overlays.tracers))
                || (floor == 5 && config.boss_overlays.hud.livid.enabled))
        {
            dungeon_map_level(host)
        } else {
            None
        };
        self.boss_candidates
            .lock()
            .unwrap()
            .refresh(host, boss_level);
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
        let skyblock =
            host.local_player().is_some() && (sidebar_skyblock || lower_tab.contains("skyblock"));
        self.in_skyblock.store(skyblock, Ordering::Relaxed);
        let hypixel = host
            .client_session()
            .client_server()
            .and_then(|server| server.address)
            .is_some_and(|address| {
                let hostname = address
                    .split(':')
                    .next()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                hostname == "hypixel.net" || hostname.ends_with(".hypixel.net")
            });
        command_completion::scope(skyblock, hypixel);
        let sidebar = if skyblock && config.custom_scoreboard {
            prism_hud::sidebar_snapshot(host)
        } else {
            None
        };
        let hud_tab = tab
            .as_ref()
            .filter(|_| skyblock && (config.custom_scoreboard || config.custom_tab));
        self.prism_hud
            .lock()
            .unwrap()
            .update(host, sidebar, hud_tab, in_catacombs);
        self.finder_classes.lock().unwrap().tick(
            host,
            skyblock,
            &config.party_finder_classes,
            config.party_finder.enabled && config.party_finder.helper_hud,
        );
        self.devices
            .lock()
            .unwrap()
            .tick(host, in_catacombs, &config.devices);
        self.devices
            .lock()
            .unwrap()
            .flush_notification(host, &config.devices);
        {
            let mut economy = self.economy.lock().unwrap();
            economy.tick(
                host,
                skyblock,
                &config.economy,
                config.auction_clipboard,
                config.storage_previews,
            );
            if skyblock && command_completion::enabled() {
                command_completion::update_market(&economy.market);
            }
            drt::tick(
                host,
                &economy.market,
                &config.drt,
                skyblock,
                hypixel,
                &tab_zone,
            );
        }
        skysoft_layout::configure(&config.skysoft_layout);
        let local_name = client_local_name(host).unwrap_or_default();
        if in_catacombs || self.spirit_leap_open(host) {
            self.leap_party
                .lock()
                .unwrap()
                .observe_tab(&local_name, tab.as_ref());
        }
        {
            let dungeon = self.zone.lock().unwrap().in_catacombs;
            let boss = self.dungeon_splits.lock().unwrap().in_boss();
            let level = host.local_player().and_then(|p| p.level(host));
            mask_hud::scope(level.filter(|_| skyblock), dungeon, boss, &config.masks);
            party_finder::scope(level.filter(|_| skyblock && config.party_finder.enabled));
            party_helper::scope(level.filter(|_| skyblock), local_name);
        }
        party_finder::tick(host, &config.party_finder);
        party_helper::tick(host, &config.party_helper);
        skysoft_hud::set_stop_heart_bobbing(config.stop_heart_bobbing && skyblock);
        skysoft_hud::tick(host, skyblock, config.skysoft_pet, tab);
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
        if !skyblock || host.screen_menu().is_none() {
            self.inventory.lock().unwrap().reset_input();
        }
        self.dungeon_splits.lock().unwrap().tick(
            host,
            in_catacombs,
            &tab_zone,
            Instant::now(),
            &config.boss_overlays.hud,
        );
        *ITEM_FRAME_SCOPE.lock().unwrap() = in_catacombs
            .then(|| dungeon_map_level(host))
            .flatten()
            .map(|level| {
                (
                    level,
                    config.room_analysis && config.puzzle_tic_tac_toe,
                    config.devices.align && self.dungeon_splits.lock().unwrap().floor_number() == 7,
                )
            });
        if in_catacombs
            && config.dragons.enabled
            && self.dungeon_splits.lock().unwrap().master_seven()
            && let Some(player) = host.local_player()
            && player
                .entity()
                .position(host)
                .is_some_and(dragons::in_arena)
            && let Some(level) = player.level(host)
        {
            self.dragons
                .lock()
                .unwrap()
                .tick(host, level, &config.dragons);
        } else {
            self.dragons.lock().unwrap().clear();
        }
        let terracotta_scope = if in_catacombs && config.boss_overlays.hud.terracottas {
            self.dungeon_splits
                .lock()
                .unwrap()
                .terracotta_floor()
                .zip(host.local_player().and_then(|p| {
                    p.entity()
                        .position(host)
                        .filter(|&pos| terracotta_timer::in_arena(pos))?;
                    p.level(host)
                }))
                .map(|(floor, level)| (level, floor))
        } else {
            None
        };
        terracotta_timer::scope(terracotta_scope);
        if dungeon_score::tick(
            host.local_player()
                .and_then(|p| p.level(host))
                .filter(|_| in_catacombs),
            &tab_zone,
            self.dungeon_splits.lock().unwrap().in_boss(),
            &config.dungeon_hud,
        ) {
            dungeon_score::play_alert(host, &config.dungeon_hud);
        }
        if in_catacombs
            && (config.dungeon_minimap
                || config.leap_map
                || config.dungeon_hud.needs_map()
                || config.room_clear_alerts)
            && due_after(&self.last_map_update, Duration::from_millis(300))
        {
            let id = dungeon_map_id(host);
            let data = received_dungeon_map(host, id)
                .filter(|snapshot| snapshot.data.colors.len() == 128 * 128);
            let image = data.and_then(|snapshot| {
                let map = snapshot.data;
                let entrance = map_style::entrance_on_map(&map.colors);
                let current = host
                    .local_player()
                    .and_then(|player| player.entity().position(host))
                    .and_then(|position| {
                        self.projection.lock().unwrap().clone().filter(|room| {
                            room.tiles
                                .contains(&(dungeon_tile(position[0]), dungeon_tile(position[2])))
                        })
                    });
                if self.map_context.lock().unwrap().observe_room_progress(
                    &map.colors,
                    entrance,
                    current.as_ref(),
                    config.room_clear_alerts,
                ) && host.playing()
                {
                    let _ = host.play_local_sound(
                        &mod_api::SoundPlay::ui("minecraft:block.note_block.pling"),
                        0,
                    );
                }
                if config.dungeon_hud.needs_map()
                    && let Some(level) = dungeon_map_level(host)
                    && let Some(entrance) = entrance
                {
                    dungeon_score::map_marks(level, map_style::score_marks(&map.colors, entrance));
                }
                if config.dungeon_minimap || config.leap_map {
                    let (display, labels) = self
                        .map_context
                        .lock()
                        .unwrap()
                        .render_pixels_and_labels(host, &map.colors, entrance, &config.map_style);
                    let runs = dungeon_map_runs(&display);
                    return Some(DungeonMapImage {
                        entrance,
                        runs,
                        markers: snapshot.markers,
                        labels,
                    });
                }
                None
            });
            *self.map_image.lock().unwrap() = image;
        }
        if in_catacombs {
            self.hud
                .lock()
                .unwrap()
                .run_started
                .get_or_insert_with(Instant::now);
            if (config.dungeon_minimap || config.leap_map || config.room_clear_alerts)
                && due_after(&self.last_party_scan, Duration::from_secs(1))
            {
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
                        *self.last_entity_scan.lock().unwrap() = None;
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
                            refresh_slime_pivot(host, level, projection, rooms, points);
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
                                if config.dungeon_secrets
                                    && config.waypoints.auto_hide_found
                                    && projection.terracotta_found
                                {
                                    let (min, max) = projection_entity_bounds(&projection);
                                    let mut previous = self.secret_entity_positions.lock().unwrap();
                                    if let Some(entities) = level.entities_in(host, min, max) {
                                        let current = entities
                                            .into_iter()
                                            .filter_map(|entity| {
                                                let category =
                                                    match entity.kind(host)?.id(host).as_str() {
                                                        "minecraft:item" => "ITEM",
                                                        "minecraft:bat" => "BAT",
                                                        _ => return None,
                                                    };
                                                Some((
                                                    entity.id(),
                                                    (entity.position(host)?, category),
                                                ))
                                            })
                                            .collect::<HashMap<_, _>>();
                                        let mut hidden = self.hidden_waypoints.lock().unwrap();
                                        for (id, (position, category)) in previous.drain() {
                                            if !current.contains_key(&id)
                                                && waypoint_in_projection(position, &projection)
                                            {
                                                hide_secret_near(
                                                    points,
                                                    &projection,
                                                    &mut hidden,
                                                    position,
                                                    category,
                                                );
                                            }
                                        }
                                        *previous = current;
                                    } else {
                                        previous.clear();
                                    }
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
                    let active_projection = self.projection.lock().unwrap().clone();
                    {
                        let mut weirdos = self.weirdos.lock().unwrap();
                        let projection = active_projection
                            .as_ref()
                            .filter(|p| p.tiles.contains(&tile));
                        if config.puzzle_three_weirdos {
                            invalidate_weirdos_scope(
                                &mut weirdos,
                                projection.map(|p| p.room.as_str()),
                                Some(tile),
                            );
                            if let Some(projection) = projection {
                                dungeon_puzzles::resolve_weirdo_clues(
                                    host,
                                    projection,
                                    &mut weirdos,
                                );
                            }
                        } else {
                            *weirdos = WeirdosState::default();
                        }
                    }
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
                        let mut ice_fill = self.ice_fill.lock().unwrap();
                        if room != Some("Ice Fill")
                            || current_scope.is_none()
                            || !config.puzzle_ice_fill
                        {
                            *ice_fill = IceSolverState::default();
                            *self.last_ice_fill_scan.lock().unwrap() = None;
                        } else if let (Some(projection), Some(scope)) = (
                            active_projection
                                .as_ref()
                                .filter(|projection| projection.room == "Ice Fill"),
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
                        if room == Some("Teleport Maze")
                            && config.puzzle_teleport_maze
                            && let Some(level) = player.level(host)
                        {
                            maze.update(
                                host,
                                level,
                                tile,
                                active_projection.as_ref().and_then(|projection| {
                                    projection.terracotta_found.then_some(projection.rotation)
                                }),
                            );
                        } else {
                            *maze = teleport_maze::Maze::default();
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
            *self.map_image.lock().unwrap() = None;
            *self.map_context.lock().unwrap() = map_style::MapHudContext::default();
            *self.last_map_update.lock().unwrap() = None;
            if !in_catacombs {
                *self.dungeon_keys.lock().unwrap() = DungeonKeys::default();
            }
            self.reset_puzzle_solvers();
            *self.hud.lock().unwrap() = HudState::default();
        }
        let keys = self.dungeon_keys.lock().unwrap().clone();
        if in_catacombs
            && !keys.blood_open
            && !self.dungeon_splits.lock().unwrap().in_boss()
            && let Some(player) = host.local_player()
            && let (Some(level), Some(position)) =
                (player.level(host), player.entity().position(host))
        {
            let tile = (dungeon_tile(position[0]), dungeon_tile(position[2]));
            if due_tile(&self.last_door_scan, tile, Duration::from_millis(250)) {
                let projection = self.projection.lock().unwrap();
                let connected = projection
                    .as_ref()
                    .filter(|room| room.tiles.contains(&tile));
                let tiles = || {
                    std::iter::once(tile).chain(connected.into_iter().flat_map(|room| {
                        room.tiles
                            .iter()
                            .copied()
                            .filter(move |&other| other != tile)
                    }))
                };
                let doors = dungeon_rooms::scan_door_tiles(host, level, tiles(), &keys);
                let fairy = if config.fairy_entrance.enabled
                    && !self
                        .explored_tiles
                        .lock()
                        .unwrap()
                        .values()
                        .any(|room| room == "Fairy")
                {
                    fairy_entry_door(host, level, tile, tiles(), rooms, &doors)
                } else {
                    None
                };
                *self.dungeon_doors.lock().unwrap() = doors;
                *self.fairy_entry.lock().unwrap() = fairy;
            }
        } else {
            *self.last_door_scan.lock().unwrap() = None;
            self.dungeon_doors.lock().unwrap().clear();
            *self.fairy_entry.lock().unwrap() = None;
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
            let config = self.config.get().expect("config initialized");
            let detection = self.room_detection.lock().unwrap().clone();
            let (active, hidden_count) = if in_catacombs {
                let hidden = self.hidden_waypoints.lock().unwrap();
                detection.projection.as_ref().map_or((0, 0), |projection| {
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
                        .fold((0, 0), |(total, masked), point| {
                            (
                                total + 1,
                                masked + usize::from(hidden.contains(&waypoint_key(point))),
                            )
                        })
                })
            } else {
                (0, 0)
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
                "[Waypoints] Room: {room} | Core: {core} | Rot: {rotation} | Points: {active} ({hidden_count} hidden) | {state} | Zone: {}",
                zone_label(&zone)
            )));
            eprintln!(
                "skyblock_core: waypoint toggle {state}; room={room}; points={active}; auto-hidden={hidden_count}"
            );
        }
        for (id, _, command) in SHORTCUTS {
            if host.consume_click(MOD_ID, id) {
                let _ = host.send_chat(command);
            }
        }
    }
}
