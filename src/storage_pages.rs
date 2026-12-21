// SPDX-License-Identifier: LGPL-3.0-or-later
//! Skyblocker 6.12.0-beta.2 BackpackPreview page/title contracts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    Ender(u8),
    Backpack(u8),
}

impl Page {
    pub fn from_title(title: &str) -> Option<Self> {
        let title = title.to_ascii_lowercase();
        if title.starts_with("ender chest") {
            let page = title
                .rsplit_once('(')?
                .1
                .split_once('/')?
                .0
                .parse::<u8>()
                .ok()?;
            return (1..=9).contains(&page).then(|| Self::Ender(page - 1));
        }
        if title.contains("backpack") {
            let page = title
                .rsplit_once("(slot #")?
                .1
                .split_once(')')?
                .0
                .parse::<u8>()
                .ok()?;
            return (1..=18).contains(&page).then(|| Self::Backpack(page - 1));
        }
        None
    }

    pub fn from_slot(slot: usize) -> Option<Self> {
        match slot {
            9..=17 => Some(Self::Ender((slot - 9) as u8)),
            27..=44 => Some(Self::Backpack((slot - 27) as u8)),
            _ => None,
        }
    }

    pub fn command(self) -> String {
        match self {
            Self::Ender(page) => format!("/ec {}", page + 1),
            Self::Backpack(page) => format!("/backpack {}", page + 1),
        }
    }

    pub fn key(self) -> String {
        match self {
            Self::Ender(page) => format!("ender_{}", page + 1),
            Self::Backpack(page) => format!("backpack_{}", page + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_grid_and_opened_page_titles_identify_the_same_pages() {
        assert_eq!(Page::from_title("Ender Chest (1/9)"), Page::from_slot(9));
        assert_eq!(Page::from_title("Ender Chest (9/9)"), Page::from_slot(17));
        assert_eq!(Page::from_title("Backpack (Slot #1)"), Page::from_slot(27));
        assert_eq!(Page::from_title("Backpack (Slot #18)"), Page::from_slot(44));
        assert_eq!(
            Page::from_title("Large Backpack (Slot #5)"),
            Page::from_slot(31)
        );
        assert_eq!(
            Page::from_title("Large Backpack (Slot #5) - Upgraded"),
            Page::from_slot(31)
        );
        for title in [
            "Ender Chest (0/9)",
            "Ender Chest (10/10)",
            "Backpack (Slot #19)",
            "Storage",
        ] {
            assert_eq!(Page::from_title(title), None);
        }
        assert_eq!(Page::from_slot(18), None);
        assert_eq!(Page::from_slot(45), None);
    }

    #[test]
    fn switching_pages_uses_server_commands_not_clicks_on_hidden_live_inventory() {
        assert_eq!(Page::Ender(0).command(), "/ec 1");
        assert_eq!(Page::Ender(8).command(), "/ec 9");
        assert_eq!(Page::Backpack(0).command(), "/backpack 1");
        assert_eq!(Page::Backpack(17).command(), "/backpack 18");
    }
}
