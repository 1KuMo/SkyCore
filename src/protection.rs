//! UUID identity is independent of case and of the two SkyBlock UUID encodings.
use std::{
    collections::HashSet,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldDropDecision {
    Vanilla,
    Block,
    UltimateIntentOnly,
}

struct DropGuard {
    level: Option<mod_api::LevelRef>,
    observed: Instant,
    enabled: bool,
    dungeon: bool,
    allow_ultimate: bool,
    protected: HashSet<String>,
}

static DROP_GUARD: Mutex<Option<DropGuard>> = Mutex::new(None);

pub fn publish_drop_guard(
    level: Option<mod_api::LevelRef>,
    enabled: bool,
    dungeon: bool,
    allow_ultimate: bool,
    protected: &HashSet<String>,
) {
    *DROP_GUARD.lock().unwrap() = Some(DropGuard {
        level,
        observed: Instant::now(),
        enabled,
        dungeon,
        allow_ultimate,
        protected: protected.clone(),
    });
}

fn decide_drop(
    protected: bool,
    enabled: bool,
    dungeon: bool,
    allow_ultimate: bool,
    all: bool,
) -> WorldDropDecision {
    if !protected || !enabled {
        WorldDropDecision::Vanilla
    } else if dungeon && allow_ultimate && !all {
        WorldDropDecision::UltimateIntentOnly
    } else {
        WorldDropDecision::Block
    }
}

pub fn remote_drop_decision(
    level: Option<mod_api::LevelRef>,
    uuid: Option<&str>,
    all: bool,
) -> WorldDropDecision {
    let guard = DROP_GUARD.lock().unwrap();
    let Some(guard) = guard.as_ref().filter(|g| {
        g.level.is_some() && g.level == level && g.observed.elapsed() < Duration::from_secs(3)
    }) else {
        return WorldDropDecision::Vanilla;
    };
    let protected = uuid
        .and_then(normalize_uuid)
        .is_some_and(|id| guard.protected.contains(&id));
    decide_drop(
        protected,
        guard.enabled,
        guard.dungeon,
        guard.allow_ultimate,
        all,
    )
}

pub fn normalize_uuid(raw: &str) -> Option<String> {
    let compact: String = raw.chars().filter(|&c| c != '-').collect();
    if compact.len() != 32 || !compact.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    if raw.len() != 32
        && (raw.len() != 36 || ![8, 13, 18, 23].iter().all(|&i| raw.as_bytes()[i] == b'-'))
    {
        return None;
    }
    let c = compact.to_ascii_lowercase();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &c[..8],
        &c[8..12],
        &c[12..16],
        &c[16..20],
        &c[20..]
    ))
}

pub fn custom_string(stack: &mod_api::ItemStack, field: &str) -> Option<String> {
    let components = stack.components()?;
    let (_, data) = components
        .as_nbt()
        .iter()
        .find(|(k, _)| k.to_string_lossy() == "minecraft:custom_data")?;
    match data.get(field)? {
        mod_api::Tag::String(s) => Some(s.to_string_lossy()),
        _ => None,
    }
}

pub fn uuid(stack: &mod_api::ItemStack) -> Option<String> {
    normalize_uuid(&custom_string(stack, "uuid")?)
}

pub fn is_sale(title: &str, lore: &[String]) -> bool {
    matches!(
        crate::clean_zone_text(title).trim(),
        "Create Auction" | "Create BIN Auction"
    ) || lore
        .iter()
        .any(|line| crate::clean_zone_text(line).trim() == "Click to sell!")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_drop_never_enters_vanilla_prediction_even_for_ultimate() {
        for all in [false, true] {
            assert_eq!(
                decide_drop(true, true, false, true, all),
                WorldDropDecision::Block
            );
            assert_eq!(
                decide_drop(true, true, true, false, all),
                WorldDropDecision::Block
            );
            assert_eq!(
                decide_drop(false, true, true, true, all),
                WorldDropDecision::Vanilla
            );
            assert_eq!(
                decide_drop(true, false, true, true, all),
                WorldDropDecision::Vanilla
            );
        }
        assert_eq!(
            decide_drop(true, true, true, true, false),
            WorldDropDecision::UltimateIntentOnly
        );
        assert_eq!(
            decide_drop(true, true, true, true, true),
            WorldDropDecision::Block
        );
    }
    #[test]
    fn canonicalizes_full_and_compact_skyblock_ids() {
        let expected = "01234567-89ab-cdef-0123-456789abcdef";
        assert_eq!(
            normalize_uuid("0123456789ABCDEF0123456789ABCDEF").as_deref(),
            Some(expected)
        );
        assert_eq!(
            normalize_uuid("01234567-89AB-CDEF-0123-456789ABCDEF").as_deref(),
            Some(expected)
        );
        for bad in [
            "",
            "0123456789abcdef",
            "0123456789abcdef0123456789abcdeg",
            "0123456-789ab-cdef-0123-456789abcdef",
        ] {
            assert_eq!(normalize_uuid(bad), None);
        }
    }

    #[test]
    fn sales_match_actual_skysoft_titles_and_cleaned_complete_lore_lines() {
        assert!(is_sale("§aCreate BIN Auction", &[]));
        assert!(is_sale("Create Auction", &[]));
        assert!(is_sale("Merchant", &[" §eClick to sell! ".into()]));
        assert!(!is_sale(
            "Auction House",
            &["Do not Click to sell! this.".into()]
        ));
        assert!(!is_sale("Create Bin Auction", &[]));
    }
}
