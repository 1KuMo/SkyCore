//! Chat, tab list and zone parsing for the HUD.

use super::*;
use std::borrow::Cow;

pub(super) fn borrow_clean_zone_text(text: &str) -> Cow<'_, str> {
    if text.contains('§') {
        Cow::Owned(clean_zone_text(text))
    } else {
        Cow::Borrowed(text)
    }
}

pub(super) fn clean_zone_text(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    append_clean(&mut result, text);
    result
}

fn append_clean(result: &mut String, text: &str) {
    let Some((plain, styled)) = text.split_once('§') else {
        result.push_str(text);
        return;
    };
    result.push_str(plain);
    let mut chars = styled.chars();
    chars.next();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            chars.next();
        } else {
            result.push(ch);
        }
    }
}
pub(super) fn update_dungeon_keys(keys: &mut DungeonKeys, text: &str) {
    let lower = clean_zone_text(text).to_ascii_lowercase();
    if lower.contains("wither door") && lower.contains("opened") {
        keys.wither = false;
        // A tab snapshot may still show the already-consumed key on this tick.
        keys.wither_tab_present = true;
    } else if lower.contains("has obtained wither key")
        || lower.contains("has obtained the wither key")
        || lower.trim() == "a wither key was picked up!"
    {
        keys.wither = true;
    }
    if lower.contains("blood door") && lower.contains("opened") {
        keys.blood = false;
        keys.blood_tab_present = true;
        if lower == "the blood door has been opened!" {
            keys.blood_open = true;
        }
    } else if lower.contains("has obtained blood key")
        || lower.contains("has obtained the blood key")
        || lower.trim() == "a blood key was picked up!"
    {
        keys.blood = true;
    }
}

pub(super) fn update_dungeon_keys_from_tab(keys: &mut DungeonKeys, lower: &str) {
    let wither = lower.contains("keys: wither") || lower.contains("keys: both");
    let blood = lower.contains("keys: blood") || lower.contains("keys: both");
    // Tab text is a snapshot, not an event. Only a new appearance can
    // represent a pickup; a stale snapshot cannot resurrect a consumed key.
    if wither && !keys.wither_tab_present {
        keys.wither = true;
    }
    if blood && !keys.blood_tab_present {
        keys.blood = true;
    }
    keys.wither_tab_present = wither;
    keys.blood_tab_present = blood;
}

fn first_number(text: &str) -> Option<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())
}

pub(super) fn dungeon_score_from_parts(tab: &str) -> Option<u32> {
    let mut parts = [None; 4];
    for line in tab.lines() {
        let clean;
        let line = if line.contains('§') {
            clean = clean_zone_text(line);
            clean.as_str()
        } else {
            line
        };
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        let Some(slot) = ["skill", "explore", "speed", "bonus"]
            .iter()
            .position(|part| label.trim().eq_ignore_ascii_case(part))
        else {
            continue;
        };
        parts[slot] = first_number(value).and_then(|n| n.parse::<u32>().ok());
    }
    // Missing bonus is not assumed to be zero: Mimic/Paul may still change it.
    parts.into_iter().sum::<Option<u32>>()
}

pub(super) fn update_hud_from_tab(hud: &mut HudState, lower: &str) {
    let mut explicit_score = false;
    for line in lower.split(['\n', '\r']) {
        if line.contains("secrets found") {
            if let Some(value) = first_number(line) {
                hud.secrets = Some(format!("{value}%"));
            }
        } else if line.contains("crypts:") {
            if let Some(value) = first_number(line) {
                hud.devices = Some(format!("Crypts: {value}"));
            }
        }
        if line.contains("dungeon score") || line.trim_start().starts_with("score:") {
            if let Some(value) = line
                .split_once("score:")
                .and_then(|(_, rest)| first_number(rest))
            {
                hud.score = Some(value.to_owned());
                explicit_score = true;
            }
        }
    }
    // The tab API gives a flattened view on some servers, so also handle
    // labels that no longer have line separators.
    if hud.secrets.is_none() && lower.contains("secrets found") {
        hud.secrets = first_number(lower).map(|value| format!("{value}%"));
    }
    if !explicit_score && lower.contains("score:") {
        if let Some(value) = lower
            .split_once("score:")
            .and_then(|(_, rest)| first_number(rest))
        {
            hud.score = Some(value.to_owned());
            explicit_score = true;
        }
    }
    if !explicit_score && let Some(score) = dungeon_score_from_parts(lower) {
        hud.score = Some(score.to_string());
    }
    if let Some(score) = hud
        .score
        .as_deref()
        .and_then(|value| value.parse::<u32>().ok())
    {
        if score >= 300 {
            hud.announced_score = hud.announced_score.max(300);
        } else if score >= 270 {
            hud.announced_score = hud.announced_score.max(270);
        }
    }
}

pub(super) fn tab_zone(host: &dyn ClientHost) -> String {
    tab_zone_snapshot(host.client_session().client_tab_list().as_ref())
}

pub(super) fn tab_zone_snapshot(tab: Option<&mod_api::ClientTabList>) -> String {
    let Some(tab) = tab else {
        return String::new();
    };
    let mut text = String::new();
    if let Some(header) = &tab.header {
        append_clean(&mut text, &header.plain());
        text.push('\n');
    }
    if let Some(footer) = &tab.footer {
        append_clean(&mut text, &footer.plain());
        text.push('\n');
    }
    for entry in &tab.entries {
        append_clean(&mut text, &entry.display.plain());
        text.push('\n');
    }
    text
}

pub(super) fn point_is_in_zone(point: PointSource, zone: &str) -> bool {
    let zone = zone.to_ascii_lowercase();
    let dungeon_hub = zone.contains("dungeon hub");
    match point {
        PointSource::Odin | PointSource::Stella => {
            (zone.contains("catacombs") || zone.contains("dungeon")) && !dungeon_hub
        }
    }
}

pub(super) fn tab_zone_kind(lower: &str) -> Option<&'static str> {
    // Hub must win over incidental mentions of Catacombs in tab entries
    // (e.g. dungeon class, party or destination descriptions).
    if lower.contains("dungeon hub") {
        Some("Dungeon Hub")
    } else if lower.lines().any(|line| {
        let line = line.trim();
        line.contains("area: the catacombs")
            || line.contains("area: catacombs")
            || line.contains("dungeon: the catacombs")
            || line.contains("dungeon: catacombs")
            || line.starts_with("the catacombs (")
    }) || lower.contains("catacombs")
        && (lower.contains("secrets found:") || lower.contains("crypts:"))
    {
        Some("Catacombs")
    } else if [
        "hub",
        "private island",
        "garden",
        "park",
        "spider's den",
        "crimson isle",
        "the end",
        "deep caverns",
    ]
    .iter()
    .any(|name| lower.contains(name))
    {
        Some("Hors-Donjon")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_tab_can_feed_zone_keys_and_hud_without_reviving_a_used_key() {
        let tab = clean_zone_text(
            "§aArea: The Catacombs\nKeys: Both\nSecrets Found: 42%\nCrypts: 5\n\
             Skill: 100\nExplore: 100\nSpeed: 100\nBonus: 7",
        )
        .to_ascii_lowercase();
        let mut keys = DungeonKeys::default();
        let mut hud = HudState::default();
        assert_eq!(tab_zone_kind(&tab), Some("Catacombs"));
        update_hud_from_tab(&mut hud, &tab);
        assert_eq!(hud.secrets.as_deref(), Some("42%"));
        assert_eq!(hud.devices.as_deref(), Some("Crypts: 5"));
        assert_eq!(hud.score.as_deref(), Some("307"));
        assert_eq!(
            dungeon_score_from_parts("Skill: 100\nExplore: 100\nSpeed: 100"),
            None
        );
        update_dungeon_keys_from_tab(&mut keys, &tab);
        assert!(keys.wither && keys.blood);
        update_dungeon_keys(&mut keys, "§aThe Wither Door was opened!");
        update_dungeon_keys_from_tab(&mut keys, &tab);
        assert!(!keys.wither && keys.blood);
    }
}
