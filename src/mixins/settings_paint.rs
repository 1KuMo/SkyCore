fn paint_settings(game: &mut Game<'_>, batch: &mut HudBatch) {
    let Some(frame) = skyblock_core::take_settings_frame([batch.width, batch.height]) else { return; };
    if game.mod_screen() != Some("skyblock_core") { return; }
    use skyblock_core::SettingsPaintCommand as Cmd;
    let native_color = |c: u32| horizon_client_render::hud::rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8);
    for command in frame.commands {
        let start = batch.vertices.len();
        let clip = match command {
            Cmd::Mesh { points, colors, clip } => {
                batch.fill_quad(&game.gui.atlas, points, native_color(colors[0]));
                for (vertex,i) in batch.vertices[start..].iter_mut().zip([0,1,2,0,2,3]) {
                    vertex.color = native_color(colors[i]);
                }
                clip
            }
            Cmd::Image { name, dest, uv, color, clip } => {
                if name == "skyblock_core:local_player_head" {
                    if let Some(skin) = game.player_model.as_ref().and_then(|m|m.skin.as_ref())
                        && let Some(base) = game.gui.atlas.sprites.get(skin).copied()
                    {
                        for u in [8.0,40.0] {
                            let mut region=base;
                            let du=(base.u1-base.u0)/64.0;let dv=(base.v1-base.v0)/64.0;
                            region.u0=base.u0+u*du;region.u1=region.u0+8.0*du;
                            region.v0=base.v0+8.0*dv;region.v1=region.v0+8.0*dv;
                            batch.rect_uv(dest.0,dest.1,dest.2,dest.3,region,native_color(color));
                        }
                    }
                } else {
                    batch.picture(&game.gui.atlas,&name,dest.0,dest.1,dest.2,dest.3,native_color(color));
                    let coords=[[uv[0],uv[1]],[uv[2],uv[1]],[uv[2],uv[3]],[uv[0],uv[3]]];
                    for (vertex,i) in batch.vertices[start..].iter_mut().zip([0,1,2,0,2,3]) {vertex.uv=coords[i];}
                }
                clip
            }
            Cmd::VanillaText { text, at, color, clip } => {
                batch.text(&game.gui.atlas,&text,at[0],at[1],native_color(color),true);
                clip
            }
        };
        batch.clip_since(start,clip.0,clip.1,clip.0+clip.2,clip.1+clip.3);
    }
}
