// SPDX-License-Identifier: MPL-2.0
//! Equipped-slot background from SkyHanni 9.10.0's LoadoutSlotHighlight and LoadoutApi.
use mod_api::{ClientHost, DrawContext, MenuSlotKind};

fn page_rows(title: &str) -> Option<usize> {
    let (page, total) = title
        .strip_prefix('(')?
        .strip_suffix(") Loadouts")?
        .split_once('/')?;
    let page = page.parse::<usize>().ok()?;
    let total = total.parse::<usize>().ok()?;
    (page <= total).then_some(())?;
    [4, 4, 1].get(page.checked_sub(1)?).copied()
}

fn equipped_lore(lines: impl Iterator<Item = String>) -> bool {
    let mut found_lore = false;
    for line in lines {
        let line = line.trim();
        if line.contains("Left-click to equip!") || line.contains("You must customize this loadout")
        {
            return false;
        }
        found_lore |= !line.is_empty();
    }
    found_lore
}

pub(super) fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext, title: &str) {
    let Some(rows) = page_rows(title) else { return };
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let Some(kinds) = menu.slot_kinds(host) else {
        return;
    };
    let mut candidates = (0..rows)
        .flat_map(|row| (14..=16).map(move |slot| slot + 9 * row))
        .filter(|&slot| {
            if kinds.get(slot) != Some(&MenuSlotKind::Storage) {
                return false;
            }
            let Some(stack) = menu.slot(host, slot).flatten() else {
                return false;
            };
            let item = stack.item().id(host);
            if item == "minecraft:red_dye" || item.ends_with("_stained_glass_pane") {
                return false;
            }
            let Some(name) = stack.display_name_plain(host) else {
                return false;
            };
            if let Some(number) = crate::clean_zone_text(&name)
                .trim()
                .strip_prefix("Loadout ")
                .and_then(|name| name.strip_suffix(" Locked"))
                && number.parse::<u32>().is_ok()
            {
                return false;
            }
            equipped_lore(
                stack
                    .lore(host)
                    .iter()
                    .map(|line| crate::clean_zone_text(&line.plain())),
            )
        });
    if let Some(slot) = candidates.next()
        && candidates.next().is_none()
        && let Some(Some(rect)) = menu
            .slot_boxes(host)
            .and_then(|boxes| boxes.get(slot).copied())
    {
        draw.fill(rect, 0xff55ff55);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loadout_pages_and_configured_equipped_icons_are_candidates() {
        assert_eq!(page_rows("(1/3) Loadouts"), Some(4));
        assert_eq!(page_rows("(3/3) Loadouts"), Some(1));
        assert_eq!(page_rows("(0/3) Loadouts"), None);
        assert_eq!(page_rows("(2/1) Loadouts"), None);
        assert_eq!(page_rows("Edit Loadout"), None);
        assert!(equipped_lore(
            ["Right-click to customize!"].map(String::from).into_iter()
        ));
        for line in [
            "",
            "Left-click to equip!",
            "You must customize this loadout before equipping it.",
        ] {
            assert!(!equipped_lore(std::iter::once(line.to_owned())));
        }
    }
}
