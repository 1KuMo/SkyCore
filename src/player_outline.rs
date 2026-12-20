// SPDX-License-Identifier: GPL-3.0-only
//! Player outlines use verified dungeon roles, never words in a nametag.
pub fn is_player(kind: &str) -> bool {
    kind.strip_prefix("minecraft:").unwrap_or(kind) == "player"
}

pub fn is_npc(kind: &str, plain_name: Option<&str>) -> bool {
    matches!(
        kind.strip_prefix("minecraft:").unwrap_or(kind),
        "villager"
            | "wandering_trader"
            | "armor_stand"
            | "interaction"
            | "text_display"
            | "item_display"
            | "block_display"
    ) || plain_name.is_some_and(|name| {
        name.as_bytes()
            .windows(5)
            .any(|part| part.eq_ignore_ascii_case(b"[npc]"))
    })
}

pub fn color(
    in_dungeon: bool,
    enabled: bool,
    local_player: bool,
    verified_role: Option<&str>,
) -> Option<u32> {
    if !in_dungeon || !enabled || local_player {
        return None;
    }
    match verified_role? {
        "Mage" => Some(0x0000ff),
        "Tank" => Some(0x00ff00),
        "Berserker" => Some(0xff8800),
        "Archer" => Some(0xff0000),
        "Healer" => Some(0x8800ff),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dungeon_roles_have_the_requested_outline_colors() {
        for (role, expected) in [
            ("Mage", 0x0000ff),
            ("Tank", 0x00ff00),
            ("Berserker", 0xff8800),
            ("Archer", 0xff0000),
            ("Healer", 0x8800ff),
        ] {
            assert_eq!(color(true, true, false, Some(role)), Some(expected));
        }
    }

    #[test]
    fn outside_disabled_local_and_unverified_players_have_no_outline() {
        assert_eq!(color(false, true, false, Some("Mage")), None);
        assert_eq!(color(true, false, false, Some("Tank")), None);
        assert_eq!(color(true, true, true, Some("Archer")), None);
        assert_eq!(color(true, true, false, None), None);
        assert_eq!(color(true, true, false, Some("NPC")), None);
    }

    #[test]
    fn npc_entities_and_labels_are_excluded_but_dungeon_mobs_are_not() {
        assert!(is_npc("minecraft:player", Some("[NPC] Mort")));
        assert!(is_npc("minecraft:villager", None));
        assert!(is_npc("minecraft:armor_stand", Some("Mort")));
        assert!(is_npc("minecraft:wandering_trader", None));
        assert!(!is_npc("minecraft:zombie", Some("Shadow Assassin")));
        assert!(!is_npc("minecraft:bat", None));
        assert!(is_player("minecraft:player"));
        assert!(!is_player("minecraft:armor_stand"));
    }
}
