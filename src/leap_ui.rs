// SPDX-License-Identifier: LGPL-3.0-or-later
//! Skyblocker 6.12 LeapOverlay geometry, sprites and 2D faces.
use super::*;
use mod_api::{
    GuiDraw,
    client::hud_layout::{Blend, PoseOp},
};
const MAP_HEAD_SCALE: f32 = 2.0;
const MAP_HEAD_HOVER_SCALE: f32 = 3.0;
const MAP_HEAD_RADIUS: f32 = 8.0;

#[derive(Clone)]
pub(super) struct Intent {
    name: String,
    level: mod_api::LevelRef,
    at: Instant,
}
impl Intent {
    pub fn new(host: &dyn ClientHost, target: &leap::Target) -> Option<Self> {
        target.status.is_none().then_some(())?;
        Some(Self {
            name: target.name.clone(),
            level: dungeon_map_level(host)?,
            at: Instant::now(),
        })
    }
    pub fn slot(&self, host: &dyn ClientHost, targets: &[leap::Target]) -> Option<usize> {
        if self.at.elapsed() > Duration::from_millis(250)
            || dungeon_map_level(host) != Some(self.level)
        {
            return None;
        }
        validated_slot(targets, &self.name)
    }
}
fn validated_slot(targets: &[leap::Target], name: &str) -> Option<usize> {
    let target = leap::target_named(targets, name)?;
    target.status.is_none().then_some(target.slot)
}
enum Area {
    Button([f32; 4]),
    Head([f32; 2], f32),
}
impl Area {
    fn hit(&self, p: [f32; 2]) -> bool {
        match self {
            Self::Button(r) => leap::hit(*r, p),
            Self::Head(at, r) => (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2) < r * r,
        }
    }
}
pub(super) struct View {
    menu: mod_api::MenuRef,
    hits: Vec<(Area, Intent)>,
    keys: [Option<Intent>; 4],
}
impl View {
    pub fn is_for(&self, menu: mod_api::MenuRef) -> bool {
        self.menu == menu
    }

    pub fn key(&self, menu: mod_api::MenuRef, index: usize) -> Option<Intent> {
        if !self.is_for(menu) {
            return None;
        }
        let mut intent = self.keys.get(index)?.clone()?;
        intent.at = Instant::now();
        Some(intent)
    }

    pub fn click(&self, menu: mod_api::MenuRef, mouse: [f32; 2]) -> Option<Intent> {
        if !self.is_for(menu) {
            return None;
        }
        let matches = self
            .hits
            .iter()
            .filter(|(area, _)| area.hit(mouse))
            .collect::<Vec<_>>();
        (matches.len() == 1).then(|| {
            let mut intent = matches[0].1.clone();
            intent.at = Instant::now();
            intent
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub map: Option<[f32; 4]>,
    pub buttons: [[f32; 4]; 4],
}
pub(super) fn layout(size: [f32; 2], scale: f32, map: bool) -> Layout {
    // Java casts widget sizes before GridLayout/LinearLayout arrangement.
    let w = (130. * scale) as i32;
    let h = (50. * scale) as i32;
    let map_size = (128. * scale) as i32;
    let width = 2 * w + 8;
    let height = 2 * h + 8 + if map { map_size + 32 } else { 0 };
    let left = (size[0] as i32 - width) / 2;
    let top = (size[1] as i32 - height) / 2;
    let button_y = top + if map { map_size + 32 } else { 0 };
    Layout {
        map: map.then_some([
            (left + (width - map_size) / 2) as f32,
            top as f32,
            map_size as f32,
            map_size as f32,
        ]),
        buttons: std::array::from_fn(|i| {
            [
                (left + (i % 2) as i32 * (w + 8)) as f32,
                (button_y + (i / 2) as i32 * (h + 8)) as f32,
                w as f32,
                h as f32,
            ]
        }),
    }
}
fn fill(draws: &mut Vec<GuiDraw>, r: [i32; 4], color: u32) {
    draws.push(GuiDraw::Fill {
        x0: r[0],
        y0: r[1],
        x1: r[2],
        y1: r[3],
        color,
    });
}
fn border(draws: &mut Vec<GuiDraw>, x: i32, y: i32, w: i32, h: i32, color: u32) {
    for r in [
        [x, y, x + w, y + 1],
        [x, y + h - 1, x + w, y + h],
        [x, y + 1, x + 1, y + h - 1],
        [x + w - 1, y + 1, x + w, y + h - 1],
    ] {
        fill(draws, r, color);
    }
}
fn face(draws: &mut Vec<GuiDraw>, skin: &str, x: i32, y: i32, size: i32) {
    for uv in [[8., 8.], [40., 8.]] {
        draws.push(GuiDraw::Blit {
            texture: skin.to_owned().into(),
            blend: Blend::Textured,
            x,
            y,
            w: size,
            h: size,
            uv,
            src: [8, 8],
            tex: [64, 64],
            color: 0xffffffff,
        });
    }
}
fn button_texture(draws: &mut Vec<GuiDraw>, r: [f32; 4], highlight: bool) {
    let texture = if highlight {
        "skyblock_core:gui/leap_button_highlighted"
    } else {
        "skyblock_core:gui/leap_button"
    };
    let [x, y, w, h] = r.map(|n| n as i32);
    for (dx, dw, sx, sw) in [(0, 2, 0, 2), (2, w - 4, 2, 126), (w - 2, 2, 128, 2)] {
        for (dy, dh, sy, sh) in [(0, 2, 0, 2), (2, h - 4, 2, 16), (h - 2, 2, 18, 2)] {
            draws.push(GuiDraw::Blit {
                texture: texture.into(),
                blend: Blend::Textured,
                x: x + dx,
                y: y + dy,
                w: dw,
                h: dh,
                uv: [sx as f32, sy as f32],
                src: [sw, sh],
                tex: [130, 20],
                color: 0xffffffff,
            });
        }
    }
}
fn text(
    draws: &mut Vec<GuiDraw>,
    value: &str,
    at: [f32; 2],
    scale: f32,
    color: u32,
    center: bool,
    host: &dyn ClientHost,
) {
    let value = Text::literal(value);
    let width = host.text_width(&value).unwrap_or(0);
    draws.extend([
        GuiDraw::Push(vec![
            PoseOp::Translate(at[0], at[1]),
            PoseOp::Scale(scale, scale),
        ]),
        GuiDraw::Text {
            text: value,
            x: if center { -width / 2 } else { 0 },
            y: 0,
            color,
            shadow: true,
        },
        GuiDraw::Pop,
    ]);
}
pub(super) fn render(
    host: &dyn ClientHost,
    draw: &mut dyn mod_api::DrawContext,
    menu: mod_api::MenuRef,
    size: [f32; 2],
    mouse: [f32; 2],
    scale: f32,
    show_map: bool,
    own: Option<leap::Role>,
    assigned_names: &[Option<String>; 4],
    targets: &[leap::Target],
    context: &map_style::MapHudContext,
    image: Option<&DungeonMapImage>,
) -> Option<View> {
    let layout = layout(size, scale, show_map);
    let mut paints = Vec::new();
    let mut hits = Vec::new();
    let mut keys = std::array::from_fn(|_| None);
    let button_hover = layout
        .buttons
        .iter()
        .enumerate()
        .find(|(_, r)| leap::hit(**r, mouse))
        .and_then(|(i, _)| leap::target_named(targets, assigned_names.get(i)?.as_deref()?))
        .map(|t| t.name.as_str());
    let mut map_hover = None;
    if let Some([x, y, w, h]) = layout.map {
        if let Some(image) = image {
            let style = DungeonMapStyle {
                x,
                y,
                scale,
                fancy: true,
                outline: false,
                background_blur: false,
                show_self_head: true,
                ..DungeonMapStyle::default()
            };
            paints = skyblocker_map_draws(image, &style);
            paints.pop();
            let mut labels = style.clone();
            labels.fancy = false;
            paints.extend(context.overlays(host, image, &labels));
            let heads = context.leap_heads(host, image);
            let local_mouse = [(mouse[0] - x) / scale, (mouse[1] - y) / scale];
            let hovered = heads
                .iter()
                .filter(|head| {
                    head.skin.is_some()
                        && (head.at[0] - local_mouse[0]).powi(2)
                            + (head.at[1] - local_mouse[1]).powi(2)
                            < MAP_HEAD_RADIUS * MAP_HEAD_RADIUS
                })
                .collect::<Vec<_>>();
            if hovered.len() == 1 {
                map_hover = Some(hovered[0].name.clone());
            }
            for head in heads {
                let Some(skin) = &head.skin else {
                    continue;
                };
                let large = button_hover.is_some_and(|name| name.eq_ignore_ascii_case(&head.name))
                    || map_hover
                        .as_ref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(&head.name));
                paints.push(GuiDraw::Push(vec![
                    PoseOp::Translate(head.at[0], head.at[1]),
                    PoseOp::Rotate((head.yaw + 180.).to_radians()),
                    PoseOp::Scale(
                        if large {
                            MAP_HEAD_HOVER_SCALE
                        } else {
                            MAP_HEAD_SCALE
                        },
                        if large {
                            MAP_HEAD_HOVER_SCALE
                        } else {
                            MAP_HEAD_SCALE
                        },
                    ),
                ]));
                face(&mut paints, skin, -4, -4, 8);
                border(&mut paints, -5, -5, 10, 10, head.color);
                fill(&mut paints, [-1, -7, 1, -5], head.color);
                paints.push(GuiDraw::Pop);
                let matches = targets
                    .iter()
                    .filter(|t| t.name.eq_ignore_ascii_case(&head.name))
                    .collect::<Vec<_>>();
                if matches.len() == 1
                    && let Some(intent) = Intent::new(host, matches[0])
                {
                    hits.push((
                        Area::Head(
                            [x + head.at[0] * scale, y + head.at[1] * scale],
                            MAP_HEAD_RADIUS * scale,
                        ),
                        intent,
                    ));
                }
            }
            paints.push(GuiDraw::Pop);
        }
        border(
            &mut paints,
            x as i32,
            y as i32,
            w as i32,
            h as i32,
            0xffffffff,
        );
        if image.is_none() {
            text(
                &mut paints,
                "Map unavailable",
                [x + w / 2., y + h / 2. - 4.],
                1.,
                0xffaaaaaa,
                true,
                host,
            );
        }
    }
    for (i, role) in leap::slots(own).into_iter().enumerate().take(4) {
        let [x, y, w, h] = layout.buttons[i];
        let target = assigned_names[i]
            .as_deref()
            .and_then(|name| leap::target_named(targets, name));
        let displayed_role = target.map_or(Some(role), |target| target.role);
        let highlight = leap::hit(layout.buttons[i], mouse)
            || target.is_some_and(|t| {
                map_hover
                    .as_ref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&t.name))
            });
        button_texture(&mut paints, layout.buttons[i], highlight);
        let half_font = (9. * scale) as i32 / 2;
        text(
            &mut paints,
            displayed_role.map_or("?", leap::Role::name),
            [x + (w as i32 / 2) as f32, y + half_font as f32],
            scale,
            displayed_role.map_or(0xffaaaaaa, leap::Role::color),
            true,
            host,
        );
        if let Some(target) = target {
            if let Some(skin) = context.player_skin(&target.name) {
                let head_size = (24. * scale) as i32;
                face(
                    &mut paints,
                    &skin,
                    x as i32 + 6,
                    y as i32 + h as i32 / 2 - head_size / 2,
                    head_size,
                );
            }
            text(
                &mut paints,
                &target.name,
                [x + 10. + 24. * scale, y + (h as i32 / 2 - half_font) as f32],
                scale,
                0xffffffff,
                false,
                host,
            );
            if let Some(status) = target.status {
                text(
                    &mut paints,
                    status,
                    [x + (w as i32 / 2) as f32, y + h - (half_font * 3) as f32],
                    scale,
                    if status == "dead" {
                        0xffff0000
                    } else {
                        0xff808080
                    },
                    true,
                    host,
                );
                fill(
                    &mut paints,
                    [x as i32, y as i32, (x + w) as i32, (y + h) as i32],
                    if status == "dead" {
                        0x40df5050
                    } else {
                        0x40a0a0a0
                    },
                );
            }
            if let Some(intent) = Intent::new(host, target) {
                keys[i] = Some(intent.clone());
                hits.push((Area::Button(layout.buttons[i]), intent));
            }
        } else if let Some(name) = &assigned_names[i] {
            // A dead/disconnected/missing head keeps its reserved name and
            // never frees this button for a different teammate.
            text(
                &mut paints,
                name,
                [x + w / 2., y + h / 2.],
                scale,
                0xff808080,
                true,
                host,
            );
        }
    }
    if keys.iter().all(Option::is_none) {
        return None;
    }
    paints.insert(
        0,
        GuiDraw::Fill {
            x0: 0,
            y0: 0,
            x1: size[0] as i32,
            y1: size[1] as i32,
            color: 0x88000000,
        },
    );
    draw.gui_paint(&paints).ok()?;
    Some(View { menu, hits, keys })
}

pub(super) fn native_roles(
    host: &dyn ClientHost,
    draw: &mut dyn mod_api::DrawContext,
    menu: mod_api::MenuRef,
    targets: &[leap::Target],
) {
    let Some(boxes) = menu.slot_boxes(host) else {
        return;
    };
    let mut paints = Vec::new();
    for target in targets {
        if let Some(role) = target.role
            && let Some(Some([x, y, w, h])) = boxes.get(target.slot).copied()
        {
            text(
                &mut paints,
                role.name(),
                [x + w / 2.0, y + h],
                0.6,
                role.color(),
                true,
                host,
            );
        }
    }
    if !paints.is_empty() {
        let _ = draw.gui_paint(&paints);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clicks_resolve_the_same_player_after_a_slot_change() {
        let mut targets = vec![
            leap::Target {
                name: "First".into(),
                role: Some(leap::Role::Mage),
                status: None,
                slot: 12,
            },
            leap::Target {
                name: "Second".into(),
                role: Some(leap::Role::Mage),
                status: None,
                slot: 14,
            },
        ];
        assert_eq!(validated_slot(&targets, "second"), Some(14));
        let incomplete = [Some("First".into()), None, None, None];
        assert!(!leap::overlay_ready(&targets, &incomplete));
        let complete = [Some("First".into()), Some("Second".into()), None, None];
        assert!(leap::overlay_ready(&targets, &complete));
        targets[1].slot = 15;
        assert_eq!(validated_slot(&targets, "Second"), Some(15));
        targets[1].status = Some("dead");
        assert_eq!(validated_slot(&targets, "Second"), None);
        targets[1].status = Some("offline");
        assert_eq!(validated_slot(&targets, "Second"), None);
        targets[1].status = None;
        targets[0].name = "Second".into();
        assert_eq!(validated_slot(&targets, "Second"), None);
    }
    #[test]
    fn skyblocker_scale_12_layout_centers_map_gap_and_unscaled_button_spacing() {
        let placed = layout([800., 600.], 1.2, true);
        assert_eq!(placed.map, Some([323., 143., 153., 153.]));
        assert_eq!(placed.buttons[0], [240., 328., 156., 60.]);
        assert_eq!(placed.buttons[3], [404., 396., 156., 60.]);
        assert_eq!(
            layout([800., 600.], 1.2, false).buttons[0],
            [240., 236., 156., 60.]
        );
    }
    #[test]
    fn enlarged_head_hit_matches_base_size_not_enlarged_hover_art() {
        let area = Area::Head([100., 100.], MAP_HEAD_RADIUS * 1.2);
        assert!(area.hit([109., 100.]));
        assert!(!area.hit([107., 107.]));
        assert!(!area.hit([110., 100.]));
    }
}
