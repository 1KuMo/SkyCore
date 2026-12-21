//! Clipboard suggestion only. Never creates, prices or confirms an auction.
pub fn suggestion(lowest: f64) -> Option<u64> {
    if !lowest.is_finite() || lowest <= 50_000.0 || lowest >= u64::MAX as f64 {
        return None;
    }
    Some(lowest.floor() as u64 - 50_000)
}

pub fn button(title: &str, name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    title.trim() == "Create BIN Auction"
        && name.starts_with("item price:")
        && name.ends_with("click to edit!")
}

pub fn format_coins(value: u64) -> String {
    let digits = value.to_string();
    let first = digits.len() % 3;
    let mut result = String::with_capacity(digits.len() + digits.len() / 3);
    if first != 0 {
        result.push_str(&digits[..first]);
    }
    for (index, chunk) in digits[first..].as_bytes().chunks(3).enumerate() {
        if first != 0 || index != 0 {
            result.push('.');
        }
        result.push_str(std::str::from_utf8(chunk).expect("coin digits are ASCII"));
    }
    result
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
    fn only_item_price_edit_button_triggers_copy() {
        assert!(button(
            "Create BIN Auction",
            "Item price: 7,850,000 coins Click to edit!"
        ));
        assert!(!button("Create BIN Auction", "Item price"));
        assert!(!button("Create BIN Auction", "Create BIN Auction"));
        assert!(!button(
            "Create Auction",
            "Item price: 7,850,000 coins Click to edit!"
        ));
        assert!(!button("Create Auction", "Starting bid"));
        assert!(!button("Auction House", "Create BIN Auction"));
        assert!(!button("Create BIN Auction", "Duration"));
    }

    #[test]
    fn display_format_is_grouped_but_clipboard_value_stays_plain() {
        assert_eq!(format_coins(7_850_000), "7.850.000");
        assert_eq!(format_coins(1_184_567), "1.184.567");
        assert_eq!(format_coins(12), "12");
    }
}
