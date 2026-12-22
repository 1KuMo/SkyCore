fn data(game: &mut Game<'_>, id: i32, values: &[(u8, i32, Value)]) -> ::core::ops::ControlFlow<()> {
    let Some(dragon) = skycore_remote_dragons::additional(game, id) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    for (index, _, value) in values {
        match (index, value) {
            (4, Value::Bool(silent)) => dragon.silent = *silent,
            (9, Value::Float(health)) => dragon.health = *health,
            (16, Value::Int(phase)) => dragon.set_phase(Phase::from_id(*phase)),
            (15, Value::Byte(flags)) => dragon.no_ai = flags & 1 != 0,
            _ => {}
        }
    }
    ::core::ops::ControlFlow::Break(())
}
