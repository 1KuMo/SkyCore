//! Passive Odin 0.3.6 terminal solutions on the real server slots.
//! Never changes a stack, remaps a click or sends a menu action.
use crate::{TerminalKind, rubix_delta, rubix_index, terminal_kind, terminal_pane_color};
use mod_api::{ClientHost, DrawContext, MenuRef, ScreenView};
use serde_json::Value;

pub type Item = (usize, String, String, bool, u32);
pub type Mark = (usize, u32, Option<String>);
const RUBIX: [usize; 9] = [12, 13, 14, 21, 22, 23, 30, 31, 32];
const NUMBERS: [u32; 4] = [0xff55ff55, 0xff2a802a, 0xff154015, 0xff0b200b];

#[derive(Clone, Debug)]
pub struct Settings {
    pub left_only: bool,
    pub melody: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            left_only: false,
            melody: true,
        }
    }
}
impl Settings {
    pub fn load(v: &Value) -> Self {
        Self {
            left_only: v["rubix_left_only"].as_bool().unwrap_or(false),
            melody: v["melody"].as_bool().unwrap_or(true),
        }
    }
}

/// Glint override false must not mark a pane solved; an empty enchantment
/// component does not enchant an item either.
fn has_glint(v: &Value) -> bool {
    if let Some(value) = v.get("minecraft:enchantment_glint_override") {
        return value
            .as_bool()
            .unwrap_or_else(|| value.as_i64().unwrap_or(0) != 0);
    }
    v.get("minecraft:enchantments")
        .and_then(Value::as_object)
        .is_some_and(|o| {
            o.get("levels")
                .and_then(Value::as_object)
                .unwrap_or(o)
                .values()
                .any(|n| n.as_u64().unwrap_or(0) > 0)
        })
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
                    .take(4)
                    .enumerate()
                    .map(|(i, (slot, _, _, _, count))| (*slot, NUMBERS[i], Some(count.to_string())))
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
                    (0..5)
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
                            _ => 0xff2a802a,
                        };
                        (n != 0).then(|| (slot, color, Some(format!("{n:+}"))))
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
                        marks.push((button, 0xff55ff55, Some("CLICK".into())));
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
    pub fn render(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        screen: &ScreenView<'_>,
        settings: &Settings,
    ) {
        let Some(kind) = screen
            .title
            .and_then(|t| terminal_kind(&crate::clean_zone_text(&t.plain())))
        else {
            self.close();
            return;
        };
        let Some(menu) = host.screen_menu() else {
            self.close();
            return;
        };
        if self.menu != Some(menu) {
            self.close();
            self.menu = Some(menu);
        }
        let boxes = menu.slot_boxes(host).unwrap_or_default();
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
            let components = stack
                .components()
                .map(|c| crate::economy::tag_json(&mod_api::Tag::Compound(c.as_nbt().clone())))
                .unwrap_or(Value::Null);
            items.push((index, id, name, has_glint(&components), stack.count()));
        }
        for (slot, color, label) in self.solve(kind, &items, settings) {
            if let Some(Some([x, y, w, h])) = boxes.get(slot) {
                // DrawContext uses x/y/width/height, not opposite corners.
                for rect in [
                    [*x, *y, *w, 2.0],
                    [*x, *y + *h - 2.0, *w, 2.0],
                    [*x, *y, 2.0, *h],
                    [*x + *w - 2.0, *y, 2.0, *h],
                ] {
                    draw.fill(rect, color);
                }
                if let Some(label) = label {
                    draw.text(&label, [*x + 2.0, *y + 3.0], 0xffffffff, true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
                (12, NUMBERS[0], Some("1".into())),
                (11, NUMBERS[1], Some("3".into())),
                (15, NUMBERS[2], Some("4".into())),
                (10, NUMBERS[3], Some("8".into()))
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
        assert!(!has_glint(
            &serde_json::json!({"minecraft:enchantment_glint_override":0,"minecraft:enchantments":{}})
        ));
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
        assert!(marks.iter().all(|i| i.2.as_ref().unwrap().starts_with('+')));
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
}
