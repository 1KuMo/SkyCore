fn refresh(game: &mut Game<'_>) {
    use std::cell::Cell;
    ::std::thread_local! {
        static APPLIED: Cell<Option<(usize, u64)>> = const { Cell::new(None) };
    }
    if game.title.is_some() {
        return;
    }
    let next = (
        game as *const Game<'_> as usize,
        skyblock_core::lava_to_water::revision(),
    );
    let rebuild = APPLIED.with(|applied| {
        let previous = applied.replace(Some(next));
        previous.is_some_and(|old| old.0 == next.0 && old.1 != next.1)
    });
    if rebuild {
        // Same renderer-only invalidation as F3+A, once per option transition.
        // This drops pending uploads and remeshes loaded sections without edits.
        game.all_sections_changed();
    }
}
