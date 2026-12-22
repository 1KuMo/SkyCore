//! Odin 0.3.6 terminal presentation and manually triggered clicks.
//! Prediction is visual only; the server's item stacks are never changed.
use crate::{TerminalKind, rubix_delta, rubix_index, terminal_kind, terminal_pane_color};
use mod_api::client::hud_layout::PoseOp;
use mod_api::{ClientHost, Compound, DrawContext, MenuRef, ScreenView, Tag};
use serde_json::Value;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

static GUI_SCALE: AtomicU32 = AtomicU32::new(u32::MAX);
thread_local! {
    // One-use capability for one explicitly approved manual terminal gesture.
    // Never relaxes the SDK's general creative-only clone policy.
    static MANUAL_CLONE: Cell<Option<usize>> = const { Cell::new(None) };
}

pub fn claim_manual_terminal_clone(slot: usize) -> bool {
    MANUAL_CLONE.with(|token| {
        if token.get() == Some(slot) {
            token.set(None);
            true
        } else {
            false
        }
    })
}

fn with_manual_terminal_clone<T>(slot: usize, submit: impl FnOnce() -> T) -> T {
    struct Restore(Option<usize>);
    impl Drop for Restore {
        fn drop(&mut self) {
            MANUAL_CLONE.with(|token| token.set(self.0));
        }
    }
    let _restore = Restore(MANUAL_CLONE.with(|token| token.replace(Some(slot))));
    submit()
}
pub fn gui_scale_override() -> Option<u32> {
    let scale = GUI_SCALE.load(Ordering::Relaxed);
    (scale != u32::MAX).then_some(scale)
}
pub fn set_gui_scale(active: bool, settings: &Settings) {
    GUI_SCALE.store(
        if active && !settings.custom_gui {
            if settings.normal_size == 6 {
                0
            } else {
                settings.normal_size
            }
        } else {
            u32::MAX
        },
        Ordering::Relaxed,
    );
}

pub type Item = (usize, String, String, bool, u32);
pub type Mark = (usize, u32, Option<String>);
const RUBIX: [usize; 9] = [12, 13, 14, 21, 22, 23, 30, 31, 32];
const NUMBERS: [u32; 4] = [0xff55ff55, 0xff2a802a, 0xff154015, 0xff0b200b];

#[derive(Clone, Debug)]
pub struct Settings {
    pub left_only: bool,
    pub melody: bool,
    pub custom_gui: bool,
    pub maximize: bool,
    pub maximize_factor: f32,
    pub scale: f32,
    pub melody_scale: f32,
    pub gap: f32,
    pub roundness: f32,
    pub prediction: bool,
    pub first_click_ms: u64,
    pub resolve_ms: u64,
    pub normal_size: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            left_only: false,
            melody: true,
            custom_gui: false,
            maximize: false,
            maximize_factor: 1.5,
            scale: 2.0,
            melody_scale: 1.5,
            gap: 2.0,
            roundness: 5.0,
            prediction: true,
            first_click_ms: 500,
            resolve_ms: 600,
            normal_size: 3,
        }
    }
}
impl Settings {
    pub fn load(v: &Value) -> Self {
        let mut s = Self::default();
        s.left_only = v["rubix_left_only"].as_bool().unwrap_or(s.left_only);
        s.melody = v["melody"].as_bool().unwrap_or(s.melody);
        s.custom_gui = v["render_type"].as_str() == Some("CUSTOM_GUI");
        s.maximize = v["maximize"].as_bool().unwrap_or(s.maximize);
        s.maximize_factor = v["maximize_factor"]
            .as_f64()
            .unwrap_or(f64::from(s.maximize_factor))
            .clamp(1.0, 3.0) as f32;
        s.scale = v["scale"].as_f64().unwrap_or(2.0).clamp(1.0, 3.0) as f32;
        s.melody_scale = v["melody_scale"].as_f64().unwrap_or(1.5).clamp(1.0, 3.0) as f32;
        s.gap = v["slot_gap"].as_u64().unwrap_or(2).min(8) as f32;
        s.roundness = v["roundness"].as_f64().unwrap_or(5.0).clamp(0.0, 15.0) as f32;
        s.prediction = v["client_prediction"].as_bool().unwrap_or(true);
        s.first_click_ms = v["first_click_ms"].as_u64().unwrap_or(500).min(600);
        s.resolve_ms = v["resolve_timeout_ms"]
            .as_u64()
            .unwrap_or(600)
            .clamp(300, 1200);
        s.normal_size = v["normal_term_size"].as_u64().unwrap_or(3).clamp(1, 6) as u32;
        s
    }
}

/// Glint override false must not mark a pane solved; an empty enchantment
/// component does not enchant an item either.
fn has_glint(components: &Compound) -> bool {
    let integer = |tag: &Tag| match tag {
        Tag::Byte(n) => i64::from(*n),
        Tag::Short(n) => i64::from(*n),
        Tag::Int(n) => i64::from(*n),
        Tag::Long(n) => *n,
        _ => 0,
    };
    let get = |key| {
        components
            .iter()
            .find(|(k, _)| k.to_string_lossy() == key)
            .map(|(_, v)| v)
    };
    if let Some(value) = get("minecraft:enchantment_glint_override") {
        return integer(value) != 0;
    }
    let Some(tag @ Tag::Compound(enchantments)) = get("minecraft:enchantments") else {
        return false;
    };
    let levels = match tag.get("levels") {
        Some(Tag::Compound(levels)) => levels,
        _ => enchantments,
    };
    levels.iter().any(|(_, level)| integer(level) > 0)
}
fn color_matches(color: &str, name: &str) -> bool {
    let name = name.to_lowercase();
    let prefixes: &[&str] = match color {
        "black" => &["black", "ink"],
        "blue" => &["blue", "lapis"],
        "brown" => &["brown", "cocoa"],
        "white" => &["white", "bone", "wool"],
        "green" => &["green", "cactus"],
        "red" => &["red", "rose"],
        "yellow" => &["yellow", "dandelion"],
        "light_gray" => &["silver", "light gray"],
        _ => return name.starts_with(&color.replace('_', " ")),
    };
    prefixes.iter().any(|prefix| name.starts_with(prefix))
}
fn delta(target: i32, current: i32, left_only: bool) -> i32 {
    if left_only {
        (target - current).rem_euclid(5)
    } else {
        rubix_delta(target, current)
    }
}

#[derive(Default)]
pub struct Solver {
    menu: Option<MenuRef>,
    kind: Option<TerminalKind>,
    target: Option<i32>,
    opened: Option<Instant>,
    items: Vec<Item>,
    pending: Vec<(usize, i32, Instant)>,
    boxes: Vec<(usize, [f32; 4])>,
    queued: Vec<(MenuRef, usize, i32)>,
}
impl Solver {
    pub fn close(&mut self) {
        *self = Self::default();
    }
    pub fn solve(&mut self, kind: TerminalKind, items: &[Item], s: &Settings) -> Vec<Mark> {
        if self.kind != Some(kind) {
            self.target = None;
            self.kind = Some(kind);
        }
        match kind {
            TerminalKind::Order => {
                let mut numbers = items
                    .iter()
                    .filter(|(_, id, _, _, count)| {
                        terminal_pane_color(id) == Some("red") && (1..=14).contains(count)
                    })
                    .collect::<Vec<_>>();
                numbers.sort_by_key(|(slot, _, _, _, count)| (*count, *slot));
                numbers
                    .iter()
                    .enumerate()
                    .map(|(i, (slot, _, _, _, _))| {
                        // NumbersHandler labels by remaining solution length, not stack count.
                        (
                            *slot,
                            NUMBERS.get(i).copied().unwrap_or(0),
                            Some(
                                (numbers.len() as i32 - 10 - i as i32)
                                    .abs()
                                    .saturating_add(1)
                                    .to_string(),
                            ),
                        )
                    })
                    .collect()
            }
            TerminalKind::Rubix => {
                let Some(board) = RUBIX
                    .iter()
                    .map(|slot| {
                        items
                            .iter()
                            .find(|i| i.0 == *slot)
                            .and_then(|i| rubix_index(&i.1))
                    })
                    .collect::<Option<Vec<_>>>()
                else {
                    return vec![];
                };
                let target = *self.target.get_or_insert_with(|| {
                    // Odin's DyeColor order starts with orange, not red (tie-break).
                    [1, 2, 3, 4, 0]
                        .into_iter()
                        .min_by_key(|goal| {
                            board
                                .iter()
                                .map(|current| delta(*goal, *current, s.left_only).abs())
                                .sum::<i32>()
                        })
                        .unwrap()
                });
                RUBIX
                    .into_iter()
                    .zip(board)
                    .filter_map(|(slot, current)| {
                        let n = delta(target, current, s.left_only);
                        let color = match n {
                            -2 => 0xff550000,
                            -1 => 0xffaa0000,
                            1 => 0xff55ff55,
                            2 => 0xff2a802a,
                            4 => 0xffaa0000,
                            _ => 0xff550000,
                        };
                        (n != 0).then(|| (slot, color, Some(n.to_string())))
                    })
                    .collect()
            }
            TerminalKind::Melody => {
                if !s.melody {
                    return vec![];
                }
                let marker = items
                    .iter()
                    .find(|i| terminal_pane_color(&i.1) == Some("magenta"))
                    .map(|i| i.0);
                let note = items
                    .iter()
                    .rev()
                    .find(|i| terminal_pane_color(&i.1) == Some("lime"))
                    .map(|i| i.0);
                let button = items
                    .iter()
                    .rev()
                    .find(|i| i.1 == "minecraft:lime_terracotta")
                    .map(|i| i.0);
                let (Some(marker), Some(note)) = (marker, note) else {
                    return vec![];
                };
                if marker >= 9 || !(9..36).contains(&note) {
                    return vec![];
                }
                let mut marks = vec![
                    (marker, 0xffaa00aa, None),
                    (marker + 36, 0xffaa00aa, None),
                    (note, 0xff55ff55, None),
                ];
                if marker % 9 == note % 9 {
                    if let Some(button) = button.filter(|b| [16, 25, 34].contains(b)) {
                        marks.push((button, 0xff55ff55, None));
                    }
                }
                marks
            }
            _ => items
                .iter()
                .filter_map(|(slot, id, name, glint, _)| {
                    if terminal_pane_color(id) == Some("black") {
                        return None;
                    }
                    let valid = match kind {
                        TerminalKind::Starts(letter) => {
                            !glint && name.to_lowercase().starts_with(letter)
                        }
                        TerminalKind::Colors(color) => !glint && color_matches(color, name),
                        TerminalKind::Panes => terminal_pane_color(id) == Some("red"),
                        _ => false,
                    };
                    valid.then_some((*slot, 0xff55ff55, None))
                })
                .collect(),
        }
    }
    fn refresh(&mut self, host: &dyn ClientHost, settings: &Settings) -> Option<TerminalKind> {
        let Some(kind) = host
            .screen_title()
            .and_then(|t| terminal_kind(&crate::clean_zone_text(&t)))
        else {
            self.close();
            return None;
        };
        let Some(menu) = host.screen_menu() else {
            self.close();
            return None;
        };
        if self.menu != Some(menu) {
            self.close();
            self.menu = Some(menu);
            self.opened = Some(Instant::now());
        }
        let mut items = Vec::new();
        for (index, role) in menu.slot_kinds(host).unwrap_or_default().iter().enumerate() {
            if matches!(role, mod_api::MenuSlotKind::Player(_)) {
                continue;
            }
            let Some(stack) = menu.slot(host, index).flatten() else {
                continue;
            };
            let id = mod_api::__private::item_key_id(stack.item())
                .unwrap_or_default()
                .to_owned();
            let name = crate::clean_zone_text(&stack.display_name_plain(host).unwrap_or_default());
            let glint = stack.components().is_some_and(|c| has_glint(c.as_nbt()));
            items.push((index, id, name, glint, stack.count()));
        }
        // A server update of a clicked slot acknowledges it and every click
        // before it, exactly as TerminalHandler.updateSlot does.
        self.acknowledge(&items);
        if self
            .pending
            .last()
            .is_some_and(|p| p.2.elapsed() >= Duration::from_millis(settings.resolve_ms))
        {
            self.pending.clear();
        }
        self.items = items;
        Some(kind)
    }

    fn acknowledge(&mut self, items: &[Item]) {
        if self.pending.is_empty() {
            return;
        }
        let mut changed = self
            .items
            .iter()
            .chain(items)
            .map(|i| i.0)
            .filter(|slot| {
                self.items.iter().find(|i| i.0 == *slot) != items.iter().find(|i| i.0 == *slot)
            })
            .collect::<Vec<_>>();
        changed.sort_unstable();
        changed.dedup();
        for slot in changed {
            if let Some(index) = self.pending.iter().position(|p| p.0 == slot) {
                self.pending.drain(..=index);
            }
        }
    }

    fn marks(&mut self, kind: TerminalKind, settings: &Settings) -> Vec<Mark> {
        let items = std::mem::take(&mut self.items);
        if !settings.prediction || self.pending.is_empty() || kind == TerminalKind::Melody {
            let marks = self.solve(kind, &items, settings);
            self.items = items;
            return marks;
        }
        // Lock Rubix's target against authoritative input BEFORE prediction.
        if kind == TerminalKind::Rubix && (self.kind != Some(kind) || self.target.is_none()) {
            let _ = self.solve(kind, &items, settings);
        }
        let mut predicted = items.clone();
        self.items = items;
        for &(slot, button, _) in &self.pending {
            if kind == TerminalKind::Rubix {
                if let Some(item) = predicted.iter_mut().find(|i| i.0 == slot)
                    && let Some(current) = rubix_index(&item.1)
                {
                    let next = (current + if button == 1 { -1 } else { 1 }).rem_euclid(5);
                    item.1 = format!(
                        "minecraft:{}_stained_glass_pane",
                        ["red", "orange", "yellow", "green", "blue"][next as usize]
                    );
                }
            } else {
                predicted.retain(|i| i.0 != slot);
            }
        }
        self.solve(kind, &predicted, settings)
    }

    /// Only called in response to a physical mouse/key press.
    pub fn click(&mut self, host: &dyn ClientHost, slot: usize, button: i32, settings: &Settings) {
        let Some(kind) = self.refresh(host, settings) else {
            return;
        };
        if self
            .opened
            .is_none_or(|t| t.elapsed() < Duration::from_millis(settings.first_click_ms))
        {
            return;
        }
        let marks = self.marks(kind, settings);
        if !can_click(kind, &marks, slot, button) {
            return;
        }
        let button = if button == 1 && kind == TerminalKind::Rubix {
            1
        } else {
            2
        };
        let menu = self.menu.unwrap();
        self.pending.push((slot, button, Instant::now()));
        self.queued.push((menu, slot, button));
    }

    pub fn flush(&mut self, host: &mut dyn ClientHost) {
        for (menu, slot, button) in std::mem::take(&mut self.queued) {
            if host.screen_menu() == Some(menu) {
                let click = if button == 1 {
                    mod_api::MenuClick::Pickup {
                        slot: Some(slot),
                        button: mod_api::MouseButton::Right,
                    }
                } else {
                    mod_api::MenuClick::Clone { slot }
                };
                let accepted = if button == 2 {
                    with_manual_terminal_clone(slot, || menu.click(host, &[click]))
                } else {
                    menu.click(host, &[click])
                };
                if !accepted {
                    // A refused API call is not a click. Do not keep showing
                    // predicted progress or retry it automatically.
                    self.pending.clear();
                    eprintln!("skyblock_core: terminal click refused slot={slot} button={button}");
                }
            }
        }
    }

    pub fn hovered(&self, mouse: [f32; 2]) -> Option<usize> {
        self.boxes
            .iter()
            .find(|(_, [x, y, w, h])| {
                mouse[0] >= *x && mouse[0] < x + w && mouse[1] >= *y && mouse[1] < y + h
            })
            .map(|(slot, _)| *slot)
    }

    pub fn render(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        screen: &ScreenView<'_>,
        settings: &Settings,
    ) {
        let Some(kind) = self.refresh(host, settings) else {
            return;
        };
        let marks = self.marks(kind, settings);
        self.boxes.clear();
        if settings.custom_gui {
            let grid = Grid::new(kind, draw.size(), settings);
            rounded(
                draw,
                [
                    grid.origin[0] - 2.0 * grid.scale,
                    grid.origin[1] - 2.0 * grid.scale,
                    (grid.width + 4.0) * grid.scale,
                    (grid.height + 4.0) * grid.scale,
                ],
                settings.roundness * grid.scale,
                0xff1a1a1a,
            );
            for (slot, rect) in grid.boxes() {
                self.boxes.push((slot, rect));
                let mark = marks.iter().find(|m| m.0 == slot);
                let border = [0, 4].contains(&(slot / 9)) || slot % 9 == 6;
                let color = mark
                    .map(|m| m.1)
                    .or_else(|| (kind == TerminalKind::Melody && !border).then_some(0xff262626));
                if let Some(color) = color {
                    rounded(draw, rect, settings.roundness * grid.scale, color);
                    if let Some(label) = mark.and_then(|m| m.2.as_deref()) {
                        slot_text(draw, label, rect, grid.scale);
                    }
                }
            }
        } else {
            // TerminalSolver Render + RenderSlot: opaque background, no
            // item models/counts, solid 16x16 solutions, no border decoration.
            let [x, y, w, h] = screen.rect;
            draw.fill([x + 7.0, y + 16.0, w - 14.0, h - 112.0], 0xff1a1a1a);
            let menu = self.menu.unwrap();
            let roles = menu.slot_kinds(host).unwrap_or_default();
            // These are generic nine-column containers. The SDK's slot_boxes
            // builds a separate batch at the saved GUI scale; use the panel
            // being painted instead, for both hints and manual hit tests.
            if !screen
                .menu
                .is_some_and(|id| id.starts_with("minecraft:generic_9x"))
            {
                return;
            }
            for (slot, role) in roles.iter().enumerate() {
                if matches!(role, mod_api::MenuSlotKind::Player(_)) {
                    break;
                }
                let rect = [
                    x + 8.0 + (slot % 9) as f32 * 18.0,
                    y + 18.0 + (slot / 9) as f32 * 18.0,
                    16.0,
                    16.0,
                ];
                self.boxes.push((slot, rect));
                if let Some((_, color, label)) = marks.iter().find(|mark| mark.0 == slot) {
                    draw.fill(rect, *color);
                    if let Some(label) = label {
                        slot_text(draw, label, rect, 1.0);
                    }
                }
            }
        }
    }
}

fn can_click(kind: TerminalKind, marks: &[Mark], slot: usize, button: i32) -> bool {
    match kind {
        TerminalKind::Melody => [16, 25, 34].contains(&slot),
        TerminalKind::Order => marks.first().is_some_and(|m| m.0 == slot),
        TerminalKind::Rubix => marks
            .iter()
            .find(|m| m.0 == slot)
            .is_some_and(|m| (button == 1) == m.2.as_ref().is_some_and(|s| s.starts_with('-'))),
        _ => marks.iter().any(|m| m.0 == slot),
    }
}

fn slot_text(draw: &mut dyn DrawContext, label: &str, [x, y, w, h]: [f32; 4], scale: f32) {
    let width = draw.text_width(label);
    let _ = draw.gui_paint(&[
        mod_api::GuiDraw::Push(vec![PoseOp::Translate(x, y), PoseOp::Scale(scale, scale)]),
        mod_api::GuiDraw::Text {
            text: mod_api::Text::literal(label),
            x: ((w / scale - width) / 2.0) as i32,
            y: ((h / scale - 9.0) / 2.0) as i32 + 1,
            color: 0xffffffff,
            shadow: true,
        },
        mod_api::GuiDraw::Pop,
    ]);
}

/// Odin TermGui: 24px slots, centered grid, 2px padding outside it.
struct Grid {
    origin: [f32; 2],
    width: f32,
    height: f32,
    scale: f32,
    dimensions: [usize; 2],
    first_slot: usize,
    gap: f32,
}
impl Grid {
    fn new(kind: TerminalKind, size: [f32; 2], s: &Settings) -> Self {
        let (rows, cols, start_row, start_col) = match kind {
            TerminalKind::Order => (2, 5, 1, 2),
            TerminalKind::Panes => (3, 5, 1, 2),
            TerminalKind::Rubix => (3, 3, 1, 3),
            TerminalKind::Colors(_) => (4, 7, 1, 1),
            TerminalKind::Starts(_) => (3, 7, 1, 1),
            TerminalKind::Melody => (5, 7, 0, 1),
        };
        let scale = if kind == TerminalKind::Melody {
            s.melody_scale
        } else {
            s.scale
        };
        let width = cols as f32 * 24.0 + (cols - 1) as f32 * s.gap;
        let height = rows as f32 * 24.0 + (rows - 1) as f32 * s.gap;
        // Include Odin's 2px padding on each side so every slot stays on-screen
        // even at the largest factor or with a small logical GUI viewport.
        let scale = if s.maximize {
            (scale * s.maximize_factor)
                .min(size[0] / (width + 4.0))
                .min(size[1] / (height + 4.0))
        } else {
            scale
        };
        let origin = [
            (size[0] - width * scale) / 2.0,
            (size[1] - height * scale) / 2.0,
        ];
        Self {
            origin,
            width,
            height,
            scale,
            dimensions: [rows, cols],
            first_slot: start_row * 9 + start_col,
            gap: s.gap,
        }
    }

    fn boxes(&self) -> impl Iterator<Item = (usize, [f32; 4])> + '_ {
        let [rows, cols] = self.dimensions;
        (0..rows).flat_map(move |row| {
            (0..cols).map(move |col| {
                (
                    self.first_slot + row * 9 + col,
                    [
                        self.origin[0] + col as f32 * (24.0 + self.gap) * self.scale,
                        self.origin[1] + row as f32 * (24.0 + self.gap) * self.scale,
                        24.0 * self.scale,
                        24.0 * self.scale,
                    ],
                )
            })
        })
    }
}

fn rounded(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], r: f32, color: u32) {
    if color >> 24 == 0 {
        return;
    }
    let r = r.min(w / 2.0).min(h / 2.0);
    // Subpixel strips keep roundness independent of the configured GUI scale.
    let step = 0.25;
    let flat_end = ((h - r + step / 2.0) / step).floor() * step;
    let mut dy = 0.0;
    while dy < h {
        let cy = dy + step / 2.0;
        let d = if cy < r {
            r - cy
        } else if cy > h - r {
            cy - (h - r)
        } else {
            // These strips all have zero inset; submit their union as one fill,
            // especially for a maximized grid with a tall, wide background.
            let end = flat_end.max(dy + step).min(h);
            draw.fill([x, y + dy, w, end - dy], color);
            dy = end;
            continue;
        };
        let inset = r - (r * r - d * d).max(0.0).sqrt();
        draw.fill(
            [x + inset, y + dy, w - 2.0 * inset, step.min(h - dy)],
            color,
        );
        dy += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survival_clone_permission_is_exact_one_use_scoped_and_unwind_safe() {
        assert!(!claim_manual_terminal_clone(11));
        with_manual_terminal_clone(11, || {
            assert!(!claim_manual_terminal_clone(12));
            assert!(claim_manual_terminal_clone(11));
            assert!(!claim_manual_terminal_clone(11));
        });
        assert!(!claim_manual_terminal_clone(11));
        with_manual_terminal_clone(12, || {});
        assert!(!claim_manual_terminal_clone(12));
        let _ = std::panic::catch_unwind(|| with_manual_terminal_clone(13, || panic!("fixture")));
        assert!(!claim_manual_terminal_clone(13));
    }
    #[test]
    fn click_protection_follows_odin_numbers_rubix_and_melody_rules() {
        let marks = vec![
            (12, 0xff55ff55, Some("1".into())),
            (13, 0xffaa0000, Some("-2".into())),
        ];
        assert!(can_click(TerminalKind::Order, &marks, 12, 0));
        assert!(!can_click(TerminalKind::Order, &marks, 13, 0));
        assert!(can_click(TerminalKind::Rubix, &marks, 13, 1));
        assert!(!can_click(TerminalKind::Rubix, &marks, 13, 0));
        assert!(!can_click(TerminalKind::Rubix, &marks, 12, 1));
        assert!(can_click(TerminalKind::Melody, &[], 25, 0));
        assert!(!can_click(TerminalKind::Melody, &marks, 12, 0));
    }
    #[test]
    fn repeated_rubix_clicks_acknowledge_one_server_transition_at_a_time() {
        let mut solver = Solver::default();
        solver.items = vec![pane(12, "red", 1)];
        solver.pending = vec![(12, 2, Instant::now()), (12, 2, Instant::now())];
        solver.acknowledge(&[pane(12, "orange", 1)]);
        assert_eq!(solver.pending.len(), 1);
        solver.items = vec![pane(12, "orange", 1)];
        solver.acknowledge(&[pane(12, "orange", 1)]);
        assert_eq!(solver.pending.len(), 1);
        solver.acknowledge(&[pane(12, "yellow", 1)]);
        assert!(solver.pending.is_empty());
    }
    fn pane(slot: usize, color: &str, count: u32) -> Item {
        (
            slot,
            format!("minecraft:{color}_stained_glass_pane"),
            String::new(),
            false,
            count,
        )
    }
    #[test]
    fn numbers_show_next_four_in_order_with_odin_colors() {
        let items = [
            pane(10, "red", 8),
            pane(11, "red", 3),
            pane(12, "red", 1),
            pane(13, "lime", 2),
            pane(14, "red", 9),
            pane(15, "red", 4),
        ];
        assert_eq!(
            Solver::default().solve(TerminalKind::Order, &items, &Settings::default()),
            vec![
                (12, NUMBERS[0], Some("6".into())),
                (11, NUMBERS[1], Some("7".into())),
                (15, NUMBERS[2], Some("8".into())),
                (10, NUMBERS[3], Some("9".into())),
                (14, 0, Some("10".into()))
            ]
        );
    }
    #[test]
    fn rubix_keeps_target_after_server_updates_and_resets_on_new_terminal() {
        let mut solver = Solver::default();
        let colors = [
            "red", "red", "red", "orange", "orange", "yellow", "yellow", "blue", "blue",
        ];
        let mut board = RUBIX
            .into_iter()
            .zip(colors)
            .map(|(i, c)| pane(i, c, 1))
            .collect::<Vec<_>>();
        solver.solve(TerminalKind::Rubix, &board, &Settings::default());
        assert_eq!(solver.target, Some(0));
        // Moving two red panes to orange would make orange preferable if solved afresh.
        board[0] = pane(12, "orange", 1);
        board[1] = pane(13, "orange", 1);
        let result = solver.solve(TerminalKind::Rubix, &board, &Settings::default());
        assert_eq!(
            result.iter().find(|i| i.0 == 12).unwrap().2.as_deref(),
            Some("-1")
        );
        solver.close();
        solver.solve(TerminalKind::Rubix, &board, &Settings::default());
        assert_eq!(solver.target, Some(1));
    }
    #[test]
    fn color_aliases_use_display_prefixes_and_solved_glint() {
        let items = [
            (
                10,
                "minecraft:lapis_lazuli".into(),
                "Lapis Lazuli".into(),
                false,
                1,
            ),
            (
                11,
                "minecraft:light_blue_wool".into(),
                "Light Blue Wool".into(),
                false,
                1,
            ),
            (
                12,
                "minecraft:blue_wool".into(),
                "Blue Wool".into(),
                true,
                1,
            ),
        ];
        assert_eq!(
            Solver::default().solve(TerminalKind::Colors("blue"), &items, &Settings::default()),
            vec![(10, 0xff55ff55, None)]
        );
        assert!(color_matches("white", "Wool"));
        assert!(color_matches("light_gray", "Silver Dye"));
        let enchants = Tag::Compound(Compound::from_iter([(
            "levels".into(),
            Tag::Compound(Compound::from_iter([(
                "minecraft:unbreaking".into(),
                Tag::Int(1),
            )])),
        )]));
        let mut components = Compound::from_iter([("minecraft:enchantments".into(), enchants)]);
        assert!(has_glint(&components));
        components.insert("minecraft:enchantment_glint_override".into(), Tag::Byte(0));
        assert!(!has_glint(&components));
    }
    #[test]
    fn rubix_waits_for_complete_board_and_left_only_never_requests_right_clicks() {
        let board = RUBIX
            .into_iter()
            .zip([
                "red", "orange", "yellow", "green", "blue", "red", "red", "red", "red",
            ])
            .map(|(i, c)| pane(i, c, 1))
            .collect::<Vec<_>>();
        assert!(
            Solver::default()
                .solve(TerminalKind::Rubix, &board[..8], &Settings::default())
                .is_empty()
        );
        let marks = Solver::default().solve(
            TerminalKind::Rubix,
            &board,
            &Settings {
                left_only: true,
                ..Settings::default()
            },
        );
        assert!(
            marks
                .iter()
                .all(|i| i.2.as_ref().unwrap().parse::<i32>().unwrap() > 0)
        );
    }
    #[test]
    fn melody_tracks_marker_pointer_and_only_aligned_active_clay_button() {
        let mut items = vec![
            pane(3, "magenta", 1),
            pane(21, "lime", 1),
            (
                16,
                "minecraft:lime_terracotta".into(),
                String::new(),
                false,
                1,
            ),
        ];
        assert!(
            Solver::default()
                .solve(TerminalKind::Melody, &items, &Settings::default())
                .iter()
                .any(|i| i.0 == 16)
        );
        items[1] = pane(22, "lime", 1);
        assert!(
            !Solver::default()
                .solve(TerminalKind::Melody, &items, &Settings::default())
                .iter()
                .any(|i| i.0 == 16)
        );
    }

    #[test]
    fn numbers_prediction_advances_colors_and_labels_without_mutating_received_items() {
        let mut solver = Solver::default();
        solver.items = (0..10)
            .map(|i| pane(11 + i, "red", (i + 1) as u32))
            .collect();
        solver.pending.push((11, 2, Instant::now()));
        let marks = solver.marks(TerminalKind::Order, &Settings::default());
        assert_eq!(marks[0], (12, 0xff55ff55, Some("2".into())));
        assert_eq!(marks[3], (15, 0xff0b200b, Some("5".into())));
        assert_eq!(marks[4], (16, 0, Some("6".into())));
        assert_eq!(solver.items.len(), 10);
        assert_eq!(solver.items[0].4, 1);
        let no_prediction = Settings {
            prediction: false,
            ..Settings::default()
        };
        assert_eq!(
            solver.marks(TerminalKind::Order, &no_prediction)[0],
            (11, 0xff55ff55, Some("1".into()))
        );
    }

    #[test]
    fn custom_grids_match_odins_indices_centering_and_gaps() {
        let settings = Settings::default();
        let grid = Grid::new(TerminalKind::Order, [800.0, 600.0], &settings);
        assert_eq!(grid.origin, [272.0, 250.0]);
        assert_eq!(grid.boxes().count(), 10);
        assert_eq!(grid.boxes().next(), Some((11, [272.0, 250.0, 48.0, 48.0])));
        assert_eq!(grid.boxes().last(), Some((24, [480.0, 302.0, 48.0, 48.0])));
        let melody = Grid::new(TerminalKind::Melody, [800.0, 600.0], &settings);
        assert_eq!(melody.boxes().count(), 35);
        assert_eq!(melody.boxes().next(), Some((1, [265.0, 204.0, 36.0, 36.0])));
        assert_eq!(melody.boxes().last().unwrap().0, 43);
    }

    #[test]
    fn maximized_terminal_grid_preserves_slot_order_and_clicked_rectangles() {
        let settings = Settings::load(&serde_json::json!({
            "render_type": "CUSTOM_GUI", "maximize": true, "maximize_factor": 2.0
        }));
        let normal = Settings {
            maximize: false,
            ..settings.clone()
        };
        for kind in [
            TerminalKind::Order,
            TerminalKind::Panes,
            TerminalKind::Rubix,
            TerminalKind::Colors("blue"),
            TerminalKind::Starts('A'),
            TerminalKind::Melody,
        ] {
            let size = [1920.0, 1080.0];
            let base = Grid::new(kind, size, &normal);
            let zoomed = Grid::new(kind, size, &settings);
            assert_eq!(zoomed.scale, base.scale * 2.0);
            assert!(
                zoomed
                    .boxes()
                    .map(|(slot, _)| slot)
                    .eq(base.boxes().map(|(slot, _)| slot))
            );
            let [w, h] = [302.0, 213.0];
            let fitted = Grid::new(kind, [w, h], &settings);
            let solver = Solver {
                boxes: fitted.boxes().collect(),
                ..Solver::default()
            };
            for &(slot, [x, y, sw, sh]) in &solver.boxes {
                assert!(x > 0.0 && y > 0.0 && x + sw < w && y + sh < h);
                assert_eq!(solver.hovered([x + sw / 2.0, y + sh / 2.0]), Some(slot));
                assert_eq!(
                    solver.hovered([x + sw + fitted.gap * fitted.scale / 2.0, y]),
                    None
                );
            }
        }
    }
}
