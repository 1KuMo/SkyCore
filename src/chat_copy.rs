//! SkySoft ChatCopy: complete hovered message, without the clock decoration.
use mod_api::ClientHost;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

static HOVERED: Mutex<Option<String>> = Mutex::new(None);
static COPIED: AtomicBool = AtomicBool::new(false);

/// Replaced synchronously immediately before each chat input hook, not per frame.
pub fn observe(text: Option<String>) {
    *HOVERED.lock().unwrap() = text;
}

/// SkySoft's background-margin hit test (not Horizon's narrower text hit test).
pub fn hovered_row(
    mouse: [f32; 2],
    height: f32,
    scale: f64,
    width: i32,
    line_height: i32,
    page: usize,
    scroll: usize,
) -> Option<usize> {
    if scale <= 0.0
        || !scale.is_finite()
        || line_height <= 0
        || !mouse.into_iter().all(f32::is_finite)
    {
        return None;
    }
    let x = f64::from(mouse[0] as i32) / scale - 4.0;
    if x < -4.0 || x > (f64::from(width) / scale).ceil() + 4.0 {
        return None;
    }
    let distance =
        ((f64::from(height) - 40.0) / scale).floor() - f64::from(mouse[1] as i32) / scale;
    if distance < 0.0 {
        return None;
    }
    let row = (distance / f64::from(line_height)).floor() as usize;
    (row < page).then(|| scroll.saturating_add(row))
}

/// Match the standalone timestamp node, never an arbitrary prefix of message text.
pub fn is_timestamp_node(text: &str) -> bool {
    let Some(inner) = text.strip_prefix('[').and_then(|s| s.strip_suffix("] ")) else {
        return false;
    };
    let (clock, twelve) = inner
        .strip_suffix(" AM")
        .or_else(|| inner.strip_suffix(" PM"))
        .map_or((inner, false), |clock| (clock, true));
    let parts: Vec<_> = clock.split(':').collect();
    (parts.len() == 2 || parts.len() == 3)
        && (if twelve {
            (1..=2).contains(&parts[0].len())
        } else {
            parts[0].len() == 2
        })
        && parts.iter().all(|p| p.bytes().all(|c| c.is_ascii_digit()))
        && parts.iter().skip(1).all(|p| p.len() == 2)
}

pub fn copy(host: &dyn ClientHost, code: i32) -> bool {
    if !crate::skysoft_hud::chat_copy_matches(host, code) {
        return false;
    }
    let Some(text) = HOVERED.lock().unwrap().take() else {
        return false;
    };
    if !host.set_clipboard_text(&text) {
        return false;
    }
    COPIED.store(true, Ordering::Relaxed);
    true
}

pub fn feedback(host: &mut dyn ClientHost) {
    if COPIED.swap(false, Ordering::Relaxed) {
        let mut text = mod_api::Text::literal("");
        for (value, start, end, bold) in [
            ("[Skysoft] ", 1738692u32, 2863611u32, true),
            (
                "Copied chat message to clipboard.",
                0xe8e8e8,
                0xffffff,
                false,
            ),
        ] {
            let last = value.chars().count().saturating_sub(1).max(1) as f32;
            for (i, c) in value.chars().enumerate() {
                let progress = i as f32 / last;
                let mut color = 0;
                for shift in [16, 8, 0] {
                    let from = ((start >> shift) & 255) as i32;
                    let to = ((end >> shift) & 255) as i32;
                    color |= ((from as f32 + (to - from) as f32 * progress) as u32) << shift;
                }
                let mut child = mod_api::Text::literal(c.to_string());
                child.style.color = Some(format!("#{color:06x}"));
                child.style.bold = Some(bold);
                text.children.push(child);
            }
        }
        let _ = host.chat_line(text);
    }
}

/// InputConstants names use GLFW key tokens, not platform scan codes.
pub fn keyboard_code(name: &str) -> Option<i32> {
    let name = name.strip_prefix("key.keyboard.")?;
    if name.len() == 1 {
        let c = name.as_bytes()[0];
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            return Some(i32::from(c.to_ascii_uppercase()));
        }
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<i32>().ok())
        && (1..=25).contains(&n)
    {
        return Some(289 + n);
    }
    if let Some(n) = name
        .strip_prefix("keypad.")
        .and_then(|n| n.parse::<i32>().ok())
        && (0..=9).contains(&n)
    {
        return Some(320 + n);
    }
    Some(match name {
        "space" => 32,
        "apostrophe" => 39,
        "comma" => 44,
        "minus" => 45,
        "period" => 46,
        "slash" => 47,
        "semicolon" => 59,
        "equal" => 61,
        "left.bracket" => 91,
        "backslash" => 92,
        "right.bracket" => 93,
        "grave.accent" => 96,
        "world.1" => 161,
        "world.2" => 162,
        "escape" => 256,
        "enter" => 257,
        "tab" => 258,
        "backspace" => 259,
        "insert" => 260,
        "delete" => 261,
        "right" => 262,
        "left" => 263,
        "down" => 264,
        "up" => 265,
        "page.up" => 266,
        "page.down" => 267,
        "home" => 268,
        "end" => 269,
        "caps.lock" => 280,
        "scroll.lock" => 281,
        "num.lock" => 282,
        "print.screen" => 283,
        "pause" => 284,
        "keypad.period" => 330,
        "keypad.divide" => 331,
        "keypad.multiply" => 332,
        "keypad.subtract" => 333,
        "keypad.add" => 334,
        "keypad.enter" => 335,
        "keypad.equal" => 336,
        "left.shift" => 340,
        "left.control" => 341,
        "left.alt" => 342,
        "left.win" => 343,
        "right.shift" => 344,
        "right.control" => 345,
        "right.alt" => 346,
        "right.win" => 347,
        "menu" => 348,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_bindings_use_glfw_tokens_and_never_mouse_indices() {
        for (name, code) in [
            ("left.shift", 340),
            ("right.control", 345),
            ("a", 65),
            ("0", 48),
            ("f1", 290),
            ("f25", 314),
            ("keypad.9", 329),
            ("keypad.enter", 335),
            ("grave.accent", 96),
        ] {
            assert_eq!(keyboard_code(&format!("key.keyboard.{name}")), Some(code));
        }
        for name in [
            "key.mouse.right",
            "key.keyboard.unknown",
            "key.keyboard.f26",
        ] {
            assert_eq!(keyboard_code(name), None);
        }
    }
    #[test]
    fn background_margin_scale_scroll_and_boundaries_match_skysoft() {
        assert_eq!(
            hovered_row([0.0, 200.0], 240.0, 1.0, 320, 9, 10, 4),
            Some(4)
        );
        assert_eq!(
            hovered_row([328.0, 191.0], 240.0, 1.0, 320, 9, 10, 4),
            Some(5)
        );
        assert_eq!(hovered_row([329.0, 191.0], 240.0, 1.0, 320, 9, 10, 4), None);
        assert_eq!(hovered_row([12.0, 110.0], 240.0, 1.0, 320, 9, 10, 0), None);
        assert_eq!(hovered_row([12.0, 201.0], 240.0, 1.0, 320, 9, 10, 0), None);
        assert_eq!(
            hovered_row([20.0, 191.0], 240.0, 0.5, 320, 9, 10, 2),
            Some(4)
        );
        assert_eq!(hovered_row([20.0, 191.0], 240.0, 0.0, 320, 9, 10, 0), None);
    }
    #[test]
    fn clock_node_pattern_matches_all_four_formats_but_not_message_prefixes() {
        for text in ["[07:05] ", "[23:59:08] ", "[1:07 PM] ", "[01:07:02 AM] "] {
            assert!(is_timestamp_node(text), "{text}");
        }
        for text in [
            "[7:05] ",
            "[07:5] ",
            "[07:05] message",
            "[12:00 am] ",
            "hello",
        ] {
            assert!(!is_timestamp_node(text), "{text}");
        }
    }
}
