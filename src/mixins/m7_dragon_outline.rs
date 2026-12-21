fn outline(game: &Game<'_>, out: &Vec<Vertex>) {
    if !skyblock_core::observing_m7_dragons() {
        return;
    }
    let Some(dragon) = game.dragon.as_ref() else {
        return;
    };
    if let Some(color) = game.entity_outline(dragon.id, "minecraft:ender_dragon", None)
        && let Some(vertices) = out.get(skyblock_core::m7_dragon_outline_start()..)
    {
        game.mark_outline(vertices, color);
    }
}
