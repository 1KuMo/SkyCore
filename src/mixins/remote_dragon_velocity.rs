fn apply_velocity(
    game: &mut Game<'_>,
    id: i32,
    velocity: [f64; 3],
) -> ::core::ops::ControlFlow<()> {
    let Some(dragon) = skycore_remote_dragons::additional(game, id) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    dragon.velocity = Vec3::new(velocity[0], velocity[1], velocity[2]);
    ::core::ops::ControlFlow::Break(())
}
