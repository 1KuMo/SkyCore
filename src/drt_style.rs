//! Geometry and default palette from Vyriv's DRT 1.2.2 (MIT).
//! See MainWindowLayout, DrtUiText and ThemeProperties upstream.
use mod_api::DrawContext;

pub(super) const WINDOW: u32 = 0xff0e0e1e;
pub(super) const WINDOW_BORDER: u32 = 0xff3a3a60;
pub(super) const PANEL: u32 = 0xff111120;
pub(super) const ALT: u32 = 0xff141425;
pub(super) const BORDER: u32 = 0xff2d2d50;
pub(super) const TEXT: u32 = 0xffe5e7f0;
pub(super) const SECONDARY: u32 = 0xff9aa4bd;
pub(super) const MUTED: u32 = 0xff78829d;
pub(super) const ACCENT: u32 = 0xff9ca8ff;
pub(super) const GOOD: u32 = 0xff8bcf9a;
pub(super) const BAD: u32 = 0xffff7a7a;

pub(super) type Rect = [f32; 4];

#[derive(Clone, Copy)]
pub(super) struct Window {
    pub rect: Rect,
    pub content: Rect,
}

impl Window {
    pub fn new([width, height]: [f32; 2]) -> Self {
        let w = (width - 24.0)
            .max(1.0)
            .min((width * 0.72).round().clamp(620.0, 1380.0));
        let h = (height - 24.0).clamp(1.0, 346.0);
        let x = ((width - w) / 2.0).floor();
        let y = ((height - h) / 2.0).floor();
        Self {
            rect: [x, y, w, h],
            content: [x + 10.0, y + 33.0, w - 20.0, h - 43.0],
        }
    }

    pub fn loot(self) -> LootLayout {
        let [_, y, w, h] = self.rect;
        let [x, top, width, _] = self.content;
        let header_y = top + 22.0;
        let section_y = header_y + 36.0;
        let list_y = section_y + 18.0;
        let list_h = (h - (list_y - y) - 39.0).max(18.0);
        let list_w = (w * 0.29).round().clamp(
            if w < 560.0 { 108.0 } else { 184.0 },
            if w < 560.0 { 150.0 } else { 220.0 },
        );
        LootLayout {
            header: [x, header_y, width, 30.0],
            list: [x, section_y, list_w, list_h + 18.0],
            table: [
                x + list_w + 10.0,
                section_y,
                width - list_w - 10.0,
                list_h + 18.0,
            ],
            footer: [x, y + h - 34.0, width, 24.0],
        }
    }
}

pub(super) struct LootLayout {
    pub header: Rect,
    pub list: Rect,
    pub table: Rect,
    pub footer: Rect,
}

pub(super) fn contains([x, y, w, h]: Rect, [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

pub(super) fn text_y(y: f32, height: f32) -> f32 {
    y + ((height - 7.0) / 2.0).trunc()
}

pub(super) fn center(draw: &mut dyn DrawContext, rect: Rect, text: &str, color: u32) {
    draw.text(
        text,
        [
            rect[0] + ((rect[2] - draw.text_width(text)) / 2.0).trunc(),
            text_y(rect[1], rect[3]),
        ],
        color,
        false,
    );
}

pub(super) fn right(draw: &mut dyn DrawContext, x: f32, y: f32, text: &str, color: u32) {
    draw.text(text, [x - draw.text_width(text), y], color, false);
}

pub(super) fn truncate(draw: &dyn DrawContext, text: &str, width: f32) -> String {
    if draw.text_width(text) <= width {
        return text.to_owned();
    }
    let mut end = 0;
    for (offset, ch) in text.char_indices() {
        let next = offset + ch.len_utf8();
        if draw.text_width(&text[..next]) > width {
            break;
        }
        end = next;
    }
    text[..end].to_owned()
}

pub(super) fn panel(draw: &mut dyn DrawContext, rect: Rect, fill: u32, border: u32) {
    rounded(draw, rect, 4.0, border);
    let [x, y, w, h] = rect;
    rounded(draw, [x + 1.0, y + 1.0, w - 2.0, h - 2.0], 3.0, fill);
}

pub(super) fn rounded(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, radius: f32, color: u32) {
    if w <= 0.0 || h <= 0.0 || color >> 24 == 0 {
        return;
    }
    let radius = radius.min(w / 2.0).min(h / 2.0).floor();
    draw.fill([x, y + radius, w, h - 2.0 * radius], color);
    for row in 0..radius as u32 {
        let row = row as f32;
        let dy = radius - row - 0.5;
        let edge = radius - (radius * radius - dy * dy).sqrt();
        let inset = edge.ceil();
        let alpha = (((color >> 24) as f32) * (inset - edge)).round() as u32;
        let edge_color = (color & 0x00ff_ffff) | (alpha << 24);
        for line in [y + row, y + h - row - 1.0] {
            draw.fill([x + inset, line, w - 2.0 * inset, 1.0], color);
            if alpha > 0 {
                draw.fill([x + inset - 1.0, line, 1.0, 1.0], edge_color);
                draw.fill([x + w - inset, line, 1.0, 1.0], edge_color);
            }
        }
    }
}

pub(super) fn floor_color(floor: &str) -> u32 {
    match floor.as_bytes() {
        [b'F', b'1'..=b'7'] => 0xff7bb8ff,
        [b'M', b'1'..=b'7'] => 0xffff7b7b,
        [b'K', b'1'..=b'5'] => 0xffff8a50,
        _ => SECONDARY,
    }
}

pub(super) fn coins(amount: i64, signed: bool) -> String {
    let magnitude = amount.unsigned_abs();
    let sign = if amount < 0 {
        "-"
    } else if signed {
        "+"
    } else {
        ""
    };
    match magnitude {
        1_000_000_000.. => format!("{sign}{:.2}B", magnitude as f64 / 1e9),
        1_000_000.. => format!("{sign}{:.2}M", magnitude as f64 / 1e6),
        1_000.. => format!("{sign}{:.1}k", magnitude as f64 / 1e3),
        _ => format!("{sign}{magnitude}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_reference_at_default_and_compact_gui_sizes() {
        let window = Window::new([716.0, 406.0]);
        assert_eq!(window.rect, [48.0, 30.0, 620.0, 346.0]);
        let loot = window.loot();
        assert_eq!(loot.header, [58.0, 85.0, 600.0, 30.0]);
        assert_eq!(loot.list, [58.0, 121.0, 184.0, 216.0]);
        assert_eq!(loot.table, [252.0, 121.0, 406.0, 216.0]);
        assert_eq!(loot.footer, [58.0, 342.0, 600.0, 24.0]);
        let compact = Window::new([360.0, 204.0]);
        assert_eq!(compact.rect, [12.0, 12.0, 336.0, 180.0]);
        assert_eq!(compact.loot().list[2], 108.0);
    }
}
