//! Tic-Tac-Toe map recognition and move selection.

use super::*;

pub(super) fn add_tic_tac_toe_move(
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

pub(super) fn tic_tac_toe_map_player(colors: &[u8]) -> Option<u8> {
    // Skyblocker 6.12.0 reads exactly pixel 8256: X=114, O=33.
    match colors.get(8256).copied()? {
        114 => Some(b'X'),
        33 => Some(b'O'),
        _ => None,
    }
}

pub(super) fn tic_tac_toe_state_from_frames(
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

pub(super) fn scan_tic_tac_toe_state(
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

pub(super) fn tic_tac_toe_state_from_maps(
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

pub(super) fn invalidate_tic_tac_toe_scope(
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

pub(super) fn ttt_best_moves(board: [u8; 9]) -> Vec<usize> {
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
