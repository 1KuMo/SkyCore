// SPDX-License-Identifier: MPL-2.0
//! Croesus lore contracts observed in Skyblocker/SkyHanni.
//! Run status decoration from the enabled SkyHanni and Skyblocker helpers.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    None,
    One,
    Two,
}

impl Opened {
    pub fn tracker_color(self) -> Option<u32> {
        match self {
            Self::None => Some(0xffaa00aa),
            Self::One => Some(0xff00aaaa),
            Self::Two => None,
        }
    }
}

pub fn helper_color<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<u32> {
    let mut exhausted = false;
    for line in lines {
        let line = line.trim();
        if line.starts_with("Opened Chest:")
            || line.starts_with("Opened chest:")
            || line.starts_with("Opened Chests:")
            || line.starts_with("Opened chests:")
        {
            return Some(0x80404040);
        }
        exhausted |= line == "No more chests to open!";
    }
    exhausted.then_some(0x40ff0000)
}

pub fn run_slot(slot: usize) -> bool {
    matches!(slot, 10..=16 | 19..=25 | 28..=34 | 37..=43)
}

pub fn title(title: &str) -> bool {
    if title == "Croesus" {
        return true;
    }
    let Some((page, name)) = title.strip_prefix('(').and_then(|s| s.split_once(") ")) else {
        return false;
    };
    name == "Croesus"
        && page.split_once('/').is_some_and(|(a, b)| {
            !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
        })
}

pub fn opened<'a>(lines: impl IntoIterator<Item = &'a str>) -> Option<Opened> {
    let mut result = None;
    for line in lines {
        let line = line.trim();
        if line == "No more chests to open!" {
            return Some(Opened::Two);
        }
        if line.starts_with("Opened Chest:")
            || line.starts_with("Opened chest:")
            || line.starts_with("Opened Chests:")
            || line.starts_with("Opened chests:")
        {
            result = Some(Opened::One);
        } else if line == "No chests opened yet!" && result.is_none() {
            result = Some(Opened::None);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn received_claim_state_uses_both_chests_before_single_chest() {
        assert_eq!(opened(["No chests opened yet!"]), Some(Opened::None));
        assert_eq!(opened(["Opened Chest: Bedrock"]), Some(Opened::One));
        assert_eq!(
            opened(["Opened Chest: Bedrock", "No more chests to open!"]),
            Some(Opened::Two)
        );
        assert_eq!(opened(["Opened chest: Wood"]), Some(Opened::One));
        assert_eq!(opened(["Opened Chests: Bedrock, Gold"]), Some(Opened::One));
        assert_eq!(opened(["Contents", "Kismet Feather"]), None);
        assert_eq!(opened(["No more chests to open! soon"]), None);
    }

    #[test]
    fn only_croesus_run_menus_are_decorated() {
        assert!(title("Croesus"));
        assert!(title("(1/4) Croesus"));
        for other in [
            "Croesus Profit",
            "(1/x) Croesus",
            "Catacombs - Floor VII",
            "Vesuvius",
        ] {
            assert!(!title(other));
        }
    }
}
