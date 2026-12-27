fn present(
    game: &mut Game<'_>,
    mut uploads: Uploads,
    unloaded: &[Arc<horizon_client::chunk::Chunk>],
    operation: impl FnOnce(&mut Game<'_>, Uploads, &[Arc<horizon_client::chunk::Chunk>]) -> (),
) {
    use horizon_client::mesher::{TerrainVertex, Tints};
    use skyblock_core::lava_to_water::{self, Sprites};

    // Shader packs own their material classification and opacity. Do not
    // silently fight an arbitrary shader's lava program or source-state rules.
    if !lava_to_water::enabled() || game.streaming.shader_pack {
        operation(game, uploads, unloaded);
        return;
    }
    let context = &game.pack.context;
    let tables = &context.tables;
    let sprites = Sprites {
        lava: [tables.lava_still, tables.lava_flow],
        water: [tables.water_still, tables.water_flow],
    };
    for ((cx, sy, cz), mesh) in &mut uploads {
        if mesh.packed_far
            || !mesh
                .solid
                .iter()
                .any(|v| sprites.replacement(v.layer, v.color).is_some())
        {
            continue;
        }
        let Some(center) = game.world.chunks.get(&(*cx, *cz)) else {
            continue;
        };
        let region = std::array::from_fn(|z| {
            std::array::from_fn(|x| {
                game.world
                    .chunks
                    .get(&(*cx + x as i32 - 1, *cz + z as i32 - 1))
                    .map(|chunk| chunk.as_ref())
            })
        });
        let mut tints = Tints::new(
            &region,
            &context.biomes,
            game.streaming.biome_zoom,
            game.streaming.biome_blend,
            [*cx, *cz, center.min_y() + *sy * 16],
            &[],
        )
        .with_colormaps(tables);
        let old = std::mem::take(&mut mesh.solid);
        let sources = std::mem::take(&mut mesh.solid_sources);
        let looks = std::mem::take(&mut mesh.solid_looks);
        let keep_sources = !sources.is_empty();
        let keep_looks = !looks.is_empty();
        if keep_sources {
            mesh.translucent_sources
                .resize(mesh.translucent.len() / 4, Default::default());
        }
        if keep_looks {
            mesh.translucent_looks
                .resize(mesh.translucent.len() / 4, Default::default());
        }
        for (index, vertices) in old.as_chunks::<4>().0.iter().enumerate() {
            let layers = vertices.map(|v| sprites.replacement(v.layer, v.color));
            let converted = layers.iter().all(Option::is_some);
            let source = sources.get(index).copied().unwrap_or_default();
            let look = looks.get(index).copied().unwrap_or_default();
            if converted {
                let at: [i32; 3] = std::array::from_fn(|axis| {
                    (vertices.iter().map(|v| v.pos[axis]).sum::<f32>() * 0.25)
                        .floor()
                        .clamp(0.0, 15.0) as i32
                });
                let tint = tints.water(at[0], at[1], at[2]);
                let quad: [TerrainVertex; 4] = std::array::from_fn(|i| {
                    let mut vertex = vertices[i];
                    vertex.layer = layers[i].unwrap();
                    vertex.color = lava_to_water::water_color(vertex.color, tint);
                    vertex
                });
                mesh.translucent.extend(quad);
                if keep_sources {
                    mesh.translucent_sources.push(source);
                }
                if keep_looks {
                    // Preserve direction, shade and AO for native ray/HDR paths.
                    mesh.translucent_looks.push(look.tinted(tint));
                }
            } else {
                mesh.solid.extend_from_slice(vertices);
                if keep_sources {
                    mesh.solid_sources.push(source);
                }
                if keep_looks {
                    mesh.solid_looks.push(look);
                }
            }
        }
        // Atlas animation is demand-driven: water frames must animate even
        // when there is no real water in this section.
        for layer in sprites.water {
            mesh.note_sprite_layer(layer);
        }
        mesh.finish_sprite_layers();
        // Rebuild side buckets, compact/meshlet data and bounds after moving
        // quads. Never leave packed opaque copies behind on the GPU.
        mesh.packed.clear();
        mesh.solid_tints.clear();
        mesh.sort_solid();
    }
    operation(game, uploads, unloaded);
}
