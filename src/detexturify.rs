//! Visual-only restoration of Hypixel models. Never rewrites inventory/network data.
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

static SETTINGS: OnceLock<Value> = OnceLock::new();
static ITEMS: OnceLock<HashMap<String, Value>> = OnceLock::new();

pub(super) fn configure(value: &Value) {
    let _ = SETTINGS.set(value.clone());
}

/// Returns only a render override. Unknown items retain the server's fallback.
pub fn model(current: &str, data: &Value, cooldown: bool) -> Option<String> {
    let settings = SETTINGS.get().unwrap_or(&Value::Null);
    if settings["enabled"].as_bool() == Some(false) || !current.starts_with("hypixel_skyblock:") {
        return None;
    }
    let id = data["id"].as_str()?.replace(':', "-");
    if let Some(replacement) = settings["replacements"][&id].as_str() {
        return Some(replacement.to_owned());
    }
    if settings["keep_custom"]
        .as_array()
        .is_some_and(|ids| ids.iter().any(|entry| entry.as_str() == Some(&id)))
    {
        return None;
    }
    let mode = data["td_attune_mode"].as_i64();
    if mode.is_none() && data.get("quiver_arrow").is_some() {
        return Some("minecraft:arrow".to_owned());
    }
    if matches!(
        id.as_str(),
        "VOIDEDGE_KATANA" | "VORPAL_KATANA" | "ATOMSPLIT_KATANA"
    ) {
        return Some(
            if cooldown {
                "minecraft:golden_sword"
            } else {
                "minecraft:diamond_sword"
            }
            .to_owned(),
        );
    }
    if let Some(sword) = match mode {
        Some(0) => Some("minecraft:stone_sword"),
        Some(1) => Some("minecraft:golden_sword"),
        Some(2) => Some("minecraft:iron_sword"),
        Some(3) => Some("minecraft:diamond_sword"),
        _ => None,
    } {
        return Some(sword.to_owned());
    }
    items().get(&id)?["model"].as_str().map(str::to_owned)
}

fn items() -> &'static HashMap<String, Value> {
    ITEMS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/skyblock_core/detexturify-items.json"))
            .expect("bundled Detexturify item data")
    })
}

pub fn head_texture(id: &str) -> Option<&'static str> {
    items().get(&id.replace(':', "-"))?["texture"]
        .as_str()
        .filter(|s| !s.is_empty())
}

/// Keep serde crate identities out of the prebuilt game's native ABI.
pub fn model_from_json(current: &str, data: &str, cooldown: bool) -> Option<String> {
    model(
        current,
        &serde_json::from_str::<Value>(data).ok()?,
        cooldown,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn restores_known_items_but_leaves_unknown_and_local_models_alone() {
        let data = json!({"id":"HYPERION"});
        assert_eq!(
            model("hypixel_skyblock:hyperion", &data, false).as_deref(),
            Some("minecraft:iron_sword")
        );
        assert_eq!(model("minecraft:diamond_sword", &data, false), None);
        assert_eq!(model("my_pack:hyperion", &data, false), None);
        assert_eq!(
            model(
                "hypixel_skyblock:new",
                &json!({"id":"UNKNOWN_FUTURE_ITEM"}),
                false
            ),
            None
        );
        assert!(head_texture("AATROX_BATPHONE").is_some());
    }

    #[test]
    fn dynamic_weapons_and_quiver_keep_their_visual_states() {
        let katana = json!({"id":"ATOMSPLIT_KATANA"});
        assert_eq!(
            model("hypixel_skyblock:katana", &katana, false).as_deref(),
            Some("minecraft:diamond_sword")
        );
        assert_eq!(
            model("hypixel_skyblock:katana", &katana, true).as_deref(),
            Some("minecraft:golden_sword")
        );
        for (mode, expected) in [(0, "stone"), (1, "golden"), (2, "iron"), (3, "diamond")] {
            assert_eq!(
                model(
                    "hypixel_skyblock:dagger",
                    &json!({"id":"BURSTFIRE_DAGGER","td_attune_mode":mode}),
                    false
                ),
                Some(format!("minecraft:{expected}_sword"))
            );
        }
        assert_eq!(
            model(
                "hypixel_skyblock:quiver",
                &json!({"id":"ARROW","quiver_arrow":true}),
                false
            )
            .as_deref(),
            Some("minecraft:arrow")
        );
    }
}
