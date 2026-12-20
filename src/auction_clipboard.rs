//! Explicit auction-menu gesture -> clipboard -> short on-screen notice.
use mod_api::{ClientHost, DrawContext};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

static NOTICE: Mutex<Option<(Instant, String, u32)>> = Mutex::new(None);

fn notice(text: String, color: u32) {
    *NOTICE.lock().unwrap() = Some((Instant::now(), text, color));
}

pub fn click(host: &dyn ClientHost, market: &crate::economy::Market, mouse: [f32; 2], button: i32) {
    if button != 0 {
        return;
    }
    let Some(title) = host.screen_title() else {
        return;
    };
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let Some(slot) = menu.slot_boxes(host).and_then(|boxes| {
        boxes
            .iter()
            .position(|r| r.is_some_and(|r| crate::leap::hit(r, mouse)))
    }) else {
        return;
    };
    let Some(clicked) = menu.slot(host, slot).flatten() else {
        return;
    };
    let name = clicked.display_name_plain(host).unwrap_or_default();
    if !crate::bin_price::button(
        crate::clean_zone_text(&title).trim(),
        crate::clean_zone_text(&name).trim(),
    ) {
        return;
    }
    // Pinned SkyBlock BIN creation layout: the actual offered stack, not
    // a button, is in slot 13. Only use its authoritative SkyBlock item ID.
    let Some(item) = menu.slot(host, 13).flatten() else {
        return;
    };
    let Some(id) = crate::economy::api_id(&item) else {
        return;
    };
    let Some(lowest) = market.fresh_lowest_bin(&id) else {
        notice(
            "Lowest BIN unavailable / stale — clipboard unchanged".into(),
            0xffffaa55,
        );
        return;
    };
    let Some(price) = crate::bin_price::suggestion(lowest) else {
        notice("Lowest BIN ≤ 50k — clipboard unchanged".into(), 0xffffaa55);
        return;
    };
    if host.set_clipboard_text(&price.to_string()) {
        notice(
            format!("Lowest BIN copied to your clipboard · {price} coins"),
            0xff55ff55,
        );
    } else {
        notice("Clipboard unavailable".into(), 0xffffaa55);
    }
}

pub fn render(draw: &mut dyn DrawContext) {
    let notice = NOTICE.lock().unwrap();
    let Some((_, text, color)) = notice
        .as_ref()
        .filter(|(at, _, _)| at.elapsed() < Duration::from_secs(3))
    else {
        return;
    };
    let width = draw.text_width(text);
    let x = ((draw.size()[0] - width) / 2.0).max(4.0);
    draw.fill([x - 5.0, 9.0, width + 10.0, 19.0], 0xe0181824);
    draw.text(text, [x, 14.0], *color, true);
}
