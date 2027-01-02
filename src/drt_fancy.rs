//! Native counterpart to DRT 1.2.2's Fancy Reward Menu (MIT, Vyriv).
use crate::{clean_zone_text, drt, drt_style as style, drt_ui, economy};
use mod_api::{ClientHost, DrawContext, MenuClick, MenuRef, MenuSlotKind, MouseButton, ScreenView};
use std::sync::Mutex;

const WIDTH: f32 = 236.0;
const PADDING: f32 = 10.0;
const REWARD_HEIGHT: f32 = 18.0;

#[derive(Clone, Copy)]
enum Control {
    Back,
    Open,
    Reroll,
}

impl Control {
    fn matches(self, name: &str) -> bool {
        match self {
            Self::Back => matches!(name, "Go Back" | "Back"),
            Self::Open => matches!(
                name,
                "Open Reward Chest" | "Open Reward Chest!" | "Click to Open Reward Chest!"
            ),
            Self::Reroll => name == "Reroll Chest",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Back => "BACK",
            Self::Open => "OPEN",
            Self::Reroll => "REROLL",
        }
    }
}

struct Button {
    bounds: style::Rect,
    slot: usize,
    control: Control,
}

struct Presentation {
    menu: MenuRef,
    buttons: Vec<Button>,
}

static ACTIVE: Mutex<Option<Presentation>> = Mutex::new(None);

pub(super) fn active(host: &dyn ClientHost) -> bool {
    let menu = host.screen_menu();
    ACTIVE
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|active| Some(active.menu) == menu)
}

fn slot_name(host: &dyn ClientHost, menu: MenuRef, slot: usize) -> Option<String> {
    menu.slot(host, slot)
        .flatten()?
        .display_name_plain(host)
        .map(|name| clean_zone_text(&name).trim().to_owned())
}

pub(super) fn draw(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    screen: &ScreenView<'_>,
    market: &economy::Market,
    settings: &drt::Settings,
) -> bool {
    *ACTIVE.lock().unwrap() = None;
    if !settings.enabled || !settings.fancy || !drt::browsing() {
        return false;
    }
    let Some(title) = screen.title.map(|title| clean_zone_text(&title.plain())) else {
        return false;
    };
    if !crate::chest_profit::reward_title(title.trim()) {
        return false;
    }
    let Some(menu) = host.screen_menu() else {
        return false;
    };
    let Some((tier, open, cost, kismet, key, mut loot)) = drt::preview(host, &title) else {
        return false;
    };
    if loot.is_empty() {
        return false;
    }
    let Some(kinds) = menu.slot_kinds(host) else {
        return false;
    };
    let find = |control: Control| {
        kinds.iter().enumerate().find_map(|(slot, kind)| {
            (*kind == MenuSlotKind::Storage
                && slot_name(host, menu, slot).is_some_and(|name| control.matches(&name)))
            .then_some(slot)
        })
    };
    // Replace only a recognized reward container, with an explicit way back.
    let Some(back) = find(Control::Back) else {
        return false;
    };
    let mut controls = vec![(Control::Back, back), (Control::Open, open)];
    if let Some(slot) = find(Control::Reroll) {
        controls.push((Control::Reroll, slot));
    }
    let [screen_w, screen_h] = draw.size();
    if screen_w < WIDTH + 8.0 || screen_h < 120.0 {
        return false;
    }
    let height = (106.0 + loot.len() as f32 * REWARD_HEIGHT).max(112.0);
    if height > screen_h - 8.0 {
        return false;
    }
    let [x, y, w, h] = screen.rect;
    let left = (x + ((w - WIDTH) / 2.0).trunc()).clamp(4.0, screen_w - WIDTH - 4.0);
    let top = (y + ((h - height) / 2.0).max(0.0).trunc()).clamp(4.0, screen_h - height - 4.0);
    let content_x = left + PADDING;
    let right = left + WIDTH - PADDING;
    draw.fill([0.0, 0.0, screen_w, screen_h], 0x6600_0000);
    flat_panel(draw, [left, top, WIDTH, height], 0xff0d0d18, 0xff35385d);
    draw.fill([left, top, WIDTH, 1.0], 0xff6268a8);
    let accent = match tier {
        "Wood" => 0xffb88554,
        "Gold" => 0xffffd85a,
        "Diamond" => 0xff6fe7ff,
        "Emerald" => 0xff55ff88,
        "Obsidian" => 0xffaa74ff,
        "Bedrock" => 0xffff74d4,
        _ => style::TEXT,
    };
    draw.text(
        &format!("{} CHEST", tier.to_ascii_uppercase()),
        [content_x, top + PADDING],
        accent,
        true,
    );

    loot.sort_by_key(|item| item.name.ends_with(" Essence"));
    let mut hovered = None;
    let mut total = Some(0i64);
    for (index, item) in loot.iter_mut().enumerate() {
        let ry = top + PADDING + 19.0 + index as f32 * REWARD_HEIGHT;
        item.id = item
            .id
            .take()
            .or_else(|| crate::chest_profit::resolve_name(market, &item.name));
        let icon = item
            .id
            .as_deref()
            .and_then(|id| drt_ui::icon(host, market, id));
        if let Some(icon) = icon {
            draw.item_stack(&icon, [content_x, ry + 1.0], 16.0);
        }
        let each = drt::unit_value(market, item, settings);
        let value = each.map(|each| each.saturating_mul(i64::from(item.count)));
        total = total
            .zip(value)
            .map(|(total, value)| total.saturating_add(value));
        let label = if item.count > 1 {
            format!("{} x{}", item.name, item.count)
        } else {
            item.name.clone()
        };
        let price = value.map_or_else(|| "?".to_owned(), |value| drt::money(value, false));
        let tx = content_x + 20.0;
        let ty = style::text_y(ry, REWARD_HEIGHT);
        let visible = drt_ui::fit(draw, &label, right - draw.text_width(&price) - 8.0 - tx);
        let color = if item.name.ends_with(" Essence")
            || item
                .id
                .as_ref()
                .is_some_and(|id| id.starts_with("ENCHANTMENT_ULTIMATE_"))
        {
            0xffff55ff
        } else if item.name.starts_with("Enchanted Book") {
            0xff55aaff
        } else {
            style::TEXT
        };
        draw.text(&visible, [tx, ty], color, false);
        style::right(draw, right, ty, &price, 0xff8fe39f);
        if style::contains(
            [content_x, ry, right - content_x, REWARD_HEIGHT],
            screen.mouse,
        ) {
            hovered = Some([
                mod_api::Text::literal(label),
                mod_api::Text::literal(format!("Each: {}", drt_ui::value_label(each))),
                mod_api::Text::literal(format!("Total: {price}")),
            ]);
        }
    }
    let cost = cost.and_then(|cost| {
        [(kismet, "KISMET_FEATHER"), (key, "DUNGEON_CHEST_KEY")]
            .into_iter()
            .try_fold(cost, |cost, (used, id)| {
                if used {
                    Some(cost.saturating_add(market.sell(id)?.round() as i64))
                } else {
                    Some(cost)
                }
            })
    });
    let net = total
        .zip(cost)
        .map(|(value, cost)| value.saturating_sub(cost));
    let net_color = match net {
        Some(value) if value > 0 => 0xff55ff55,
        Some(value) if value < 0 => 0xffff5555,
        _ => style::TEXT,
    };
    let summary = top + PADDING + 29.0 + loot.len() as f32 * REWARD_HEIGHT;
    let middle = (right + content_x) / 2.0;
    pair(
        draw,
        (content_x + middle) / 2.0,
        summary,
        "Chest Value ",
        &drt_ui::value_label(total),
        0xff8fe39f,
    );
    style::center(draw, [middle - 4.0, summary, 8.0, 7.0], "-", 0xff8993ae);
    let shown_cost = cost.map_or_else(
        || "?".to_owned(),
        |cost| format!("-{}", drt::money(cost, false)),
    );
    pair(
        draw,
        (middle + right) / 2.0,
        summary,
        "Open Cost ",
        &shown_cost,
        0xffff7373,
    );
    pair(
        draw,
        middle,
        summary + 16.0,
        "Profit ",
        &net.map_or_else(|| "?".to_owned(), |net| style::coins(net, true)),
        net_color,
    );

    let count = controls.len();
    let available = right - content_x - (count - 1) as f32 * 6.0;
    let bw = (available / count as f32).floor();
    let mut bx = content_x;
    let mut buttons = vec![];
    for (index, (control, slot)) in controls.into_iter().enumerate() {
        let width = if index + 1 == count { right - bx } else { bw };
        let rect = [bx, top + height - 30.0, width, 20.0];
        let hover = style::contains(rect, screen.mouse);
        let border = match control {
            Control::Back => 0xff6268a8,
            Control::Open => net_color,
            Control::Reroll => 0xff55aaff,
        };
        flat_panel(
            draw,
            rect,
            if hover { 0xff1d2139 } else { 0xff151729 },
            border,
        );
        style::center(draw, rect, control.text(), style::TEXT);
        buttons.push(Button {
            bounds: rect,
            slot,
            control,
        });
        bx += width + 6.0;
    }
    if let Some(lines) = hovered {
        let _ = draw.gui_tooltip(&lines, screen.mouse);
    }
    *ACTIVE.lock().unwrap() = Some(Presentation { menu, buttons });
    true
}

pub(super) fn mouse(
    host: &mut dyn ClientHost,
    menu: MenuRef,
    input: &mod_api::ContainerMouseInput,
    settings: &drt::Settings,
) -> bool {
    if !settings.enabled || !settings.fancy || host.screen_menu() != Some(menu) {
        return false;
    }
    let pointer = host.cursor();
    let button = {
        let state = ACTIVE.lock().unwrap();
        let Some(active) = state.as_ref().filter(|active| active.menu == menu) else {
            return false;
        };
        if let mod_api::ContainerMouseInput::Button {
            button: 0,
            pressed: true,
        } = input
        {
            active
                .buttons
                .iter()
                .find(|button| style::contains(button.bounds, pointer))
                .map(|button| (button.slot, button.control))
        } else {
            None
        }
    };
    if let Some((slot, control)) = button
        && slot_name(host, menu, slot).is_some_and(|name| control.matches(&name))
    {
        // A button consumes only this manual click and only while its server slot still agrees.
        let _ = menu.click(
            host,
            &[MenuClick::Pickup {
                slot: Some(slot),
                button: MouseButton::Left,
            }],
        );
    }
    true
}

fn pair(draw: &mut dyn DrawContext, middle: f32, y: f32, label: &str, value: &str, color: u32) {
    let lw = draw.text_width(label);
    let x = middle - ((lw + draw.text_width(value)) / 2.0).trunc();
    draw.text(label, [x, y], 0xff8993ae, false);
    draw.text(value, [x + lw, y], color, false);
}

fn flat_panel(draw: &mut dyn DrawContext, [x, y, w, h]: style::Rect, bg: u32, border: u32) {
    draw.fill([x, y, w, h], border);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], bg);
}
