# Architecture

SkyCore is a client-side Rust mod for Minecraft 26.4.1 and Horizon `050b304`.
[`INSTALL.md`](INSTALL.md) covers setup, [`PORT_MAP.md`](PORT_MAP.md) records
feature behavior and provenance, and [`OPTIMIZATION_TRACKER.md`](OPTIMIZATION_TRACKER.md)
records the current validation and native build.

| Area | Source and responsibility |
|---|---|
| Horizon entry point | `src/lib.rs` owns shared state and the root `#[mod_api::horizon_mod] impl Hooks for State`; Horizon discovers the generated `hooks()` there. |
| Config and tick | `src/config.rs` loads defaults and overrides; `src/client_tick.rs` updates scoped observations, runs feature logic and prepares render state. |
| Dungeon geometry | `src/dungeon_rooms.rs` recognizes rooms, projects local coordinates, finds doors and selects waypoints. `src/dungeon_render.rs` submits world overlays; `src/dungeon_debug.rs` is the diagnostic path. |
| Map and native observations | `src/map_style.rs` handles minimap styling, calibration and roster. `src/mixins/` holds native bridges, including map snapshots, sidebar data and the Tic-Tac-Toe board. |
| Puzzles | `src/dungeon_puzzles.rs` covers Blaze, Three Weirdos, Boulder, Beams, Quiz and Teleport Maze. `src/puzzle_tic_tac_toe.rs`, `src/puzzle_ice_fill.rs` and `src/puzzle_water_board.rs` handle their respective boards. `src/odin_clay_tests.rs` covers room geometry and solver integration. |
| Dungeon overlays | `src/boss_overlays.rs`, `src/blood_camp.rs` and `src/dragons.rs` own their overlays. `src/boss_hud.rs` reads the Thorn arena ring and Sadan's interest bar at tick time, reusing phase signals from `src/dungeon_splits.rs`. `src/devices.rs` handles Simon, Arrow Align and the Arrows Device; `src/terminals.rs` uses the same custom grid for drawing and hit-testing at any zoom. |
| HUD | `src/hud_parsing.rs` parses tab and chat for zone, keys and HUD. `src/dungeon_score.rs` caches parsed tab/sidebar inputs while continuing to evaluate live score and clock; `src/dungeon_splits.rs` tracks phase timings. `src/mask_hud.rs` and `src/skysoft_*.rs` handle additional overlays. |
| Leap | `src/leap.rs` interprets roster and menu targets, `src/leap_slots.rs` assigns roles, and `src/leap_ui.rs` presents the control surface. Manual actions revalidate the current menu. |
| Item List | `src/item_browser.rs` caches static catalogue, search and tooltip data; `src/economy.rs` owns market data and prices, `src/chest_profit.rs` the separate chest overlay. The Item List has its own toggle under the Economy master switch. |
| Profile viewer and storage | `src/profile_viewer.rs` resolves public profiles off the render thread; `src/profile_viewer/` contains the specialized NEU panels. `src/storage_viewer.rs` separates live server slots from last-seen previews. Both reuse the enchantment renderer in `src/item_tooltips.rs`. |
| Chat and party | `src/chat_tabs.rs` routes visible channels; `src/mixins/chat_search.rs` exposes Horizon's native search. `src/party_helper.rs` validates the server roster and rechecks permissions before dispatching manual HUD commands. |
| Settings | `src/settings_schema.rs` defines the options and search index; `src/settings_ui.rs` owns F8 state and hit targets; `src/settings_paint.rs` emits drawing commands. |

Tick caches are scoped to their input or world. Renderers keep using fresh
positions, timers and prices where they matter. Puzzle observations can be
`InsufficientEvidence`; missing or ambiguous observations do not produce a
guess. `cargo test` covers Rust logic, while the official `native-build`
also compiles the native bridges against Horizon. Live graphical validation
is a separate step.
