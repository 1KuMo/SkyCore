fn query_multiple(
    game: &Game<'_>,
    bounds: Aabb,
    parts: bool,
    ids: &mut Vec<u32>,
) -> ::core::ops::ControlFlow<()> {
    if game.dragon.iter().len() <= 1 {
        return ::core::ops::ControlFlow::Continue(());
    }
    if parts {
        for id in game.dragon.parts_table().iter() {
            if game.dragon.iter().any(|dragon| {
                let offset = id.saturating_sub(dragon.id);
                dragon.id != 0
                    && (1..=8).contains(&offset)
                    && bounds.intersects(dragon.part_geometry((offset - 1) as usize).1)
            }) {
                ids.push(id);
            }
        }
    } else {
        for dragon in game.dragon.iter().filter(|dragon| dragon.id != 0) {
            let p = dragon.position;
            let body = Aabb::new(
                Vec3::new(p.x - 8.0, p.y, p.z - 8.0),
                Vec3::new(p.x + 8.0, p.y + 8.0, p.z + 8.0),
            );
            if bounds.intersects(body) {
                ids.push(dragon.id);
            }
        }
    }
    ::core::ops::ControlFlow::Break(())
}
