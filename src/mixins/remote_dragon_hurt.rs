fn hurt(game: &mut Game<'_>, id: i32) -> ::core::ops::ControlFlow<()> {
    let Some(dragon) = skycore_remote_dragons::additional(game, id) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    dragon.hurt_time = 10;
    ::core::ops::ControlFlow::Break(())
}
