fn terminal_batch_scale(batch: &mut HudBatch, size: [u32; 2], game: &mut Game<'_>) {
    if let Some(message)=skyblock_core::take_mask_alert() {
        use horizon_core::nbt::{Tag,JavaString};
        let title=Tag::Compound([
            (JavaString::from("text"),Tag::String(message.into())),
            (JavaString::from("color"),Tag::String("white".into())),
        ].into());
        game.titles.set_times(0,20,5);
        game.titles.set_title(horizon_client::entity_nbt::name_text(&title));
    }
    if skyblock_core::take_blood_camp_title() {
        use horizon_core::nbt::{Tag, JavaString};
        let title = Tag::Compound([
            (JavaString::from("text"), Tag::String("Kill Mobs".into())),
            (JavaString::from("color"), Tag::String("red".into())),
        ].into());
        game.titles.set_times(0, 20, 5);
        game.titles.set_title(horizon_client::entity_nbt::name_text(&title));
    }
    if let Some(requested) = skyblock_core::terminal_gui_scale_override() {
        batch.reset(size, horizon_client_render::hud::GuiScale {
            requested,
            unicode: game.settings.force_unicode,
        });
    }
    if skyblock_core::take_device_completion_title() {
        use horizon_core::nbt::{Tag, JavaString};
        let title = Tag::Compound([
            (JavaString::from("text"), Tag::String("Device Complete".into())),
            (JavaString::from("color"), Tag::String("green".into())),
        ].into());
        game.titles.set_times(0, 20, 5);
        game.titles.set_title(horizon_client::entity_nbt::name_text(&title));
    }
}
