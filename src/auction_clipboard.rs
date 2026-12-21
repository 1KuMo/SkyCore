//! Explicit auction-menu gesture -> clipboard -> short on-screen notice.
use mod_api::{ClientHost, DrawContext};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

static NOTICE: Mutex<Option<(Instant, String, u32)>> = Mutex::new(None);
struct Armed {
    at: Instant,
    menu: mod_api::MenuRef,
    buttons: Vec<usize>,
    price: Result<u64, &'static str>,
}
static ARMED: Mutex<Option<Armed>> = Mutex::new(None);

fn notice(text: String, color: u32) {
    *NOTICE.lock().unwrap() = Some((Instant::now(), text, color));
}

pub fn prepare(host: &dyn ClientHost, market: &crate::economy::Market) {
    let mut armed = ARMED.lock().unwrap();
    *armed = None;
    let Some(title) = host.screen_title() else {
        return;
    };
    let title = crate::clean_zone_text(&title);
    if !matches!(title.trim(), "Create BIN Auction" | "Create Auction") {
        return;
    }
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let buttons: Vec<_> = menu
        .slot_kinds(host)
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter_map(|(slot, kind)| {
            if matches!(kind, mod_api::MenuSlotKind::Player(_)) {
                return None;
            }
            let item = menu.slot(host, slot)??;
            let mut label = crate::clean_zone_text(&item.display_name_plain(host)?);
            for line in item.lore(host) {
                label.push(' ');
                label.push_str(&crate::clean_zone_text(&line.plain()));
            }
            crate::bin_price::button(title.trim(), label.trim()).then_some(slot)
        })
        .collect();
    if buttons.is_empty() {
        return;
    }
    // Pinned SkyBlock BIN creation layout: the actual offered stack, not
    // a button, is in slot 13. Only use its authoritative SkyBlock item ID.
    let price = (|| {
        let item = menu
            .slot(host, 13)
            .flatten()
            .ok_or("Place an item first — clipboard unchanged")?;
        let id =
            crate::economy::api_id(&item).ok_or("Item ID unavailable — clipboard unchanged")?;
        let lowest = market
            .fresh_lowest_bin(&id)
            .ok_or("Lowest BIN loading / unavailable — clipboard unchanged")?;
        crate::bin_price::suggestion(lowest).ok_or("Lowest BIN ≤ 50k — clipboard unchanged")
    })();
    *armed = Some(Armed {
        at: Instant::now(),
        menu,
        buttons,
        price,
    });
}

pub fn sent(host: &dyn ClientHost, click: &mod_api::ContainerClickSnapshot) {
    if click.input != 0 || click.button != 0 || click.slot < 0 {
        return;
    }
    let armed = ARMED.lock().unwrap();
    let Some(armed) = armed.as_ref().filter(|a| {
        a.at.elapsed() < Duration::from_millis(500)
            && host.screen_menu() == Some(a.menu)
            && a.buttons.contains(&(click.slot as usize))
    }) else {
        return;
    };
    let price = match armed.price {
        Ok(price) => price,
        Err(message) => {
            notice(message.into(), 0xffffaa55);
            return;
        }
    };
    if host.set_clipboard_text(&price.to_string()) {
        notice(
            format!(
                "Lowest BIN copied to your clipboard · {} coins",
                crate::bin_price::format_coins(price)
            ),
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
