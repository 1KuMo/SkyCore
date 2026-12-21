//! Water Board recognition, sequencing and status.

use super::*;

pub(super) fn water_board_color(id: &str) -> Option<u32> {
    match id {
        "minecraft:red_wool" | "minecraft:red_terracotta" => Some(0xffff3333),
        "minecraft:yellow_wool" | "minecraft:yellow_terracotta" => Some(0xffffff33),
        "minecraft:green_wool" | "minecraft:green_terracotta" => Some(0xff33ff66),
        "minecraft:blue_wool" | "minecraft:blue_terracotta" => Some(0xff3399ff),
        "minecraft:purple_wool" | "minecraft:purple_terracotta" => Some(0xffcc66ff),
        _ => None,
    }
}

pub(super) const WATER_LEVER_LOCALS: [[i32; 3]; 7] = [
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
pub(super) fn water_room_local(center_local: [i32; 3]) -> [i32; 3] {
    [center_local[0] + 15, center_local[1], center_local[2] + 15]
}

pub(super) fn water_lever_key(index: usize) -> &'static str {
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
pub(super) fn skyblocker_water_override(pattern: usize, gates: &str) -> Option<&'static str> {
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

pub(super) fn water_variant_from_switches(blocks: &HashSet<&str>) -> Option<usize> {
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

pub(super) fn scan_water_board_state(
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

pub(super) fn observe_water_click(state: &mut WaterBoardState, clicked: [i32; 3]) {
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

pub(super) fn water_pending(
    state: &WaterBoardState,
) -> impl Iterator<Item = (usize, f64, [i32; 3])> + '_ {
    let mut seen = [0usize; 7];
    state.sequence.iter().copied().filter(move |(index, _, _)| {
        let pending = seen[*index] >= state.clicks[*index];
        seen[*index] += 1;
        pending
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_recognized_sequence_records_the_start_lever() {
        let start = [0, 60, -10];
        let next = (1, 3.0, [5, 61, 0]);
        let mut state = WaterBoardState {
            status: SolverStatus::InsufficientEvidence,
            sequence: vec![(6, 0.0, start), next],
            ..WaterBoardState::default()
        };
        observe_water_click(&mut state, start);
        assert_eq!(state.clicks, [0; 7]);
        assert!(state.started_at.is_none());

        state.status = SolverStatus::Suggested;
        observe_water_click(&mut state, [50, 60, -10]);
        assert!(state.started_at.is_none());
        observe_water_click(&mut state, start);
        assert!(state.started_at.is_some());
        assert_eq!(water_pending(&state).next(), Some(next));
    }
}

pub(super) fn water_board_debug(host: &dyn ClientHost, projection: &RoomProjection) -> String {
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
