fn move_additional(
    game: &mut Game<'_>,
    id: i32,
    path: &Option<Path>,
    rotation: Option<(f32, f32)>,
) -> ::core::ops::ControlFlow<()> {
    if game
        .dragon
        .as_ref()
        .is_none_or(|first| first.id == id as u32)
        || game.dragon.get(id as u32).is_none()
    {
        return ::core::ops::ControlFlow::Continue(());
    }
    let Some(remote) = game.remote.as_mut() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(tracked) = remote.entities.get_mut(&id) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    if let Some(path) = path {
        tracked.position = path.end();
    }
    let rotation = rotation.or_else(|| remote.lerps.get(&id).and_then(|lerp| lerp.rotation));
    remote.lerps.insert(
        id,
        Lerp {
            target: tracked.position,
            rotation,
            steps: 3,
        },
    );
    ::core::ops::ControlFlow::Break(())
}
