// SPDX-License-Identifier: LGPL-3.0-only
//! SkySoft 0.1.33 Party Display, using the native confirmed roster.
use super::{HudAction, Settings, Tracker, state};
use mod_api::{
    ClientHost, DrawContext, GuiDraw, ScreenView, SoundPlay, Text, client::hud_layout::Blend,
};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

type Rect = [i32; 4];

#[derive(Clone)]
enum Control {
    Member(String),
    Begin(HudAction),
    Confirm(HudAction),
    Cancel,
    Unavailable,
}

#[derive(Default)]
pub(super) struct Interaction {
    managed: Option<String>,
    confirmation: Option<HudAction>,
    panel_fade: Fade,
    confirm_fade: Fade,
    panel: Option<Rect>,
    hits: Vec<(Rect, Control)>,
}

#[derive(Default)]
struct Fade {
    since: Option<Instant>,
    closing: bool,
}

impl Fade {
    fn start(&mut self, closing: bool) {
        *self = Self {
            since: Some(Instant::now()),
            closing,
        };
    }

    fn opacity(&self) -> f32 {
        let progress = self
            .since
            .map_or(0.0, |time| (time.elapsed().as_secs_f32() / 0.16).min(1.0));
        let t = if self.closing {
            1.0 - progress
        } else {
            progress
        };
        t * t * (3.0 - 2.0 * t)
    }
}

fn alpha(color: u32, opacity: f32) -> u32 {
    (color & 0x00ff_ffff) | ((((color >> 24) as f32 * opacity).round() as u32) << 24)
}

pub fn party_display_skin_names() -> Vec<String> {
    let party = state().lock().unwrap();
    party
        .members
        .iter()
        .chain(party.invites.keys())
        .chain(party.departures.keys())
        .cloned()
        .collect()
}

pub fn update_party_display_skins(skins: Vec<(String, String)>) {
    state().lock().unwrap().skins = skins.into_iter().collect();
}

pub(crate) fn close_display() {
    state().lock().unwrap().display = Interaction::default();
}

fn contains([x, y, w, h]: Rect, [mx, my]: [f32; 2]) -> bool {
    (x as f32..(x + w) as f32).contains(&mx) && (y as f32..(y + h) as f32).contains(&my)
}

pub(crate) fn display_click(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    let mut party = state().lock().unwrap();
    let display = &mut party.display;
    if contains(screen.rect.map(|n| n as i32), screen.mouse) {
        *display = Interaction::default();
        return false;
    }
    let panel = display
        .panel
        .is_some_and(|rect| contains(rect, screen.mouse));
    let control = display
        .hits
        .iter()
        .rev()
        .find(|(rect, _)| contains(*rect, screen.mouse))
        .map(|(_, action)| action.clone());
    if !panel && !matches!(control, Some(Control::Member(_))) {
        if display.managed.is_some() && !display.panel_fade.closing {
            display.panel_fade.start(true);
            display.confirmation = None;
        }
        if control.is_none() {
            display.confirmation = None;
        }
    }
    if button != 0 {
        return panel;
    }
    let audible = !matches!(control, Some(Control::Unavailable) | None);
    match control {
        Some(Control::Member(name)) => {
            let closing = display.managed.as_ref() == Some(&name) && !display.panel_fade.closing;
            display.managed = Some(name);
            display.panel_fade.start(closing);
            display.confirmation = None;
        }
        Some(Control::Begin(action)) => {
            display.confirmation = Some(action);
            display.confirm_fade.start(false);
        }
        Some(Control::Confirm(action)) if display.confirmation.as_ref() == Some(&action) => {
            display.confirm_fade.start(true);
            if display.managed.is_some() {
                display.panel_fade.start(true);
            }
            if action.command(&party).is_some() {
                party.hud_pending = Some(action);
            }
        }
        Some(Control::Cancel) => display.confirm_fade.start(true),
        Some(_) => {}
        None => return panel,
    }
    if audible {
        host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click"), 0);
    }
    true
}

fn text(draw: &mut dyn DrawContext, text: Text, x: i32, y: i32, opacity: f32) {
    let _ = draw.gui_paint(&[GuiDraw::Text {
        text,
        x,
        y,
        color: alpha(0xffffffff, opacity),
        shadow: true,
    }]);
}

fn fill(draw: &mut dyn DrawContext, rect: Rect, color: u32) {
    draw.fill(rect.map(|n| n as f32), color);
}

fn panel(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, opacity: f32) {
    fill(draw, [x, y, w, h], alpha(0xb0101010, opacity));
    for rect in [
        [x, y, w, 1],
        [x, y + h - 1, w, 1],
        [x, y + 1, 1, h - 2],
        [x + w - 1, y + 1, 1, h - 2],
    ] {
        fill(draw, rect, alpha(0x80505050, opacity));
    }
}

struct Row<'a> {
    key: &'a str,
    name: &'a str,
    color: Option<&'a str>,
    active: bool,
    dimmed: bool,
    opacity: f32,
    mark: bool,
    skin: Option<&'a str>,
}

impl Row<'_> {
    fn label(&self, wave: f32) -> Text {
        if !self.dimmed {
            let mut label = Text::literal(self.name);
            label.style.color = self.color.map(str::to_owned);
            return label;
        }
        let rgb = self
            .color
            .and_then(|color| {
                color
                    .strip_prefix('#')
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| {
                        let colors = [
                            "black",
                            "dark_blue",
                            "dark_green",
                            "dark_aqua",
                            "dark_red",
                            "dark_purple",
                            "gold",
                            "gray",
                            "dark_gray",
                            "blue",
                            "green",
                            "aqua",
                            "red",
                            "light_purple",
                            "yellow",
                            "white",
                        ];
                        let rgb = [
                            0, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xffaa00,
                            0xaaaaaa, 0x555555, 0x5555ff, 0x55ff55, 0x55ffff, 0xff5555, 0xff55ff,
                            0xffff55, 0xffffff,
                        ];
                        colors
                            .iter()
                            .position(|name| *name == color)
                            .map(|i| rgb[i])
                    })
            })
            .unwrap_or(0xffffff);
        let center = -3.5 + wave * (self.name.len() as f32 + 5.0);
        let mut label = Text::literal("");
        for (i, ch) in self.name.chars().enumerate() {
            let shade = 0.5 + 0.5 * (1.0 - (i as f32 - center).abs() / 2.5).clamp(0.0, 1.0);
            let color = [16, 8, 0].into_iter().fold(0, |sum, shift| {
                sum | (((((rgb >> shift) & 255) as f32 * shade).round() as u32) << shift)
            });
            let mut part = Text::literal(ch.to_string());
            part.style.color = Some(format!("#{color:06x}"));
            label.children.push(part);
        }
        label
    }
}

fn rows<'a>(party: &'a Tracker, settings: &Settings) -> Vec<Row<'a>> {
    let mut names: Vec<_> = party
        .members
        .iter()
        .chain(
            party
                .departures
                .keys()
                .filter(|name| !party.members.contains(*name)),
        )
        .collect();
    names.sort_by_key(|name| {
        (
            party.leader.as_ref() != Some(*name),
            party
                .roster_order
                .iter()
                .position(|entry| entry == *name)
                .unwrap_or(usize::MAX),
        )
    });
    let mut rows: Vec<_> = names
        .into_iter()
        .map(|name| {
            let member = party.appearance.get(name);
            let dimmed = member.and_then(|m| m.online) == Some(false);
            let active = party.members.contains(name);
            let opacity = if active {
                1.0
            } else {
                party.departures.get(name).map_or(0.0, |time| {
                    (1.0 - time.elapsed().as_secs_f32() / 0.75).max(0.0)
                })
            };
            Row {
                key: name,
                name: member.map_or(name.as_str(), |m| m.name.as_str()),
                color: member.and_then(|m| m.color.as_deref()),
                active,
                dimmed,
                opacity,
                mark: settings.roster_lootshare
                    && active
                    && !dimmed
                    && party.lootshare.contains_key(name),
                skin: party.skins.get(name).map(String::as_str),
            }
        })
        .collect();
    if settings.roster_invites {
        rows.extend(party.invites.iter().map(|(key, (name, _))| Row {
            key,
            name,
            color: None,
            active: false,
            dimmed: true,
            opacity: 1.0,
            mark: false,
            skin: party.skins.get(key).map(String::as_str),
        }));
    }
    rows
}

struct Paint<'a> {
    draw: &'a mut dyn DrawContext,
    mouse: Option<[f32; 2]>,
    hits: Vec<(Rect, Control)>,
    tip: Option<String>,
}

impl Paint<'_> {
    fn width(&self, text: &str) -> i32 {
        self.draw.text_width(text).ceil() as i32
    }

    fn hovered(&self, rect: Rect) -> bool {
        self.mouse.is_some_and(|mouse| contains(rect, mouse))
    }

    fn target(&mut self, bounds: Rect, control: Control, tip: Option<String>) {
        if self.hovered(bounds) {
            if !matches!(control, Control::Unavailable) {
                fill(self.draw, bounds, 0x20ffffff);
            }
            self.tip = tip;
        }
        self.hits.push((bounds, control));
    }

    fn command(&mut self, bounds: Rect, party: &Tracker, action: HudAction, centered: bool) {
        let [x, y, w, h] = bounds;
        let opacity = if centered {
            1.0
        } else {
            party.display.panel_fade.opacity()
        };
        let confirmation =
            party.display.confirmation.as_ref() == Some(&action) && action.command(party).is_some();
        let fade = if confirmation {
            party.display.confirm_fade.opacity()
        } else {
            0.0
        };
        if confirmation {
            for (label, color, control, end) in [
                ("[Cancel]", 0xffff5555, Control::Cancel, false),
                (
                    "[Confirm]",
                    0xff55ff55,
                    Control::Confirm(action.clone()),
                    true,
                ),
            ] {
                let width = self.width(label);
                let left = if end { x + w - width } else { x };
                if fade >= 1.0
                    && opacity >= 1.0
                    && !party.display.confirm_fade.closing
                    && (centered || !party.display.panel_fade.closing)
                {
                    self.target([left, y, width, h], control, None);
                }
                if fade * opacity > 0.01 {
                    self.draw.text(
                        label,
                        [left as f32, y as f32],
                        alpha(color, fade * opacity),
                        true,
                    );
                }
            }
        }
        let (label, color) = match action {
            HudAction::Leave => ("[Leave]", 0xffff5555),
            HudAction::Disband => ("[Disband]", 0xffff5555),
            HudAction::Promote(_) => ("Promote to Leader", 0xffffff55),
            HudAction::Kick(_) => ("Kick", 0xffff5555),
        };
        let enabled = action.command(party).is_some();
        let width = self.width(label);
        let left = if centered { x + (w - width) / 2 } else { x };
        let hit = if centered {
            [left, y, width, h]
        } else {
            bounds
        };
        if !confirmation && opacity >= 1.0 && (centered || !party.display.panel_fade.closing) {
            if enabled {
                self.target(hit, Control::Begin(action), None);
            } else {
                let reason = if party.is_leader() {
                    "You cannot manage yourself."
                } else {
                    "Only the Party Leader can manage members."
                };
                self.target(hit, Control::Unavailable, Some(reason.into()));
            }
        }
        if opacity * (1.0 - fade) > 0.01 {
            self.draw.text(
                label,
                [left as f32, y as f32],
                alpha(
                    if enabled { color } else { 0xffaaaaaa },
                    opacity * (1.0 - fade),
                ),
                true,
            );
        }
    }
}

pub(crate) fn display_hud(
    draw: &mut dyn DrawContext,
    settings: &Settings,
    screen: Option<&ScreenView<'_>>,
) -> f32 {
    let mut party = state().lock().unwrap();
    if !settings.roster_hud || party.level.is_none() || !party.known {
        party.display = Interaction::default();
        return 4.0;
    }
    if party.display.panel_fade.closing && party.display.panel_fade.opacity() == 0.0 {
        party.display.managed = None;
    }
    if party.display.confirm_fade.closing && party.display.confirm_fade.opacity() == 0.0 {
        party.display.confirmation = None;
    }
    let rows = rows(&party, settings);
    if rows.is_empty() {
        return 4.0;
    }
    let viewport = draw.size();
    let [screen_width, screen_height] = viewport.map(|n| n as i32);
    let mut paint = Paint {
        draw,
        mouse: screen
            .map(|s| s.mouse)
            .filter(|mouse| !screen.is_some_and(|s| contains(s.rect.map(|n| n as i32), *mouse))),
        hits: Vec::new(),
        tip: None,
    };
    let width = 14 + paint.width("WWWWWWWWWWWWWWWW") + paint.width("✓");
    let padding = if settings.roster_background { 5 } else { 0 };
    let actions = if screen.is_some() {
        1 + i32::from(party.is_leader())
    } else {
        0
    };
    let size = [
        (width + 2 * padding) as f32,
        ((rows.len() as i32 + actions) * 11 + 12 + 2 * padding) as f32,
    ];
    let [x, y] = crate::skysoft_layout::place_fixed(
        crate::skysoft_layout::PARTY_DISPLAY,
        viewport,
        [
            size[0],
            size[1].min((viewport[1] - settings.roster_offset_y).max(12.0)),
        ],
        [
            viewport[0] - size[0] - settings.roster_offset_x,
            settings.roster_offset_y,
        ],
    )
    .map(|n| n as i32);
    let left = x + padding;
    let top = y + padding;
    let row_count = rows
        .len()
        .min(((screen_height - top - 12) / 11 - actions).max(0) as usize);
    if settings.roster_background {
        panel(
            paint.draw,
            [
                x,
                y,
                width + 2 * padding,
                12 + 11 * (row_count as i32 + actions) + 2 * padding,
            ],
            1.0,
        );
    }
    let count = format!(" ({})", rows.iter().filter(|row| row.active).count());
    let mut title = Text::literal("Party");
    title.style.color = Some("yellow".into());
    title.style.bold = Some(true);
    let mut suffix = Text::literal(&count);
    suffix.style.color = Some("gray".into());
    let title_width = paint.width(&format!("Party{count}")) + 5;
    text(
        paint.draw,
        title.append(suffix),
        left + (width - title_width) / 2,
        top,
        1.0,
    );
    let wave = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        % 2000) as f32
        / 2000.0;
    for (i, row) in rows.iter().take(row_count).enumerate() {
        let row_y = top + 12 + 11 * i as i32;
        if screen.is_some() && row.active {
            paint.target(
                [left, row_y, width, 11],
                Control::Member(row.key.into()),
                Some(format!("Click to manage {}", row.name)),
            );
        }
        let name_width = paint.width(row.name);
        let mark_width = if row.mark { 4 + paint.width("✓") } else { 0 };
        let face_x = left + (width - 10 - name_width - mark_width) / 2;
        if row.opacity <= 0.01 {
            continue;
        }
        if let Some(skin) = row.skin {
            let commands = [[8., 8.], [40., 8.]].map(|uv| GuiDraw::Blit {
                texture: skin.to_owned().into(),
                blend: Blend::Textured,
                x: face_x,
                y: row_y,
                w: 8,
                h: 8,
                uv,
                src: [8, 8],
                tex: [64, 64],
                color: alpha(
                    if row.dimmed { 0x80ffffff } else { 0xffffffff },
                    row.opacity,
                ),
            });
            let _ = paint.draw.gui_paint(&commands);
        }
        text(paint.draw, row.label(wave), face_x + 10, row_y, row.opacity);
        if row.mark {
            paint.draw.text(
                "✓",
                [(face_x + 14 + name_width) as f32, row_y as f32],
                0xff55ffff,
                true,
            );
        }
    }
    let mut panel_rect = None;
    if let Some(screen) = screen {
        let bottom = top + 12 + 11 * row_count as i32;
        paint.command([left, bottom, width, 11], &party, HudAction::Leave, true);
        if party.is_leader() {
            paint.command(
                [left, bottom + 11, width, 11],
                &party,
                HudAction::Disband,
                true,
            );
        }
        if let Some(row) = rows
            .iter()
            .find(|row| row.active && Some(row.key) == party.display.managed.as_deref())
        {
            let right = x + width + 2 * padding + 4;
            let panel_x = if right + 130 <= screen_width {
                right
            } else {
                (x - 134).max(0)
            };
            // At tighter GUI scales the left panel overlaps the upper
            // container edge and SkySoft's inventory buttons.
            let [menu_x, menu_y, menu_w, menu_h] = screen.rect.map(|n| n as i32);
            let panel_y = if panel_x < menu_x + menu_w + 6
                && panel_x + 130 > menu_x - 6
                && y < menu_y + menu_h
                && y + 43 > menu_y - 24
            {
                (menu_y - 24 - 43).max(0)
            } else {
                y
            };
            let bounds = [panel_x, panel_y, 130, 43];
            panel_rect = Some(bounds);
            let opacity = party.display.panel_fade.opacity();
            panel(paint.draw, bounds, opacity);
            let mut label = row.label(wave);
            label.style.bold = Some(true);
            if opacity > 0.01 {
                text(paint.draw, label, panel_x + 5, panel_y + 5, opacity);
            }
            paint.command(
                [panel_x + 5, panel_y + 16, 120, 11],
                &party,
                HudAction::Promote(row.key.into()),
                false,
            );
            paint.command(
                [panel_x + 5, panel_y + 27, 120, 11],
                &party,
                HudAction::Kick(row.key.into()),
                false,
            );
        }
    }
    if let Some((tip, mouse)) = paint.tip.zip(paint.mouse) {
        let _ = paint.draw.gui_tooltip(&[Text::literal(tip)], mouse);
    }
    if screen.is_some() {
        party.display.panel = panel_rect;
        party.display.hits = paint.hits;
    }
    let right_region = screen.map_or(viewport[0] / 2.0, |screen| screen.rect[0] + screen.rect[2]);
    if x as f32 + size[0] > right_region {
        (top + 12 + 11 * (row_count as i32 + actions) + padding + 4) as f32
    } else {
        4.0
    }
}
