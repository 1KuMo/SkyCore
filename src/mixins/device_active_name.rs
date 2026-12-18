fn device_active_name(game: &Game<'_>, values: &[(u8, i32, horizon_protocol::entity_data::Value)]) {
    use horizon_protocol::entity_data::Value;
    for (index, _, value) in values {
        if *index != 2 { continue; }
        let tag = match value {
            Value::OptText(Some(tag)) | Value::Text(tag) => tag,
            _ => continue,
        };
        if horizon_client::entity_nbt::name_text(tag).plain() == "Active" {
            if let Some(level) = game.native_client_level() {
                skyblock_core::observe_active_device_name(level);
            }
        }
    }
}
