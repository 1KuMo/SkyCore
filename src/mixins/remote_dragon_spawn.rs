fn spawn(
    game: &mut Game<'_>,
    id: i32,
    position: [f64; 3],
    yaw: f32,
) -> ::core::ops::ControlFlow<()> {
    if game.dragon.is_none() {
        return ::core::ops::ControlFlow::Continue(());
    }
    skycore_remote_dragons::spawn(game, id, position, yaw);
    ::core::ops::ControlFlow::Break(())
}
