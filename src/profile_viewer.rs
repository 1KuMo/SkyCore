// SPDX-License-Identifier: GPL-3.0-only
//! Read-only SkyBlock profile viewer using SkyProgression and SkyBlockPv's NEU theme.
use crate::{economy::coins, public_item_data, skysoft_hud_draw::HudDraw};
use mod_api::{
    ClientHost, DrawContext, GuiDraw, GuiEntityLook, GuiEntityView, GuiPlayerProfile, Identifier,
    ItemStack, Text,
};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const API: &str = "https://api.skyprogression.dev";
// Reference NEU window: 16:9 panel occupying 65% of the screen height.
const BODY: [f32; 4] = [0.0, 22.0, 582.0, 327.0];
const SIZE: [f32; 2] = [582.0, 371.0];
const TEXT: u32 = 0xfff0f0f0;
const MUTED: u32 = 0xffb5b5b5;
const ACCENT: u32 = 0xffcba5ee;
const GOLD: u32 = 0xffffce72;
const TABS: [(&str, &str); 13] = [
    ("General", "minecraft:player_head"),
    ("Combat", "minecraft:diamond_sword"),
    ("Inventory", "minecraft:chest"),
    ("Loadout", "minecraft:barrel"),
    ("Collections", "minecraft:item_frame"),
    ("Mining", "minecraft:diamond_pickaxe"),
    ("Fishing", "minecraft:fishing_rod"),
    ("Foraging", "minecraft:oak_wood"),
    ("Pets", "minecraft:bone"),
    ("Farming", "minecraft:wheat"),
    ("Museum", "minecraft:gold_block"),
    ("Chocolate Factory", "minecraft:cookie"),
    ("Rift", "minecraft:ender_eye"),
];
const FOOT_Y: f32 = 351.0;
const SEARCH: [f32; 4] = [482.0, FOOT_Y, 100.0, 18.0];
const SELECT: [f32; 4] = [0.0, FOOT_Y, 100.0, 18.0];
const STATUS: [f32; 4] = [233.0, 235.0, 116.0, 20.0];

type Rows = Vec<(String, String)>;
type Profiles = Arc<Vec<Profile>>;
type Response = Result<Profiles, &'static str>;
type CachedProfiles = (String, Instant, Profiles);
static CACHE: Mutex<Option<CachedProfiles>> = Mutex::new(None);
static SKILL_LEVELS: OnceLock<Value> = OnceLock::new();

struct Inventory {
    name: &'static str,
    items: Vec<Option<public_item_data::Item>>,
}

struct Profile {
    name: String,
    selected: bool,
    mode: &'static str,
    level: Option<u64>,
    overview: Rows,
    essence: Rows,
    skills: Rows,
    slayers: Rows,
    sections: [Rows; 13],
    inventories: Vec<Inventory>,
}

#[derive(Clone, Copy)]
enum Action {
    Profile(bool),
    SelectProfile(usize),
    ProfileMenu,
    Tab(usize),
    Page(bool),
    Search,
    Refresh,
}

pub(super) struct Viewer {
    player: String,
    request: Option<Receiver<Response>>,
    profiles: Profiles,
    error: Option<&'static str>,
    selected: usize,
    tab: usize,
    page: usize,
    profile_menu: bool,
    search: Option<String>,
    buttons: Vec<([f32; 4], Action)>,
}

pub(super) fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

impl Viewer {
    pub(super) fn new(player: String) -> Self {
        let cached = CACHE
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|(name, at, profiles)| {
                (name.eq_ignore_ascii_case(&player) && at.elapsed() < Duration::from_secs(120))
                    .then(|| Arc::clone(profiles))
            });
        let mut viewer = Self {
            player,
            request: None,
            profiles: Arc::new(Vec::new()),
            error: None,
            selected: 0,
            tab: 0,
            page: 0,
            profile_menu: false,
            search: None,
            buttons: Vec::new(),
        };
        if let Some(profiles) = cached {
            viewer.show(profiles);
        } else {
            viewer.request_profiles();
        }
        viewer
    }

    fn request_profiles(&mut self) {
        let (send, receive) = mpsc::channel();
        let name = self.player.clone();
        std::thread::spawn(move || {
            let result = fetch(&name).map(Arc::new);
            if let Ok(profiles) = &result {
                *CACHE.lock().unwrap() = Some((name, Instant::now(), Arc::clone(profiles)));
            }
            let _ = send.send(result);
        });
        self.request = Some(receive);
        self.error = None;
    }

    fn show(&mut self, profiles: Profiles) {
        self.selected = profiles.iter().position(|p| p.selected).unwrap_or_default();
        self.profiles = profiles;
        self.page = 0;
    }

    fn page_count(&self) -> usize {
        let Some(profile) = self.profiles.get(self.selected) else {
            return 1;
        };
        match self.tab {
            0 => 1,
            2 => profile.inventories.len().max(1),
            tab => profile.sections[tab].len().div_ceil(20).max(1),
        }
    }

    fn activate(&mut self, action: Action) {
        fn step(value: usize, forward: bool, count: usize) -> usize {
            if forward {
                (value + 1).min(count.saturating_sub(1))
            } else {
                value.saturating_sub(1)
            }
        }
        match action {
            Action::Profile(forward) => {
                let selected = step(self.selected, forward, self.profiles.len());
                if selected != self.selected {
                    self.selected = selected;
                    self.page = 0;
                }
            }
            Action::SelectProfile(selected) => {
                self.selected = selected;
                self.page = 0;
                self.profile_menu = false;
            }
            Action::ProfileMenu => self.profile_menu = !self.profile_menu,
            Action::Tab(tab) => {
                self.tab = tab;
                self.page = 0;
                self.profile_menu = false;
            }
            Action::Page(forward) => self.page = step(self.page, forward, self.page_count()),
            Action::Search => self.search = Some(String::new()),
            Action::Refresh if self.request.is_none() => self.request_profiles(),
            Action::Refresh => {}
        }
    }

    pub(super) fn click(&mut self, mouse: [f32; 2], button: i32) {
        if button == 0
            && let Some((_, action)) = self
                .buttons
                .iter()
                .rev()
                .find(|(rect, _)| contains(*rect, mouse))
        {
            self.activate(*action);
        }
    }

    pub(super) fn key(&mut self, key: &str) -> bool {
        if let Some(search) = &mut self.search {
            match key {
                "key.keyboard.escape" => self.search = None,
                "key.keyboard.backspace" => {
                    search.pop();
                }
                "key.keyboard.enter" if valid_name(search) => {
                    if let Some(player) = self.search.take() {
                        *self = Self::new(player);
                    }
                }
                _ => {}
            }
            return true;
        }
        let action = match key {
            "key.keyboard.escape" => return false,
            "key.keyboard.left" => Action::Profile(false),
            "key.keyboard.right" => Action::Profile(true),
            "key.keyboard.page.up" => Action::Page(false),
            "key.keyboard.page.down" => Action::Page(true),
            "key.keyboard.tab" => Action::Tab((self.tab + 1) % TABS.len()),
            _ => return true,
        };
        self.activate(action);
        true
    }

    pub(super) fn char_typed(&mut self, c: char) {
        if let Some(search) = &mut self.search
            && search.len() < 16
            && (c.is_ascii_alphanumeric() || c == '_')
        {
            search.push(c);
        }
    }

    pub(super) fn draw(
        &mut self,
        host: &dyn ClientHost,
        surface: &mut dyn DrawContext,
        mouse: [f32; 2],
    ) {
        if let Some(request) = &self.request {
            match request.try_recv() {
                Ok(Ok(profiles)) => {
                    self.show(profiles);
                    self.request = None;
                }
                Ok(Err(message)) => {
                    self.error = Some(message);
                    self.request = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("The profile request ended unexpectedly.");
                    self.request = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let screen = surface.size();
        if screen[0] <= 12.0 || screen[1] <= 12.0 {
            self.buttons.clear();
            return;
        }
        let scale = (screen[1] * 0.65 / BODY[3]).min((screen[0] - 12.0) / SIZE[0]);
        let at = [
            (screen[0] - SIZE[0] * scale) / 2.0,
            (screen[1] - BODY[3] * scale) / 2.0 - BODY[1] * scale,
        ];
        let local = std::array::from_fn(|i| (mouse[i] - at[i]) / scale);
        surface.blur_behind();
        surface.fill([0.0, 0.0, screen[0], screen[1]], 0x70000000);
        let mut draw = HudDraw::new(surface);
        crate::skysoft_hud::push(&mut draw, at, scale);
        self.buttons.clear();
        let mut buttons = Vec::new();
        slice(&mut draw, "buttons/normal", BODY);
        let mut tooltip: Vec<Text> = Vec::new();
        if let Some(profile) = self.profiles.get(self.selected) {
            for (index, (label, icon_id)) in TABS.iter().enumerate() {
                let selected = self.tab == index;
                let x = 20.0 + index as f32 * 22.0;
                let top = if selected { 0.0 } else { 3.0 };
                let hit = [x, top, 20.0, 22.0 - top];
                let hovered = contains(hit, local);
                let texture = match (selected, hovered) {
                    (true, true) => "tabs/top/selected_hovered",
                    (true, false) => "tabs/top/selected",
                    (false, true) => "tabs/top/hovered",
                    (false, false) => "tabs/top/normal",
                };
                // Only the part rising out of the window remains visible.
                sprite(
                    &mut draw,
                    texture,
                    [x, top, 20.0, 31.0],
                    Some([20, 31, 0, 0]),
                    22 - top as i32,
                );
                icon(host, &mut draw, icon_id, [x + 2.0, top + 5.0], 16.0);
                if hovered {
                    tooltip.push(Text::literal(*label));
                }
                buttons.push((hit, Action::Tab(index)));
            }
            match self.tab {
                0 => {
                    rows_card(
                        &mut draw,
                        [4.0, 31.0, 224.0, 132.0],
                        "Info",
                        &profile.overview,
                    );
                    sprite(
                        &mut draw,
                        "icon/item/clipboard",
                        [11.0, 36.0, 9.0, 9.0],
                        None,
                        9,
                    );
                    slice(&mut draw, "buttons/disabled", [233.0, 102.0, 116.0, 127.0]);
                    let model = GuiPlayerProfile::ByName(self.player.clone());
                    let view = GuiEntityView::new(
                        [239.0, 121.0, 343.0, 228.0],
                        50.0,
                        0.0625,
                        GuiEntityLook::At(local),
                    );
                    if draw.player_profile(&model, view).is_err() {
                        icon(
                            host,
                            &mut draw,
                            "minecraft:player_head",
                            [271.0, 151.0],
                            40.0,
                        );
                    }
                    portrait_name(&mut draw, &self.player, profile.level);
                    button(&mut draw, STATUS, "Refresh Profile", local);
                    buttons.push((STATUS, Action::Refresh));
                    badge_card(
                        host,
                        &mut draw,
                        [353.0, 31.0, 224.0, 93.0],
                        "Skills",
                        &profile.skills,
                        5,
                        local,
                        &mut tooltip,
                    );
                    badge_card(
                        host,
                        &mut draw,
                        [353.0, 133.0, 224.0, 51.0],
                        "Slayer",
                        &profile.slayers,
                        6,
                        local,
                        &mut tooltip,
                    );
                    badge_card(
                        host,
                        &mut draw,
                        [353.0, 193.0, 224.0, 71.0],
                        "Essence",
                        &profile.essence,
                        4,
                        local,
                        &mut tooltip,
                    );
                }
                2 => {
                    if let Some(inventory) = profile.inventories.get(self.page) {
                        if let Some(item) = inventory_grid(host, &mut draw, inventory, local) {
                            tooltip = vec![Text::literal(&item.name)];
                            tooltip.extend(
                                item.lore
                                    .iter()
                                    .take(12)
                                    .map(|line| Text::literal(clean(line, 100))),
                            );
                        }
                    } else {
                        centered(
                            &mut draw,
                            "Inventory API is unavailable for this profile.",
                            291.0,
                            174.0,
                            MUTED,
                        );
                    }
                }
                tab => {
                    let rows = &profile.sections[tab];
                    if let Some(rows) = rows.chunks(20).nth(self.page) {
                        let (left, right) = rows.split_at(rows.len().min(10));
                        rows_card(&mut draw, [8.0, 32.0, 278.0, 167.0], TABS[tab].0, left);
                        if !right.is_empty() {
                            rows_card(&mut draw, [296.0, 32.0, 278.0, 167.0], "Continued", right);
                        }
                    } else {
                        centered(
                            &mut draw,
                            "No public data for this section.",
                            291.0,
                            174.0,
                            MUTED,
                        );
                    }
                }
            }
            button(&mut draw, SELECT, "", local);
            let label = elide(
                &draw,
                &format!(
                    "{} {}",
                    if profile.selected { "✦" } else { "" },
                    profile.name
                ),
                77.0,
            );
            draw.text(&label, [5.0, FOOT_Y + 5.0], TEXT, true);
            draw.text(
                if self.profile_menu { "▴" } else { "▾" },
                [82.0, FOOT_Y + 5.0],
                MUTED,
                true,
            );
            buttons.push((SELECT, Action::ProfileMenu));
            if contains(SELECT, local) {
                tooltip = vec![Text::literal(profile.mode)];
            }
            centered(&mut draw, TABS[self.tab].0, 291.0, FOOT_Y + 6.0, MUTED);
            if self.page_count() > 1 {
                let label = format!("{}/{}", self.page + 1, self.page_count());
                centered(&mut draw, &label, 432.0, FOOT_Y + 6.0, MUTED);
                for (x, forward, available) in [
                    (385.0, false, self.page > 0),
                    (457.0, true, self.page + 1 < self.page_count()),
                ] {
                    if available {
                        let rect = [x, FOOT_Y, 18.0, 18.0];
                        button(&mut draw, rect, if forward { ">" } else { "<" }, local);
                        buttons.push((rect, Action::Page(forward)));
                    }
                }
            }
        } else {
            let message = self.error.unwrap_or(if self.request.is_some() {
                "Loading SkyBlock profiles…"
            } else {
                "No public SkyBlock profiles found."
            });
            centered(
                &mut draw,
                message,
                291.0,
                174.0,
                if self.error.is_some() { GOLD } else { TEXT },
            );
            centered(
                &mut draw,
                "The SkyCrypt link is available in chat.",
                291.0,
                194.0,
                MUTED,
            );
        }
        slice(
            &mut draw,
            if contains(SEARCH, local) || self.search.is_some() {
                "textbox/hovered"
            } else {
                "textbox/normal"
            },
            SEARCH,
        );
        let search = self
            .search
            .as_deref()
            .map_or_else(|| self.player.clone(), |typed| format!("{typed}_"));
        let search = elide(&draw, &search, 90.0);
        draw.text(
            &search,
            [487.0, FOOT_Y + 5.0],
            if self.search.is_some() { TEXT } else { MUTED },
            true,
        );
        buttons.push((SEARCH, Action::Search));
        if self.profile_menu {
            for (index, profile) in self.profiles.iter().enumerate() {
                let rect = [
                    0.0,
                    FOOT_Y - (self.profiles.len() - index) as f32 * 16.0,
                    100.0,
                    16.0,
                ];
                let label = elide(&draw, &profile.name, 88.0);
                button(&mut draw, rect, &label, local);
                buttons.push((rect, Action::SelectProfile(index)));
            }
        }
        crate::skysoft_hud::pop(&mut draw);
        drop(draw);
        if !tooltip.is_empty() {
            let _ = surface.gui_tooltip(&tooltip, mouse);
        }
        self.buttons
            .extend(buttons.into_iter().map(|([x, y, w, h], action)| {
                (
                    [at[0] + x * scale, at[1] + y * scale, w * scale, h * scale],
                    action,
                )
            }));
    }
}

fn contains([x, y, w, h]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    (x..x + w).contains(&mx) && (y..y + h).contains(&my)
}

fn frame(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], body: u32, border: u32) {
    draw.fill([x, y, w, h], border);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], body);
}

fn button(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], label: &str, mouse: [f32; 2]) {
    let rect = [x, y, w, h];
    slice(
        draw,
        if contains(rect, mouse) {
            "buttons/disabled"
        } else {
            "buttons/normal"
        },
        rect,
    );
    centered(draw, label, x + w / 2.0, y + (h - 8.0) / 2.0, TEXT);
}

fn slice(draw: &mut dyn DrawContext, name: &str, rect: [f32; 4]) {
    draw.gui_nine_slice(
        &format!("skyblock_core:gui/sprites/profile_neu/{name}"),
        rect,
        u32::MAX,
    );
}

fn sprite(
    draw: &mut dyn DrawContext,
    name: &str,
    [x, y, w, _]: [f32; 4],
    region: Option<[i32; 4]>,
    height: i32,
) {
    let _ = draw.gui_paint(&[GuiDraw::Sprite {
        sprite: format!("skyblock_core:profile_neu/{name}").into(),
        x: x as i32,
        y: y as i32,
        w: w as i32,
        h: height,
        region,
        color: u32::MAX,
        blend: mod_api::client::hud_layout::Blend::Textured,
    }]);
}

fn portrait_name(draw: &mut dyn DrawContext, name: &str, level: Option<u64>) {
    let level = level.map_or_else(|| "[—] ".into(), |level| format!("[{level}] "));
    let width = draw.text_width(&level);
    let x = 291.0 - (width + draw.text_width(name)) / 2.0;
    draw.text(&level, [x, 114.0], GOLD, true);
    draw.text(name, [x + width, 114.0], TEXT, true);
}

fn badge_card(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    [x, y, w, h]: [f32; 4],
    title: &str,
    rows: &Rows,
    columns: usize,
    mouse: [f32; 2],
    tooltip: &mut Vec<Text>,
) {
    slice(draw, "box/rounded_box_thin", [x, y, w, h]);
    slice(draw, "box/title", [x, y, w, 20.0]);
    centered(draw, title, x + w / 2.0, y + 6.0, TEXT);
    if rows.is_empty() {
        centered(draw, "No public data", x + w / 2.0, y + 30.0, MUTED);
    }
    let badge_width = if columns == 4 { 44.0 } else { 32.0 };
    for (row, entries) in rows
        .chunks(columns)
        .take(((h - 23.0) / 20.0) as usize)
        .enumerate()
    {
        let total = entries.len() as f32 * (badge_width + 3.0) - 3.0;
        for (i, (name, value)) in entries.iter().enumerate() {
            let rect = [
                x + (w - total) / 2.0 + i as f32 * (badge_width + 3.0),
                y + 26.0 + row as f32 * 20.0,
                badge_width,
                15.0,
            ];
            slice(draw, "box/rounded_box_thin", rect);
            let material = match name.as_str() {
                "Farming" => "minecraft:wheat",
                "Mining" => "minecraft:diamond_pickaxe",
                "Combat" => "minecraft:diamond_sword",
                "Foraging" => "minecraft:oak_sapling",
                "Fishing" => "minecraft:fishing_rod",
                "Enchanting" => "minecraft:enchanting_table",
                "Alchemy" => "minecraft:brewing_stand",
                "Carpentry" => "minecraft:crafting_table",
                "Runecrafting" => "minecraft:magma_cream",
                "Taming" => "minecraft:bone",
                "Hunting" => "minecraft:lead",
                "Zombie" => "minecraft:rotten_flesh",
                "Spider" => "minecraft:spider_eye",
                "Wolf" => "minecraft:bone",
                "Enderman" => "minecraft:ender_pearl",
                "Blaze" => "minecraft:blaze_powder",
                "Vampire" => "minecraft:redstone",
                "Diamond" => "minecraft:diamond",
                "Gold" => "minecraft:gold_ingot",
                "Ice" => "minecraft:ice",
                "Crimson" => "minecraft:magma_cream",
                "Dragon" => "minecraft:dragon_breath",
                "Wither" => "minecraft:coal",
                "Undead" => "minecraft:skeleton_skull",
                _ => "minecraft:experience_bottle",
            };
            icon(host, draw, material, [rect[0] + 2.0, rect[1] + 2.0], 11.0);
            let short = if let Some((level, _)) = value.split_once(" · ") {
                level.trim_start_matches("Lv ").to_owned()
            } else if let Ok(n) = value.replace(',', "").parse::<f64>()
                && n >= 1_000.0
            {
                format!("{:.1}K", n / 1_000.0)
            } else {
                value.to_owned()
            };
            let short = elide(draw, &short, badge_width - 16.0);
            draw.text(&short, [rect[0] + 14.0, rect[1] + 4.0], MUTED, true);
            if contains(rect, mouse) {
                *tooltip = vec![Text::literal(name), Text::literal(value)];
            }
        }
    }
}

fn icon(host: &dyn ClientHost, draw: &mut dyn DrawContext, id: &str, at: [f32; 2], size: f32) {
    if let Ok(id) = Identifier::parse(id)
        && let Some(key) = host.item_key(&id)
    {
        draw.item_stack(&ItemStack::of(key), at, size);
    }
}

fn centered(draw: &mut dyn DrawContext, text: &str, x: f32, y: f32, color: u32) {
    draw.text(text, [x - draw.text_width(text) / 2.0, y], color, true);
}

fn rows_card(
    draw: &mut dyn DrawContext,
    [x, y, w, h]: [f32; 4],
    title: &str,
    rows: &[(String, String)],
) {
    slice(draw, "box/rounded_box_thin", [x, y, w, h]);
    slice(draw, "box/title", [x, y, w, 20.0]);
    centered(draw, title, x + w / 2.0, y + 6.0, TEXT);
    if rows.is_empty() {
        centered(draw, "No public data", x + w / 2.0, y + 34.0, MUTED);
    }
    for (i, (name, value)) in rows.iter().take(10).enumerate() {
        let row = y + 26.0 + i as f32 * 11.0;
        let label = elide(draw, &format!("{name}: {value}"), w - 20.0);
        let left = if title == "Info" { x + 49.0 } else { x + 10.0 };
        draw.text(&label, [left, row], MUTED, true);
    }
}

fn elide(draw: &dyn DrawContext, text: &str, width: f32) -> String {
    if draw.text_width(text) <= width {
        return text.to_owned();
    }
    let mut shortened = text.to_owned();
    while shortened.pop().is_some() {
        if draw.text_width(&shortened) + draw.text_width("…") <= width {
            return shortened + "…";
        }
    }
    String::new()
}

fn inventory_grid<'a>(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    inventory: &'a Inventory,
    mouse: [f32; 2],
) -> Option<&'a public_item_data::Item> {
    centered(draw, inventory.name, 291.0, 57.0, ACCENT);
    let mut hovered = None;
    for (i, item) in inventory.items.iter().take(54).enumerate() {
        let rect = [
            183.0 + (i % 9) as f32 * 24.0,
            74.0 + (i / 9) as f32 * 24.0,
            23.0,
            23.0,
        ];
        let active = contains(rect, mouse);
        frame(
            draw,
            rect,
            if active { 0xff493b50 } else { 0xff302c33 },
            0xff58505d,
        );
        if let Some(item) = item {
            icon(
                host,
                draw,
                item.material
                    .as_deref()
                    .unwrap_or_else(|| legacy_icon(item.legacy_material)),
                [rect[0] + 3.0, rect[1] + 3.0],
                17.0,
            );
            if active {
                hovered = Some(item);
            }
        }
    }
    hovered
}

fn legacy_icon(id: Option<i64>) -> &'static str {
    match id {
        Some(261) => "minecraft:bow",
        Some(267 | 272 | 276 | 283) => "minecraft:diamond_sword",
        Some(257 | 274 | 278 | 285) => "minecraft:diamond_pickaxe",
        Some(298 | 302 | 306 | 310 | 314) => "minecraft:leather_helmet",
        Some(299 | 303 | 307 | 311 | 315) => "minecraft:leather_chestplate",
        Some(300 | 304 | 308 | 312 | 316) => "minecraft:leather_leggings",
        Some(301 | 305 | 309 | 313 | 317) => "minecraft:leather_boots",
        Some(397) => "minecraft:player_head",
        Some(403) => "minecraft:enchanted_book",
        _ => "minecraft:paper",
    }
}

fn fetch(player: &str) -> Result<Vec<Profile>, &'static str> {
    let config = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .build();
    let agent: ureq::Agent = config.into();
    let mut account = agent
        .get(&format!(
            "https://api.mojang.com/users/profiles/minecraft/{player}"
        ))
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(404) => "Minecraft player not found.",
            _ => "Could not resolve this Minecraft player right now.",
        })?;
    let account = read(account.body_mut(), 4096)?;
    let uuid = account["id"]
        .as_str()
        .filter(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Minecraft player not found.")?;
    let mut response = agent
        .get(&format!("{API}/profile"))
        .header("User-Agent", "SkyCore Profile Viewer/0.1")
        .query("uuid", uuid)
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(404) => "No public SkyBlock profiles found.",
            ureq::Error::StatusCode(429) => {
                "SkyProgression is rate-limiting lookups. Try again later."
            }
            _ => "SkyProgression profiles are temporarily unavailable.",
        })?;
    let data = read(response.body_mut(), 16 * 1024 * 1024)?;
    if data["success"].as_bool() != Some(true) {
        return Err("SkyProgression could not load the profiles.");
    }
    if SKILL_LEVELS.get().is_none()
        && let Ok(mut response) = agent
            .get("https://api.hypixel.net/v2/resources/skyblock/skills")
            .call()
        && let Ok(data) = read(response.body_mut(), 2 * 1024 * 1024)
        && data["skills"].is_object()
    {
        let _ = SKILL_LEVELS.set(data);
    }
    Ok(profiles(
        &data,
        uuid,
        SKILL_LEVELS.get().unwrap_or(&Value::Null),
    ))
}

fn read(body: &mut ureq::Body, limit: u64) -> Result<Value, &'static str> {
    let bytes = body
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| "Could not read the profile response.")?;
    serde_json::from_slice(&bytes).map_err(|_| "Invalid profile response.")
}

fn clean(s: &str, limit: usize) -> String {
    crate::clean_zone_text(s)
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
}

fn human(s: &str) -> String {
    clean(s, 48)
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

fn add(rows: &mut Rows, label: &str, value: &Value, suffix: &str) {
    if let Some(n) = number(value) {
        rows.push((label.to_owned(), format!("{}{suffix}", coins(n))));
    }
}

fn skill_rows(member: &Value, levels: &Value) -> Rows {
    let mut rows = Vec::new();
    for (key, xp) in member["player_data"]["experience"]
        .as_object()
        .into_iter()
        .flatten()
    {
        if let Some(skill) = key.strip_prefix("SKILL_")
            && skill.bytes().all(|c| c.is_ascii_uppercase())
            && let Some(xp) = number(xp)
        {
            let level = levels["skills"][skill]["levels"].as_array().map(|levels| {
                levels
                    .iter()
                    .filter(|level| {
                        number(&level["totalExpRequired"]).is_some_and(|required| xp >= required)
                    })
                    .filter_map(|level| level["level"].as_u64())
                    .max()
                    .unwrap_or(0)
            });
            let value = level.map_or_else(
                || format!("{} XP", coins(xp)),
                |level| format!("Lv {level} · {} XP", coins(xp)),
            );
            rows.push((human(skill), value));
        }
    }
    rows
}

fn dungeon_rows(member: &Value) -> Rows {
    let dungeons = &member["dungeons"];
    let normal = &dungeons["dungeon_types"]["catacombs"];
    let master = &dungeons["dungeon_types"]["master_catacombs"];
    let mut rows = Vec::new();
    add(&mut rows, "Catacombs", &normal["experience"], " XP");
    for (class, stats) in dungeons["player_classes"].as_object().into_iter().flatten() {
        add(&mut rows, &human(class), &stats["experience"], " XP");
    }
    for (prefix, dungeon) in [("F", normal), ("M", master)] {
        for floor in 1..=7 {
            add(
                &mut rows,
                &format!("{prefix}{floor} completions"),
                &dungeon["tier_completions"][floor.to_string()],
                "",
            );
        }
    }
    rows
}

fn profiles(data: &Value, uuid: &str, levels: &Value) -> Vec<Profile> {
    data["profiles"]
        .as_array()
        .into_iter()
        .flatten()
        .take(20)
        .filter_map(|profile| {
            let member = profile["members"].get(uuid).filter(|m| m.is_object())?;
            let mode = match profile["game_mode"].as_str() {
                Some("ironman") => "Ironman",
                Some("bingo") => "Bingo",
                Some("island") => "Stranded",
                _ => "Classic",
            };
            let level = member["leveling"]["experience"].as_u64().map(|xp| xp / 100);
            let mut overview = Vec::new();
            add(
                &mut overview,
                "Purse",
                &member["currencies"]["coin_purse"],
                "",
            );
            add(&mut overview, "Bank", &profile["banking"]["balance"], "");
            if let Some(level) = level {
                overview.push(("SkyBlock Level".into(), level.to_string()));
            }
            add(
                &mut overview,
                "Fairy Souls",
                &member["fairy_soul"]["total_collected"],
                "",
            );
            add(
                &mut overview,
                "Magical Power",
                &member["accessory_bag_storage"]["highest_magical_power"],
                "",
            );
            add(
                &mut overview,
                "Catacombs",
                &member["dungeons"]["dungeon_types"]["catacombs"]["experience"],
                " XP",
            );
            let mut essence = Vec::new();
            for (name, value) in member["currencies"]["essence"]
                .as_object()
                .into_iter()
                .flatten()
            {
                add(&mut essence, &human(name), &value["current"], "");
            }
            let mut slayers = Vec::new();
            for (name, value) in member["slayer"]["slayer_bosses"]
                .as_object()
                .into_iter()
                .flatten()
            {
                let Some(xp) = number(&value["xp"]) else {
                    continue;
                };
                let achieved = value["claimed_levels"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, claimed)| claimed.as_bool() == Some(true))
                    .filter_map(|(key, _)| {
                        key.strip_prefix("level_")?
                            .split('_')
                            .next()?
                            .parse::<u8>()
                            .ok()
                    })
                    .max();
                let text = achieved.map_or_else(
                    || format!("{} XP", coins(xp)),
                    |level| format!("Lv {level} · {} XP", coins(xp)),
                );
                slayers.push((human(name), text));
            }
            let mut pets = Vec::new();
            for pet in member["pets_data"]["pets"]
                .as_array()
                .into_iter()
                .flatten()
                .take(250)
            {
                if let Some(name) = pet["type"].as_str() {
                    let tier = human(pet["tier"].as_str().unwrap_or("Unknown"));
                    let status = if pet["active"].as_bool() == Some(true) {
                        " · Active"
                    } else {
                        ""
                    };
                    pets.push((human(name), format!("{tier}{status}")));
                }
            }
            let collections = member["collection"]
                .as_object()
                .into_iter()
                .flatten()
                .take(512)
                .filter_map(|(name, value)| Some((human(name), coins(number(value)?))))
                .collect();
            let inventories: Vec<_> = [
                ("Inventory", "inv_contents"),
                ("Armor", "inv_armor"),
                ("Equipment", "equipment_contents"),
                ("Ender Chest", "ender_chest_contents"),
                ("Personal Vault", "personal_vault_contents"),
            ]
            .into_iter()
            .filter_map(|(name, key)| {
                let mut items = public_item_data::decode(&member["inventory"][key])?;
                if items.is_empty() {
                    return None;
                }
                for item in items.iter_mut().flatten() {
                    item.name = clean(&item.name, 70);
                }
                Some(Inventory { name, items })
            })
            .collect();
            let skills = skill_rows(member, levels);
            let section_skill = |name| {
                skills
                    .iter()
                    .filter(|(skill, _)| skill == name)
                    .cloned()
                    .collect::<Rows>()
            };
            let equipment = inventories
                .iter()
                .filter(|inventory| matches!(inventory.name, "Armor" | "Equipment"))
                .flat_map(|inventory| {
                    inventory
                        .items
                        .iter()
                        .flatten()
                        .map(|item| (inventory.name.to_owned(), item.name.clone()))
                })
                .collect();
            let mut combat = dungeon_rows(member);
            combat.extend(slayers.iter().cloned());
            let mut farming = section_skill("Farming");
            add(
                &mut farming,
                "Garden XP",
                &member["garden_player_data"]["experience"],
                "",
            );
            let mut chocolate = Rows::new();
            let factory = &member["events"]["easter"]["chocolate_factory"];
            add(&mut chocolate, "Chocolate", &factory["chocolate"], "");
            add(
                &mut chocolate,
                "Chocolate since prestige",
                &factory["chocolate_since_prestige"],
                "",
            );
            let mut rift = Rows::new();
            add(&mut rift, "Motes", &member["currencies"]["motes_purse"], "");
            add(&mut rift, "Rift visits", &member["rift"]["visits"], "");
            let sections = [
                Rows::new(),
                combat,
                Rows::new(),
                equipment,
                collections,
                section_skill("Mining"),
                section_skill("Fishing"),
                section_skill("Foraging"),
                pets,
                farming,
                Rows::new(),
                chocolate,
                rift,
            ];
            Some(Profile {
                name: clean(profile["cute_name"].as_str().unwrap_or("Unknown"), 20),
                selected: profile["selected"].as_bool() == Some(true),
                mode,
                level,
                overview,
                essence,
                skills,
                slayers,
                sections,
                inventories,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_profiles_keep_selected_profile_and_missing_fields() {
        let data = serde_json::json!({"success": true, "profiles": [
            {"cute_name": "Apple", "members": {"other": {}}},
            {"cute_name": "Pear", "selected": true, "game_mode": "ironman", "members": {"player": {
                "leveling": {"experience": 245},
                "player_data": {"experience": {"SKILL_MINING": 175, "SKILL_FORAGING_extra_level_cap": 3}},
                "dungeons": {"dungeon_types": {"master_catacombs": {"tier_completions": {"7": 51}}}}
            }}},
            {"cute_name": "Peach", "members": {"player": {}}}
        ]});
        let levels = serde_json::json!({"skills": {"MINING": {"levels": [
            {"level": 1, "totalExpRequired": 50}, {"level": 2, "totalExpRequired": 175}
        ]}}});
        let result = profiles(&data, "player", &levels);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].name, "Pear");
        assert!(result[0].selected);
        assert_eq!(result[0].mode, "Ironman");
        assert_eq!(result[0].level, Some(2));
        assert_eq!(
            result[0].skills,
            [("Mining".into(), "Lv 2 · 175 XP".into())]
        );
        assert_eq!(
            result[0].sections[1],
            [("M7 completions".into(), "51".into())]
        );
        assert!(result[1].overview.is_empty());
        assert!(result[1].inventories.is_empty());
    }
}
