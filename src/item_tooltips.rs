// SPDX-License-Identifier: MPL-2.0
//! Final tooltip pass: preserves native text rendering, with Skysoft-style pan
//! and SkyHanni enchant tiers. No stack, menu or server state is changed.
use mod_api::{ClientHost, DrawContext, GuiDraw, Text};
use std::hash::{Hash, Hasher};
use std::time::Instant;

struct Pending {
    lines: Vec<Text>,
    at: [f32; 2],
    rect: Option<[f32; 4]>,
    key: u64,
    preview: Option<crate::storage_viewer::Preview>,
}

#[derive(Default)]
pub struct Tooltips {
    pending: Option<Pending>,
    pan: crate::tooltip_pan::Pan,
    observed: Option<Instant>,
    hover: Option<[f32; 4]>,
    frame: Option<Instant>,
    measured: Vec<Text>,
    plain_hash: u64,
    width: f32,
    measured_at: Option<Instant>,
    rows: Vec<GuiDraw>,
}

impl Tooltips {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn capture(
        &mut self,
        host: &dyn ClientHost,
        lines: Vec<Text>,
        at: [f32; 2],
        preview: Option<crate::storage_viewer::Preview>,
    ) {
        let rect = host.screen_menu().and_then(|menu| {
            menu.slot_boxes(host)?
                .into_iter()
                .flatten()
                .find(|r| crate::leap::hit(*r, at))
        });
        if self.measured != lines
            || self
                .measured_at
                .is_none_or(|at| at.elapsed().as_secs() >= 1)
        {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            for line in &lines {
                crate::clean_zone_text(&line.plain()).hash(&mut hash);
            }
            self.plain_hash = hash.finish();
            self.width = lines
                .iter()
                .filter_map(|line| host.text_width(line).ok())
                .max()
                .unwrap_or(0) as f32;
            self.measured.clone_from(&lines);
            self.measured_at = Some(Instant::now());
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.plain_hash.hash(&mut hash);
        // The hovered slot, not animated component RGB, identifies a tooltip.
        if let Some(rect) = rect {
            for value in rect {
                value.to_bits().hash(&mut hash);
            }
        }
        self.pending = Some(Pending {
            lines,
            at,
            rect,
            key: hash.finish(),
            preview,
        });
    }

    pub fn scroll(&mut self, mouse: [f32; 2], scroll: [f32; 2], horizontal: bool) -> bool {
        // The wheel event may arrive before the next tooltip render pass.
        // A wall-clock timeout made ordinary scrolling unreliable.
        if !self.hover.is_some_and(|r| crate::leap::hit(r, mouse)) {
            return false;
        }
        self.pan.scroll(scroll, horizontal);
        true
    }

    pub fn render(&mut self, draw: &mut dyn DrawContext, scroll: bool) {
        let Some(pending) = self.pending.take() else {
            self.hover = None;
            return;
        };
        let now = Instant::now();
        let dt = self
            .frame
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let screen = draw.size();
        let [preview_w, preview_h] = pending
            .preview
            .as_ref()
            .map_or([0.0; 2], |preview| preview.size());
        let width = self.width.max(preview_w);
        let text_height = if pending.lines.len() == 1 {
            8.0
        } else {
            pending.lines.len() as f32 * 10.0
        };
        let height = text_height + preview_h;
        // Pinned Horizon ui::tooltip placement, before the GUI pose is applied.
        let mut origin = [pending.at[0] + 12.0, pending.at[1] - 12.0];
        if origin[0] + width > screen[0] {
            origin[0] = (pending.at[0] - 24.0 - width).max(4.0);
        }
        if origin[1] + height + 3.0 > screen[1] {
            origin[1] = screen[1] - height - 3.0;
        }
        self.pan
            .observe(pending.key, origin, [width, height], screen);
        let offset = if scroll {
            self.pan.advance(dt)
        } else {
            [0.0; 2]
        };
        self.hover = pending.rect;
        self.observed = Some(now);
        let clipped = draw.push_clip([0.0, 0.0, screen[0], screen[1]]).is_ok();
        // GUI poses live inside one gui_paint call. A Push in an earlier
        // call cannot translate gui_tooltip (which also clamps placement again).
        // Place the complete box once, then move BOTH pack background and text.
        let [x, y, _, _] = crate::tooltip_pan::translated_box(origin, [width, height], offset);
        let rect = [x - 12.0, y - 12.0, width + 24.0, height + 24.0];
        for sprite in [
            "gui/sprites/tooltip/background",
            "gui/sprites/tooltip/frame",
        ] {
            draw.gui_nine_slice(sprite, rect, u32::MAX);
        }
        let mut y = y;
        self.rows.clear();
        self.rows
            .extend(pending.lines.into_iter().enumerate().map(|(i, text)| {
                let row = GuiDraw::Text {
                    text,
                    x: x.round() as i32,
                    y: y.round() as i32,
                    color: u32::MAX,
                    shadow: true,
                };
                y += if i == 0 { 12.0 } else { 10.0 };
                row
            }));
        let _ = draw.gui_paint(&self.rows);
        self.rows.clear();
        if let Some(preview) = pending.preview {
            preview.render(draw, [x, y.max(rect[1] + 12.0 + text_height)]);
        }
        if clipped {
            let _ = draw.pop_clip();
        }
    }
}

pub fn color_enchants(
    _host: &dyn ClientHost,
    draw: &dyn DrawContext,
    stack: &mod_api::ItemStack,
    lines: &mut [Text],
) {
    use mod_api::Tag;
    let Some(data) = crate::economy::custom_tag(stack) else {
        return;
    };
    let Some(enchantments @ Tag::Compound(_)) = data.get("enchantments") else {
        return;
    };
    let id = match data.get("id") {
        Some(Tag::String(id)) => id.to_string_lossy(),
        _ => String::new(),
    };
    color_enchant_lines(draw, &id, lines, |name| match enchantments.get(name) {
        Some(Tag::Byte(n)) => Some(i64::from(*n)),
        Some(Tag::Short(n)) => Some(i64::from(*n)),
        Some(Tag::Int(n)) => Some(i64::from(*n)),
        Some(Tag::Long(n)) => Some(*n),
        _ => None,
    });
}

pub(super) fn color_enchant_lines(
    draw: &dyn DrawContext,
    id: &str,
    lines: &mut [Text],
    enchantment_level: impl Fn(&str) -> Option<i64>,
) {
    use crate::enchant_palette::{self as palette, Tier};
    let mining = lines.iter().any(|line| {
        let plain = crate::clean_zone_text(&line.plain());
        ["PICKAXE", "DRILL", "GAUNTLET"]
            .iter()
            .any(|kind| plain.ends_with(kind))
    });
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let time = START.get_or_init(Instant::now).elapsed().as_secs_f32();
    let size = (draw.size()[0] * 0.3).max(1.0);
    for (row, line) in lines.iter_mut().enumerate().skip(1) {
        let plain = crate::clean_zone_text(&line.plain());
        let Some(segments) = palette::parse(&plain) else {
            continue;
        };
        if !segments
            .iter()
            .all(|s| enchantment_level(s.enchant.id) == Some(i64::from(s.level)))
        {
            continue;
        }
        let mut result = Text::literal("");
        result.style = line.style.clone();
        result.style.italic = Some(false);
        let mut x = 0.0;
        for (index, segment) in segments.iter().enumerate() {
            if index != 0 {
                result.children.push(Text::literal(","));
                x += draw.text_width(",");
            }
            let tier = palette::tier(segment.enchant, segment.level, id, mining);
            if tier == Tier::Perfect {
                for ch in segment.text.chars() {
                    let mut buffer = [0; 4];
                    let glyph: &str = ch.encode_utf8(&mut buffer);
                    let mut text = Text::literal(glyph);
                    let rgb = palette::chroma((x + row as f32 * 10.0) / size - time * 0.3);
                    text.style.color = Some(format!("#{rgb:06x}"));
                    text.style.bold = Some(false);
                    text.style.italic = Some(false);
                    x += draw.text_width(glyph);
                    result.children.push(text);
                }
            } else {
                let mut text = Text::literal(segment.text);
                text.style.color = Some(
                    match tier {
                        Tier::Ultimate => "#ff55ff",
                        Tier::Great => "#ffaa00",
                        Tier::Good => "#5555ff",
                        _ => "#aaaaaa",
                    }
                    .into(),
                );
                text.style.bold = Some(tier == Tier::Ultimate);
                text.style.italic = Some(false);
                x += draw.text_width(segment.text);
                result.children.push(text);
            }
        }
        *line = result;
    }
}
