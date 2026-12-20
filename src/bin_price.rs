//! Clipboard suggestion only. Never creates, prices or confirms an auction.
pub fn suggestion(lowest: f64) -> Option<u64> {
    if !lowest.is_finite() || lowest <= 50_000.0 || lowest >= u64::MAX as f64 {
        return None;
    }
    Some(lowest.floor() as u64 - 50_000)
}

pub fn button(title: &str, name: &str) -> bool {
    title == "Create BIN Auction"
        && matches!(
            name.to_ascii_lowercase().as_str(),
            "item price" | "set item price" | "create bin auction"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_price_is_plain_positive_coins_minus_fifty_thousand() {
        assert_eq!(suggestion(1_234_567.9), Some(1_184_567));
        assert_eq!(suggestion(50_001.0), Some(1));
        for invalid in [0.0, 49_999.0, 50_000.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(suggestion(invalid), None);
        }
    }

    #[test]
    fn only_bin_creation_price_or_create_buttons_trigger_copy() {
        assert!(button("Create BIN Auction", "Item price"));
        assert!(button("Create BIN Auction", "Create BIN Auction"));
        assert!(!button("Create Auction", "Starting bid"));
        assert!(!button("Auction House", "Create BIN Auction"));
        assert!(!button("Create BIN Auction", "Duration"));
    }
}
