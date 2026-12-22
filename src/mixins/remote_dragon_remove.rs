fn remove(game: &mut Game<'_>, id: i32) -> ::core::ops::ControlFlow<()> {
    if skycore_remote_dragons::remove(game, id as u32) {
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
