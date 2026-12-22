//! Dungeon puzzle observations, solvers and overlays.

use super::*;

// Odin BlazeSolver.getBlaze uses
// `^\[Lv+\d+] \ue07c Blaze [\d,]+/([\d,]+)\u2764$`: the health used for
// ordering is the maximum HP after '/', not the current HP before it.
fn blaze_decimal_group(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || character == ',')
}

pub(super) fn blaze_max_health(name: &str) -> Option<u32> {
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
pub(super) fn sort_blazes<T>(room: &str, blazes: &mut [(u32, T)]) {
    if room == "Lower Blaze" {
        blazes.sort_by(|a, b| b.0.cmp(&a.0));
    } else {
        blazes.sort_by(|a, b| a.0.cmp(&b.0));
    }
}

pub(super) fn blaze_stands(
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
pub(super) enum WeirdoClue {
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
pub(super) fn parse_npc_message(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim().strip_prefix("[NPC] ")?;
    let (npc, message) = rest.split_once(": ")?;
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

pub(super) fn classify_weirdo_message(message: &str) -> WeirdoClue {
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
pub(super) fn weirdo_chest_position(npc_position: [f64; 3], rotation: u8) -> Option<[i32; 3]> {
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

pub(super) fn projection_scope(projection: &RoomProjection) -> Option<(i32, i32)> {
    projection.tiles.iter().min().copied()
}

pub(super) fn invalidate_weirdos_scope(
    state: &mut WeirdosState,
    room: Option<&str>,
    scope: Option<(i32, i32)>,
) {
    if room.is_some_and(|room| room != "Three Weirdos") || scope.is_none() {
        *state = WeirdosState::default();
    } else if state.scope.is_some() && state.scope != scope {
        *state = WeirdosState::default();
    }
}

pub(super) fn record_weirdo_clue(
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

pub(super) fn handle_weirdo_npc_message(
    host: &dyn ClientHost,
    state: &State,
    npc: &str,
    message: &str,
) {
    let clue = classify_weirdo_message(message);
    if clue == WeirdoClue::Irrelevant {
        return;
    }
    if !state.zone.lock().unwrap().in_catacombs {
        return;
    }
    let Some(player_tile) = host
        .local_player()
        .and_then(|player| player.entity().position(host))
        .map(|position| (dungeon_tile(position[0]), dungeon_tile(position[2])))
    else {
        return;
    };
    let projection = state.projection.lock().unwrap().clone();
    if let Some(projection) = &projection
        && projection.tiles.contains(&player_tile)
        && projection.room != "Three Weirdos"
    {
        return;
    }
    let mut weirdos = state.weirdos.lock().unwrap();
    record_weirdo_clue(&mut weirdos, player_tile, None, clue);
    if weirdos.pending.len() < 12 {
        weirdos.pending.insert(npc.to_ascii_lowercase(), clue);
        weirdos.retry_at = None;
    }
}

pub(super) fn resolve_weirdo_clues(
    host: &dyn ClientHost,
    projection: &RoomProjection,
    state: &mut WeirdosState,
) {
    let Some(scope) = projection_scope(projection) else {
        return;
    };
    if projection.room != "Three Weirdos"
        || state.scope != Some(scope)
        || state.pending.is_empty()
        || state.retry_at.is_some_and(|next| Instant::now() < next)
    {
        return;
    }
    state.retry_at = Some(Instant::now() + Duration::from_millis(250));
    let Some(level) = host.level("minecraft:overworld") else {
        return;
    };
    let (min, max) = projection_entity_bounds(projection);
    let entities: Vec<_> = level
        .entities_in(host, min, max)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|entity| {
            if entity.kind(host)?.id(host) != "minecraft:armor_stand" {
                return None;
            }
            let position = entity.position(host)?;
            let name = clean_zone_text(&entity.name(host)?)
                .trim()
                .to_ascii_lowercase();
            (state.pending.contains_key(&name) && entity_in_projection(position, projection))
                .then_some((name, position))
        })
        .collect();
    let mut resolved = Vec::new();
    for (name, &clue) in &state.pending {
        let rotations = if projection.terracotta_found {
            std::slice::from_ref(&projection.rotation)
        } else {
            &[0, 1, 2, 3]
        };
        let chests: HashSet<_> = entities
            .iter()
            .filter(|(npc, _)| npc == name)
            .flat_map(|(_, position)| {
                rotations
                    .iter()
                    .filter_map(|&rotation| weirdo_chest_position(*position, rotation))
            })
            .filter(|&chest| {
                entity_in_projection(
                    chest.map(|coordinate| f64::from(coordinate) + 0.5),
                    projection,
                ) && level
                    .block(host, chest)
                    .and_then(mod_api::__private::block_key_id)
                    .is_some_and(|id| matches!(id, "minecraft:chest" | "minecraft:trapped_chest"))
            })
            .collect();
        if chests.len() == 1 {
            resolved.push((name.clone(), *chests.iter().next().unwrap(), clue));
        }
    }
    for (name, chest, clue) in resolved {
        state.pending.remove(&name);
        record_weirdo_clue(state, scope, Some(chest), clue);
    }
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

pub(super) fn project_room_block(projection: &RoomProjection, local: [i32; 3]) -> [i32; 3] {
    let (x, z) = project_room_coords(local[0] as f64, local[2] as f64, projection);
    [x.round() as i32, local[1], z.round() as i32]
}

// Odin BoulderSolver: z descends 24..=9 by -3 (outer) and x descends
// 24..=6 by -3 (inner), reading (x, 66, z) and emitting 42 bits.
pub(super) fn boulder_grid_key(
    mut block_at: impl FnMut(i32, i32) -> Option<String>,
) -> Option<String> {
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

pub(super) fn boulder_steps_for_grid(
    grid: &str,
    projection: &RoomProjection,
) -> Option<Vec<BoulderStep>> {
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

pub(super) fn scan_boulder_state(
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

pub(super) fn consume_boulder_click(state: &mut BoulderState, clicked: [i32; 3]) {
    if state.status != SolverStatus::Suggested {
        return;
    }
    if let Some(index) = state.steps.iter().position(|step| step.click == clicked) {
        state.steps.remove(index);
    }
}

pub(super) fn invalidate_boulder_scope(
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

pub(super) fn beam_color(index: usize) -> u32 {
    BEAMS_COLORS[index % BEAMS_COLORS.len()]
}

pub(super) fn beam_pairs(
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

pub(super) fn scan_beams_state(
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

pub(super) fn invalidate_beams_scope(
    state: &mut BeamsState,
    room: Option<&str>,
    scope: Option<(i32, i32)>,
) {
    if room != Some("Creeper Beams") || scope.is_none() {
        *state = BeamsState::default();
    } else if state.scope.is_some() && state.scope != scope {
        *state = BeamsState::default();
    }
}

pub(super) fn boulder_render_step(state: &BoulderState) -> Option<BoulderStep> {
    (state.status == SolverStatus::Suggested)
        .then(|| state.steps.first().copied())
        .flatten()
}

pub(super) fn beams_render_pairs(state: &BeamsState) -> Option<&[BeamPair]> {
    (state.status == SolverStatus::Suggested && !state.chest_found).then(|| state.pairs.as_slice())
}

pub(super) fn parse_quiz_question(line: &str) -> Option<(String, [String; 3])> {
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

pub(super) fn quiz_answer(question: &str) -> Option<&'static str> {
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

pub(super) fn quiz_solution_answers(question: &str) -> Vec<String> {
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

pub(super) fn quiz_choice_marker(name: &str) -> Option<(usize, &str)> {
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

pub(super) fn quiz_choice_positions(projection: &RoomProjection) -> Option<[[i32; 3]; 3]> {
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

pub(super) fn update_quiz_from_chat(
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

pub(super) fn scan_quiz_state(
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

pub(super) fn scan_teleport_pads(
    host: &dyn ClientHost,
    projection: &RoomProjection,
) -> Vec<[i32; 3]> {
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

pub(super) fn record_teleport_jump(
    state: &mut TeleportMazeState,
    previous: [f64; 3],
    current: [f64; 3],
) {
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
