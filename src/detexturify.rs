//! Visual-only restoration of Hypixel models. Never rewrites inventory/network data.
use serde_json::Value;
use std::{borrow::Cow, collections::HashMap, sync::OnceLock};

static SETTINGS: OnceLock<Value> = OnceLock::new();
static ITEMS: OnceLock<HashMap<String, Value>> = OnceLock::new();

pub(super) fn configure(value: &Value) {
    let _ = SETTINGS.set(value.clone());
}

pub fn configured() -> bool {
    SETTINGS.get().is_some()
}

/// Returns only a render override. Unknown items retain the server's fallback.
pub fn model(
    current: &str,
    id: &str,
    mode: Option<i64>,
    quiver_arrow: bool,
    cooldown: bool,
) -> Option<&'static str> {
    let settings = SETTINGS.get().unwrap_or(&Value::Null);
    if settings["enabled"].as_bool() == Some(false) {
        return None;
    }
    let id = canonical_id(id);
    if let Some(replacement) = settings["replacements"][id.as_ref()].as_str() {
        return (replacement != current).then_some(replacement);
    }
    if !current.starts_with("hypixel_skyblock:") {
        return None;
    }
    if settings["keep_custom"]
        .as_array()
        .is_some_and(|ids| ids.iter().any(|entry| entry.as_str() == Some(id.as_ref())))
    {
        return None;
    }
    if mode.is_none() && quiver_arrow {
        return Some("minecraft:arrow");
    }
    if matches!(
        id.as_ref(),
        "VOIDEDGE_KATANA" | "VORPAL_KATANA" | "ATOMSPLIT_KATANA"
    ) {
        return Some(if cooldown {
            "minecraft:golden_sword"
        } else {
            "minecraft:diamond_sword"
        });
    }
    if let Some(sword) = match mode {
        Some(0) => Some("minecraft:stone_sword"),
        Some(1) => Some("minecraft:golden_sword"),
        Some(2) => Some("minecraft:iron_sword"),
        Some(3) => Some("minecraft:diamond_sword"),
        _ => None,
    } {
        return Some(sword);
    }
    catalog_model(id.as_ref())
}

pub(super) fn catalog_model(id: &str) -> Option<&'static str> {
    items().get(canonical_id(id).as_ref())?["model"].as_str()
}

fn canonical_id(id: &str) -> Cow<'_, str> {
    if id.contains(':') {
        Cow::Owned(id.replace(':', "-"))
    } else {
        Cow::Borrowed(id)
    }
}
fn items() -> &'static HashMap<String, Value> {
    ITEMS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/skyblock_core/detexturify-items.json"))
            .expect("bundled Detexturify item data")
    })
}

pub fn head_texture(id: &str) -> Option<&'static str> {
    items().get(canonical_id(id).as_ref())?["texture"]
        .as_str()
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_known_items_but_leaves_unknown_and_local_models_alone() {
        assert_eq!(
            model("hypixel_skyblock:hyperion", "HYPERION", None, false, false),
            Some("minecraft:iron_sword")
        );
        assert_eq!(
            model("minecraft:diamond_sword", "HYPERION", None, false, false),
            None
        );
        assert_eq!(
            model("my_pack:hyperion", "HYPERION", None, false, false),
            None
        );
        assert_eq!(
            model(
                "hypixel_skyblock:new",
                "UNKNOWN_FUTURE_ITEM",
                None,
                false,
                false
            ),
            None
        );
        assert!(head_texture("AATROX_BATPHONE").is_some());
    }

    #[test]
    fn dynamic_weapons_and_quiver_keep_their_visual_states() {
        assert_eq!(
            model(
                "hypixel_skyblock:katana",
                "ATOMSPLIT_KATANA",
                None,
                false,
                false
            ),
            Some("minecraft:diamond_sword")
        );
        assert_eq!(
            model(
                "hypixel_skyblock:katana",
                "ATOMSPLIT_KATANA",
                None,
                false,
                true
            ),
            Some("minecraft:golden_sword")
        );
        for (mode, expected) in [(0, "stone"), (1, "golden"), (2, "iron"), (3, "diamond")] {
            assert_eq!(
                model(
                    "hypixel_skyblock:dagger",
                    "BURSTFIRE_DAGGER",
                    Some(mode),
                    false,
                    false
                ),
                Some(format!("minecraft:{expected}_sword").as_str())
            );
        }
        assert_eq!(
            model("hypixel_skyblock:quiver", "ARROW", None, true, false),
            Some("minecraft:arrow")
        );
    }
}
