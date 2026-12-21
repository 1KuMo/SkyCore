//! Ice Fill and Ice Path graph solvers.

use super::*;

/// Finds a Hamiltonian path through the passable cells of an Ice Fill board.
/// The board is supplied by the caller because Horizon exposes block reads,
/// not a puzzle-specific board object. `true` means passable.
pub(super) fn ice_fill_path(
    width: usize,
    height: usize,
    passable: &[bool],
) -> Option<Vec<(usize, usize)>> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(passable.len()) {
        return None;
    }
    let start = passable.iter().position(|&open| open)?;
    let target = passable.iter().filter(|&&open| open).count();
    if target > 512 {
        return None;
    }
    let mut path = Vec::with_capacity(target);
    let mut used = vec![false; passable.len()];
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
        // The previous stable sort moved blocked cells ahead of open
        // cells. Blocked cells are ignored below, so open-cell order is
        // exactly the same without sorting at every recursive node.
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
    let mut nodes = 0;
    visit(
        start, width, height, passable, &mut used, &mut path, target, &mut nodes,
    )
    .then_some(path)
}

pub(super) fn ice_fill_path_between(
    width: usize,
    height: usize,
    passable: &[bool],
    start: (usize, usize),
    end: (usize, usize),
) -> Option<Vec<(usize, usize)>> {
    if width == 0
        || height == 0
        || width.checked_mul(height) != Some(passable.len())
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
    if target > 513 {
        return None;
    }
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
            if (next != end || path.len() + 1 == target)
                && passable[next]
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
    let start = start.1 * width + start.0;
    let end = end.1 * width + end.0;
    if start == end && target != 1 {
        return None;
    }
    visit(
        start, width, height, passable, &mut used, &mut path, target, end, &mut nodes,
    )
    .then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ice_fill_reaches_the_exit_only_after_covering_the_whole_board() {
        assert_eq!(
            ice_fill_path_between(2, 2, &[true; 4], (0, 0), (1, 0)),
            Some(vec![(0, 0), (0, 1), (1, 1), (1, 0)])
        );
        assert_eq!(
            ice_fill_path_between(2, 2, &[true; 4], (0, 0), (1, 1)),
            None
        );
        assert_eq!(
            ice_fill_path_between(1, 1, &[true], (0, 0), (0, 0)),
            Some(vec![(0, 0)])
        );
        assert_eq!(
            ice_fill_path_between(2, 2, &[true; 3], (0, 0), (1, 0)),
            None
        );
    }
}

/// Computes a sliding path. A move continues until the next cell is blocked;
/// the final cell is included in the returned path. `open` and `goal` use
/// row-major coordinates and are deliberately independent of world rotation.
pub(super) fn ice_path_solution(
    width: usize,
    height: usize,
    open: &[bool],
    start: (usize, usize),
    goal: (usize, usize),
) -> Option<Vec<(usize, usize)>> {
    if width == 0
        || height == 0
        || width.checked_mul(height) != Some(open.len())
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

pub(super) fn add_ice_fill_path(lines: &mut Vec<WorldLine>, path: &[[i32; 3]]) {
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

pub(super) fn scan_ice_fill_state(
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
