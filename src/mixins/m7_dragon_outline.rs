fn render(
    game: &Game<'_>,
    camera: glam::DVec3,
    alpha: f64,
    out: &mut Vec<Vertex>,
    additive: &mut Vec<Vertex>,
) {
    skycore_dragon_geometry::render(game, camera, alpha, out, additive);
}
