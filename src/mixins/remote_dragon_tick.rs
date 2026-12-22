fn tick_others(game: &mut Game<'_>, running: bool) {
    if !running {
        return;
    }
    let others: Vec<_> = game.dragon.iter().skip(1).map(|dragon| dragon.id).collect();
    for id in others {
        let lerp = game.remote.as_mut().and_then(|remote| {
            let lerp = remote
                .lerps
                .get_mut(&(id as i32))
                .filter(|lerp| lerp.steps > 0)?;
            let step = (
                lerp.target,
                lerp.rotation.map(|rotation| rotation.0),
                lerp.steps,
            );
            lerp.steps -= 1;
            if lerp.steps == 0 {
                remote.lerps.remove(&(id as i32));
            }
            Some(step)
        });
        crate::game::dragon::skycore_remote_dragons::tick(game, id, lerp);
    }
}
