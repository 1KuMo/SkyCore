// SPDX-License-Identifier: MPL-2.0
//! Final tooltip pass: preserves native text rendering, with Skysoft-style pan
//! and SkyHanni enchant tiers. No stack, menu or server state is changed.
use mod_api::{ClientHost, DrawContext, GuiDraw, Text};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

struct Pending {
    lines: Vec<Text>,
    at: [f32; 2],
    rect: Option<[f32; 4]>,
    key: u64,
}

#[derive(Default)]
pub struct Tooltips {
    pending: Option<Pending>,
    pan: crate::tooltip_pan::Pan,
    observed: Option<Instant>,
    hover: Option<[f32; 4]>,
    frame: Option<Instant>,
}

impl Tooltips {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn capture(&mut self, host: &dyn ClientHost, lines: Vec<Text>, at: [f32; 2]) {
        let rect = host.screen_menu().and_then(|menu| {
            menu.slot_boxes(host)?
                .into_iter()
                .flatten()
                .find(|r| crate::leap::hit(*r, at))
        });
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for line in &lines {
            crate::clean_zone_text(&line.plain()).hash(&mut hash);
        }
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
        });
    }

    pub fn scroll(&mut self, mouse: [f32; 2], scroll: [f32; 2], horizontal: bool) -> bool {
        if self
            .observed
            .is_none_or(|t| t.elapsed() > Duration::from_millis(250))
            || !self.hover.is_some_and(|r| crate::leap::hit(r, mouse))
        {
            return false;
        }
        self.pan.scroll(scroll, horizontal);
        true
    }

    pub fn render(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, scroll: bool) {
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
        let width = pending
            .lines
            .iter()
            .filter_map(|line| host.text_width(line).ok())
            .max()
            .unwrap_or(0) as f32;
        let height = if pending.lines.len() == 1 {
            8.0
        } else {
            pending.lines.len() as f32 * 10.0
        };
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
        let pushed = draw
            .gui_paint(&[GuiDraw::Push(vec![
                mod_api::client::hud_layout::PoseOp::Translate(
                    offset[0].round(),
                    offset[1].round(),
                ),
            ])])
            .is_ok();
        let _ = draw.gui_tooltip(&pending.lines, pending.at);
        if pushed {
            let _ = draw.gui_paint(&[GuiDraw::Pop]);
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
    use crate::enchant_palette::{self as palette, Tier};
    let data = crate::economy::custom_data(stack);
    let Some(enchantments) = data["enchantments"].as_object() else {
        return;
    };
    let id = data["id"].as_str().unwrap_or("");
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
        if !segments.iter().all(|s| {
            enchantments
                .get(s.enchant.id)
                .and_then(serde_json::Value::as_u64)
                == Some(u64::from(s.level))
        }) {
            continue;
        }
        let mut result = Text::literal("");
        result.style = line.style.clone();
        let mut x = 0.0;
        for (index, segment) in segments.iter().enumerate() {
            if index != 0 {
                result.children.push(Text::literal(","));
                x += draw.text_width(",");
            }
            let tier = palette::tier(segment.enchant, segment.level, id, mining);
            if tier == Tier::Perfect {
                for ch in segment.text.chars() {
                    let mut text = Text::literal(ch.to_string());
                    let rgb = palette::chroma((x + row as f32 * 10.0) / size - time * 0.6);
                    text.style.color = Some(format!("#{rgb:06x}"));
                    text.style.bold = Some(false);
                    x += draw.text_width(&ch.to_string());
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
                x += draw.text_width(segment.text);
                result.children.push(text);
            }
        }
        *line = result;
    }
}
