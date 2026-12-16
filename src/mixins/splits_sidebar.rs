fn observe(game: &Game<'_>) {
    if let Some(level) = game.native_client_level() {
        if let Some(remote) = &game.remote {
            skyblock_core::observe_client_identity(level, remote.profile_name.clone());
        }
        let mut lines = Vec::new();
        if let Some(objective) = game.sidebar_objective() {
            lines.push(objective.display_text().plain());
            let board = &game.score.board;
            for entry in board.list_scores(&objective.name) {
                if entry.is_hidden() {
                    continue;
                }
                let name = match board.players_team(&entry.owner) {
                    Some(team) => team.formatted_name(entry.owner_name()),
                    None => entry.owner_name(),
                };
                lines.push(name.plain());
            }
        }
        skyblock_core::observe_dungeon_sidebar(level, &lines);
    }
}
