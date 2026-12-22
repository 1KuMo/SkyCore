// SPDX-License-Identifier: GPL-3.0-only
//! Read-only SkyBlock profile viewer using SkyProgression and SkyBlockPv's NEU theme.
use crate::{
    economy::{Market, coins},
    public_item_data,
    skysoft_hud_draw::HudDraw,
};
use mod_api::{
    ClientHost, DrawContext, GuiDraw, GuiEntityLook, GuiEntityView, GuiPlayerProfile, Identifier,
    ItemStack, Text,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

mod bestiary;
mod panels;
mod pets;
mod trees;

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
const COMBAT_TABS: [&str; 4] = ["Dungeons", "Bestiary", "Crimson Isle", "Kills and Deaths"];
const SKILL_ORDER: [&str; 12] = [
    "COMBAT",
    "FARMING",
    "FISHING",
    "MINING",
    "FORAGING",
    "ENCHANTING",
    "ALCHEMY",
    "HUNTING",
    "CARPENTRY",
    "RUNECRAFTING",
    "TAMING",
    "SOCIAL",
];
const ESSENCE_ORDER: [&str; 12] = [
    "WITHER",
    "SPIDER",
    "UNDEAD",
    "DRAGON",
    "GOLD",
    "DIAMOND",
    "ICE",
    "CRIMSON",
    "FORAGING",
    "FOSSIL",
    "SAFARI",
    "SUN_GECKO",
];
const COLLECTION_TABS: [(&str, &str, &str); 7] = [
    ("FARMING", "Farming", "minecraft:golden_hoe"),
    ("MINING", "Mining", "minecraft:stone_pickaxe"),
    ("COMBAT", "Combat", "minecraft:stone_sword"),
    ("FORAGING", "Foraging", "minecraft:jungle_sapling"),
    ("FISHING", "Fishing", "minecraft:fishing_rod"),
    ("RIFT", "Rift", "minecraft:mycelium"),
    ("MINION", "Minions", "minecraft:snowball"),
];
const FOOT_Y: f32 = 351.0;
const SEARCH: [f32; 4] = [482.0, FOOT_Y, 100.0, 20.0];
const SELECT: [f32; 4] = [0.0, FOOT_Y, 100.0, 20.0];
const STATUS: [f32; 4] = [233.0, 235.0, 116.0, 20.0];

type Rows = Vec<(String, String)>;
type Profiles = Arc<Vec<Profile>>;
type Response = Result<Profiles, &'static str>;
type CachedProfiles = (String, Instant, Profiles);
type Valuation = ((u64, [bool; 3]), usize, Worth);
static CACHE: Mutex<Option<CachedProfiles>> = Mutex::new(None);
static SKILL_LEVELS: OnceLock<Value> = OnceLock::new();
static COLLECTION_DEFINITIONS: OnceLock<Value> = OnceLock::new();
static LAST_TAB: Mutex<usize> = Mutex::new(0);

fn neu_reference() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/skyblock_core/pv_neu_reference.json"))
            .expect("SkyBlockPv NEU reference data")
    })
}

#[derive(Default)]
struct Worth {
    sources: BTreeMap<&'static str, f64>,
    unpriced: usize,
}

impl Worth {
    fn total(&self) -> Option<f64> {
        self.sources.values().copied().reduce(|a, b| a + b)
    }
}

struct Inventory {
    name: String,
    category: &'static str,
    items: Vec<Option<public_item_data::Item>>,
    equipped_set: Option<usize>,
    first_set: Option<usize>,
}

struct Profile {
    name: String,
    selected: bool,
    mode: &'static str,
    level: Option<u64>,
    overview: Rows,
    bank_history: Vec<String>,
    liquid_coins: Option<f64>,
    sacks: Vec<(String, f64)>,
    essence: Rows,
    skills: Rows,
    slayers: Rows,
    sections: [Rows; 13],
    combat: [Rows; 4],
    bestiary: bestiary::Bestiary,
    collections: [Rows; 7],
    pets: Vec<pets::Pet>,
    inventories: Vec<Inventory>,
    mining_gear: [Vec<(usize, usize)>; 3],
    rift_inventories: Vec<Inventory>,
    panels: panels::Panels,
    badge_details: HashMap<String, Vec<String>>,
    skin: Option<String>,
}

#[derive(Clone, Copy)]
enum Action {
    Profile(bool),
    SelectProfile(usize),
    ProfileMenu,
    Tab(usize),
    Page(bool),
    SelectPage(usize),
    Combat(usize),
    Collection(usize),
    Loadout(usize),
    SkillTree(bool),
    TreePreset(usize),
    Pet(usize),
    Search,
    Refresh,
    ClearCache,
}

pub(super) struct Viewer {
    player: String,
    request: Option<Receiver<Response>>,
    profiles: Profiles,
    error: Option<&'static str>,
    selected: usize,
    tab: usize,
    combat_tab: usize,
    collection_tab: usize,
    loadout: usize,
    skill_tree: bool,
    tree_preset: Option<usize>,
    page: usize,
    profile_menu: bool,
    search: Option<String>,
    valuation: Option<Valuation>,
    heads: HashMap<String, Option<ItemStack>>,
    pet_view: pets::View,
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
            tab: *LAST_TAB.lock().unwrap(),
            combat_tab: 0,
            collection_tab: 0,
            loadout: 0,
            skill_tree: false,
            tree_preset: None,
            page: 0,
            profile_menu: false,
            search: None,
            valuation: None,
            heads: HashMap::new(),
            pet_view: pets::View::default(),
            buttons: Vec::new(),
        };
        if let Some(profiles) = cached {
            viewer.show(profiles);
        } else {
            viewer.request_profiles(false);
        }
        viewer
    }

    fn request_profiles(&mut self, fresh: bool) {
        let (send, receive) = mpsc::channel();
        let name = self.player.clone();
        std::thread::spawn(move || {
            let result = fetch(&name, fresh).map(Arc::new);
            if let Ok(profiles) = &result {
                *CACHE.lock().unwrap() = Some((name, Instant::now(), Arc::clone(profiles)));
            }
            let _ = send.send(result);
        });
        self.request = Some(receive);
        self.error = None;
    }

    fn show(&mut self, profiles: Profiles) {
        let name = self.profiles.get(self.selected).map(|p| p.name.as_str());
        self.selected = name
            .and_then(|name| profiles.iter().position(|p| p.name == name))
            .or_else(|| profiles.iter().position(|p| p.selected))
            .unwrap_or_default();
        self.profiles = profiles;
        self.page = 0;
        self.valuation = None;
        self.heads.clear();
        self.pet_view = pets::View::default();
        self.loadout = 0;
        self.tree_preset = None;
        self.normalize_tab();
    }

    fn tab_available(&self, tab: usize) -> bool {
        !matches!(tab, 10 | 12)
            || self
                .profiles
                .get(self.selected)
                .is_none_or(|profile| profile.mode != "Stranded")
    }

    fn normalize_tab(&mut self) {
        if !self.tab_available(self.tab) {
            self.tab = 0;
        }
        if matches!(self.combat_tab, 0 | 2)
            && self
                .profiles
                .get(self.selected)
                .is_some_and(|profile| profile.mode == "Stranded")
        {
            self.combat_tab = 1;
        }
    }

    fn page_count(&self) -> usize {
        let Some(profile) = self.profiles.get(self.selected) else {
            return 1;
        };
        match self.tab {
            0 => 1,
            1 if self.combat_tab == 1 => bestiary::pages(),
            1 if self.combat_tab != 0 => profile.combat[self.combat_tab].len().div_ceil(20).max(1),
            1 => 1,
            4 if self.collection_tab != 0 || !profile.collections[0].is_empty() => profile
                .collections[self.collection_tab]
                .len()
                .div_ceil(20)
                .max(1),
            2 | 3 | 8 | 12 => 1,
            5 | 6 | 7 | 9 | 11 => profile.panels.pages(self.tab),
            tab => profile.sections[tab].len().div_ceil(20).max(1),
        }
    }

    fn inventory_navigation(&self) -> Option<(usize, usize)> {
        let profile = self.profiles.get(self.selected)?;
        let (inventories, offset) = match self.tab {
            2 => (&profile.inventories, 0),
            12 if self.page != 0 => (&profile.rift_inventories, 1),
            _ => return None,
        };
        let index = self.page - offset;
        let category = inventories.get(index)?.category;
        let start = inventories[..index]
            .iter()
            .rposition(|page| page.category != category)
            .map_or(0, |previous| previous + 1);
        let end = index
            + inventories[index..]
                .iter()
                .take_while(|page| page.category == category)
                .count();
        Some((start + offset, end + offset))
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
                    self.pet_view = pets::View::default();
                    self.loadout = 0;
                    self.tree_preset = None;
                    self.normalize_tab();
                }
            }
            Action::SelectProfile(selected) => {
                self.selected = selected;
                self.page = 0;
                self.profile_menu = false;
                self.pet_view = pets::View::default();
                self.loadout = 0;
                self.tree_preset = None;
                self.normalize_tab();
            }
            Action::ProfileMenu => self.profile_menu = !self.profile_menu,
            Action::Tab(tab) => {
                self.tab = tab;
                *LAST_TAB.lock().unwrap() = tab;
                self.page = 0;
                self.profile_menu = false;
                self.skill_tree = false;
                self.tree_preset = None;
            }
            Action::Page(forward) => {
                if let Some((start, end)) = self.inventory_navigation() {
                    self.page = start + step(self.page - start, forward, end - start);
                } else {
                    self.page = step(self.page, forward, self.page_count());
                }
            }
            Action::SelectPage(page) => self.page = page,
            Action::Combat(category) => {
                self.combat_tab = category;
                self.page = 0;
            }
            Action::Collection(category) => {
                self.collection_tab = category;
                self.page = 0;
            }
            Action::Loadout(slot) => self.loadout = slot,
            Action::SkillTree(open) => self.skill_tree = open,
            Action::TreePreset(slot) => self.tree_preset = Some(slot),
            Action::Pet(index) => self.pet_view.select(index),
            Action::Search => self.search = Some(String::new()),
            Action::Refresh if self.request.is_none() => self.request_profiles(true),
            Action::Refresh => {}
            Action::ClearCache if self.request.is_none() => *CACHE.lock().unwrap() = None,
            Action::ClearCache => {}
        }
    }

    pub(super) fn click(&mut self, mouse: [f32; 2], button: i32) {
        if button == 0 && self.tab == 8 && self.pet_view.press_scrollbar(mouse) {
            return;
        }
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

    pub(super) fn scroll(&mut self, mouse: [f32; 2], amount: f64) {
        if self.tab == 8 {
            self.pet_view.scroll(mouse, amount);
        }
    }

    pub(super) fn mouse_dragged(&mut self, mouse: [f32; 2]) {
        if self.tab == 8 {
            self.pet_view.drag(mouse);
        }
    }

    pub(super) fn mouse_released(&mut self) {
        self.pet_view.release();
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
            "key.keyboard.tab" => Action::Tab(
                (1..=TABS.len())
                    .map(|step| (self.tab + step) % TABS.len())
                    .find(|&tab| self.tab_available(tab))
                    .unwrap_or(0),
            ),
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
        market: &Market,
        enchant_colors: bool,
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
        let scale = (screen[1] * 0.65 / BODY[3]).min((screen[0] - 12.0) / (SIZE[0] + 44.0));
        let at = [
            (screen[0] - SIZE[0] * scale) / 2.0,
            (screen[1] - BODY[3] * scale) / 2.0 - BODY[1] * scale,
        ];
        let local = std::array::from_fn(|i| (mouse[i] - at[i]) / scale);
        surface.blur_behind();
        surface.fill([0.0, 0.0, screen[0], screen[1]], 0x70000000);
        let mut draw = HudDraw::new(surface);
        self.buttons.clear();
        let mut tooltip: Vec<Text> = Vec::new();
        for (i, (action, label)) in [
            (Action::Refresh, "Refresh Profile"),
            (Action::ClearCache, "Clear Cache"),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = [6.0 + i as f32 * 88.0, 6.0, 84.0, 18.0];
            button(&mut draw, rect, label, mouse);
            if self.request.is_none() {
                self.buttons.push((rect, action));
            }
            if i == 0 && contains(rect, mouse) {
                if self.request.is_some() {
                    tooltip.push(Text::literal("Loading public profile…"));
                } else if let Some(error) = self.error {
                    tooltip.push(Text::literal(error));
                }
            }
        }
        crate::skysoft_hud::push(&mut draw, at, scale);
        let mut buttons = Vec::new();
        slice(&mut draw, "buttons/normal", BODY);
        if let Some(profile) = self.profiles.get(self.selected) {
            let mut tab_x = 20.0;
            for (index, (label, icon_id)) in TABS.iter().enumerate() {
                if profile.mode == "Stranded" && matches!(index, 10 | 12) {
                    continue;
                }
                let selected = self.tab == index;
                let x = tab_x;
                tab_x += 22.0;
                let top = 0.0;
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
                let texture = match index {
                    0 => profile.skin.as_deref(),
                    11 => neu_reference()["skulls"]["chocolate_factory"].as_str(),
                    12 => neu_reference()["skulls"]["rift"].as_str(),
                    _ => None,
                };
                reference_icon(
                    host,
                    &mut draw,
                    &mut self.heads,
                    texture,
                    icon_id,
                    [x + 2.0, if selected { 4.0 } else { 5.0 }],
                    16.0,
                );
                if hovered {
                    tooltip.push(Text::literal(*label));
                }
                buttons.push((hit, Action::Tab(index)));
            }
            match self.tab {
                0 => {
                    let mut overview = profile.overview.clone();
                    let stamp = market.price_stamp();
                    if self.valuation.as_ref().is_none_or(|(prices, index, _)| {
                        *prices != stamp || *index != self.selected
                    }) {
                        self.valuation = Some((
                            stamp,
                            self.selected,
                            visible_inventory_value(profile, market),
                        ));
                    }
                    let worth = self.valuation.as_ref().map(|(_, _, value)| value);
                    overview.push((
                        "Net Worth".into(),
                        worth.and_then(Worth::total).map_or_else(
                            || "Unavailable".into(),
                            |value| format!("~{}", compact_number(value)),
                        ),
                    ));
                    let info_height = 32.0 + overview.len() as f32 * 11.0;
                    rows_card(
                        &mut draw,
                        [4.0, 31.0, 224.0, info_height],
                        "Info",
                        &overview,
                    );
                    if let Some((label, value)) = overview
                        .iter()
                        .enumerate()
                        .find(|(i, _)| {
                            contains([11.0, 56.0 + *i as f32 * 11.0, 208.0, 11.0], local)
                        })
                        .map(|(_, row)| row)
                    {
                        tooltip = vec![Text::literal(format!("{label}: {value}"))];
                        if label == "Net Worth" {
                            if let Some(worth) = worth {
                                for (&source, &value) in &worth.sources {
                                    tooltip
                                        .push(Text::literal(format!("{source}: {}", coins(value))));
                                }
                                if let Some(cookies) = worth
                                    .total()
                                    .zip(market.replacement("BOOSTER_COOKIE"))
                                    .filter(|(_, price)| {
                                        *price > 0.0 && !market.replacement_stale("BOOSTER_COOKIE")
                                    })
                                    .map(|(value, price)| value / price)
                                {
                                    tooltip.push(Text::literal(format!(
                                        "Booster Cookies: {}",
                                        coins(cookies.round())
                                    )));
                                }
                                tooltip.push(Text::literal(format!(
                                    "Entries without a usable price: {}",
                                    worth.unpriced
                                )));
                            }
                            tooltip
                                .push(Text::literal("Partial estimate · Museum data unavailable"));
                        } else if label == "Bank" {
                            tooltip.extend(profile.bank_history.iter().take(7).map(Text::literal));
                        }
                    }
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
                    slice(&mut draw, "buttons/disabled", STATUS);
                    centered(&mut draw, "Load Status", 291.0, STATUS[1] + 6.0, MUTED);
                    if contains(STATUS, local) {
                        tooltip = vec![Text::literal(
                            "Online status is unavailable from the public profile service.",
                        )];
                    }
                    badge_card(
                        host,
                        &mut draw,
                        [353.0, 31.0, 224.0, 92.0],
                        "Skills",
                        &profile.skills,
                        5,
                        local,
                        &mut tooltip,
                        &profile.badge_details,
                        &mut self.heads,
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
                        &profile.badge_details,
                        &mut self.heads,
                    );
                    badge_card(
                        host,
                        &mut draw,
                        [
                            353.0,
                            193.0,
                            224.0,
                            29.0 + 21.0 * profile.essence.len().div_ceil(4).max(1) as f32,
                        ],
                        "Essence",
                        &profile.essence,
                        4,
                        local,
                        &mut tooltip,
                        &profile.badge_details,
                        &mut self.heads,
                    );
                }
                2 | 12 if self.tab == 2 || self.page > 0 => {
                    let (inventories, first_page) = if self.tab == 12 {
                        (&profile.rift_inventories, 1)
                    } else {
                        (&profile.inventories, 0)
                    };
                    if let Some(inventory) = inventories.get(self.page - first_page) {
                        let mut category = "";
                        let mut menu_y = 42.0;
                        if self.tab == 12 {
                            let rect = category_tab(
                                host,
                                &mut draw,
                                menu_y,
                                "minecraft:ender_eye",
                                false,
                                local,
                            );
                            if contains(rect, local) {
                                tooltip = vec![Text::literal("Rift Overview")];
                            }
                            buttons.push((rect, Action::SelectPage(0)));
                            menu_y += 22.0;
                        }
                        for (index, page) in inventories.iter().enumerate() {
                            if page.category == category {
                                continue;
                            }
                            category = page.category;
                            let rect = category_tab(
                                host,
                                &mut draw,
                                menu_y,
                                inventory_icon(category),
                                category == inventory.category,
                                local,
                            );
                            if contains(rect, local) {
                                tooltip = vec![Text::literal(category)];
                            }
                            buttons.push((rect, Action::SelectPage(index + first_page)));
                            menu_y += 22.0;
                        }
                        centered(&mut draw, &inventory.name, 307.0, 57.0, ACCENT);
                        if inventory.first_set.is_some() {
                            let selected = inventory.equipped_set.map_or_else(
                                || "No set selected".to_owned(),
                                |set| format!("Selected set: {set}"),
                            );
                            centered(&mut draw, &selected, 307.0, 179.0, MUTED);
                        }
                        if let Some((start, end)) = self.inventory_navigation()
                            && end - start > 1
                        {
                            let icon_id = inventory_icon(inventory.category);
                            let row_x = 326.0 - (end - start) as f32 * 22.0 / 2.0;
                            for index in start..end {
                                let rect =
                                    [row_x + (index - start) as f32 * 22.0, 235.0, 21.0, 21.0];
                                let hover = contains(rect, local);
                                frame(
                                    &mut draw,
                                    rect,
                                    0xff302c33,
                                    if index == self.page { GOLD } else { 0xff58505d },
                                );
                                icon(
                                    host,
                                    &mut draw,
                                    icon_id,
                                    [rect[0] + 2.0, rect[1] + 2.0],
                                    16.0,
                                );
                                let number = (index - start + 1).to_string();
                                draw.text(
                                    &number,
                                    [rect[0] + 18.0 - draw.text_width(&number), rect[1] + 12.0],
                                    TEXT,
                                    true,
                                );
                                if hover {
                                    tooltip =
                                        vec![Text::literal(&inventories[index - first_page].name)];
                                }
                                buttons.push((rect, Action::SelectPage(index)));
                            }
                        }
                        let mut item = inventory_grid(
                            host,
                            &mut draw,
                            inventory,
                            local,
                            [199.0, 74.0],
                            &mut self.heads,
                        );
                        if inventory.category == "Inventory" {
                            for (category, x) in [("Armor", 145.0), ("Equipment", 169.0)] {
                                if let Some(worn) =
                                    inventories.iter().find(|p| p.category == category)
                                {
                                    item = inventory_grid(
                                        host,
                                        &mut draw,
                                        worn,
                                        local,
                                        [x, 74.0],
                                        &mut self.heads,
                                    )
                                    .or(item);
                                }
                            }
                        }
                        if let Some(item) = item {
                            tooltip = public_item_tooltip(host, &draw, item, enchant_colors);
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
                8 => self.pet_view.draw(
                    host,
                    &mut draw,
                    &profile.pets,
                    &mut self.heads,
                    local,
                    at,
                    scale,
                    &mut buttons,
                    &mut tooltip,
                ),
                3 => panels::draw_loadouts(
                    host,
                    &mut draw,
                    profile,
                    self.loadout,
                    local,
                    &mut self.heads,
                    &mut buttons,
                    &mut tooltip,
                    enchant_colors,
                ),
                5 => {
                    let stranded = profile.mode == "Stranded";
                    let categories = [
                        ("Main", "minecraft:diamond_pickaxe"),
                        ("Mining Gear", "minecraft:prismarine_shard"),
                        ("HotM Tree", "minecraft:player_head"),
                        ("Glacite Tunnels", "minecraft:blue_ice"),
                    ];
                    for (i, (name, id)) in categories.into_iter().enumerate() {
                        if (stranded && i >= 2) || (i == 3 && !profile.panels.has_glacite()) {
                            break;
                        }
                        let rect = category_tab(
                            host,
                            &mut draw,
                            42.0 + i as f32 * 22.0,
                            if i == 2 { "" } else { id },
                            self.page == i,
                            local,
                        );
                        if i == 2 {
                            reference_icon(
                                host,
                                &mut draw,
                                &mut self.heads,
                                neu_reference()["skulls"]["hotm"].as_str(),
                                id,
                                [rect[0] + 7.0, rect[1] + 2.0],
                                16.0,
                            );
                        }
                        if contains(rect, local) {
                            tooltip = vec![Text::literal(name)];
                        }
                        buttons.push((rect, Action::SelectPage(i)));
                    }
                    match self.page {
                        1 => panels::draw_mining_gear(
                            host,
                            &mut draw,
                            profile,
                            local,
                            &mut self.heads,
                            &mut tooltip,
                            enchant_colors,
                        ),
                        2 if !stranded => trees::draw(
                            host,
                            &mut draw,
                            &profile.panels.trees[0],
                            true,
                            self.tree_preset,
                            local,
                            &mut self.heads,
                            &mut buttons,
                            &mut tooltip,
                        ),
                        3 if !stranded && profile.panels.has_glacite() => {
                            panels::draw_glacite(host, &mut draw, profile, local, &mut tooltip)
                        }
                        _ => panels::draw(
                            host,
                            &mut draw,
                            &profile.panels,
                            5,
                            0,
                            local,
                            &mut self.heads,
                            &mut buttons,
                            &mut tooltip,
                        ),
                    }
                }
                7 if profile.mode != "Stranded" => {
                    trees::category(
                        host,
                        &mut draw,
                        false,
                        self.skill_tree,
                        local,
                        &mut self.heads,
                        &mut buttons,
                        &mut tooltip,
                    );
                    if self.skill_tree {
                        trees::draw(
                            host,
                            &mut draw,
                            &profile.panels.trees[1],
                            false,
                            self.tree_preset,
                            local,
                            &mut self.heads,
                            &mut buttons,
                            &mut tooltip,
                        );
                    } else {
                        panels::draw(
                            host,
                            &mut draw,
                            &profile.panels,
                            self.tab,
                            0,
                            local,
                            &mut self.heads,
                            &mut buttons,
                            &mut tooltip,
                        );
                    }
                }
                11 => {
                    for (i, (name, id)) in [
                        ("Main", "minecraft:cookie"),
                        ("Factions", "minecraft:white_banner"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let rect = category_tab(
                            host,
                            &mut draw,
                            42.0 + i as f32 * 22.0,
                            id,
                            self.page == i,
                            local,
                        );
                        if contains(rect, local) {
                            tooltip = vec![Text::literal(name)];
                        }
                        buttons.push((rect, Action::SelectPage(i)));
                    }
                    panels::draw(
                        host,
                        &mut draw,
                        &profile.panels,
                        11,
                        self.page,
                        local,
                        &mut self.heads,
                        &mut buttons,
                        &mut tooltip,
                    );
                }
                6 | 7 | 9 => panels::draw(
                    host,
                    &mut draw,
                    &profile.panels,
                    self.tab,
                    self.page,
                    local,
                    &mut self.heads,
                    &mut buttons,
                    &mut tooltip,
                ),
                12 => {
                    panels::draw(
                        host,
                        &mut draw,
                        &profile.panels,
                        12,
                        0,
                        local,
                        &mut self.heads,
                        &mut buttons,
                        &mut tooltip,
                    );
                    for (i, (label, icon_id, page)) in [
                        ("Rift Overview", "minecraft:ender_eye", 0),
                        ("Rift Inventory", "minecraft:chest", 1),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if page > 0 && profile.rift_inventories.is_empty() {
                            break;
                        }
                        let rect = category_tab(
                            host,
                            &mut draw,
                            42.0 + i as f32 * 22.0,
                            icon_id,
                            page == 0,
                            local,
                        );
                        if contains(rect, local) {
                            tooltip = vec![Text::literal(label)];
                        }
                        buttons.push((rect, Action::SelectPage(page)));
                    }
                }
                tab => {
                    let (rows, title, y) = if tab == 1 {
                        let categories = COMBAT_TABS.iter().enumerate().filter(|(index, _)| {
                            profile.mode != "Stranded" || !matches!(*index, 0 | 2)
                        });
                        for (position, (index, label)) in categories.enumerate() {
                            let icon_id = [
                                "minecraft:skeleton_skull",
                                "minecraft:writable_book",
                                "minecraft:netherrack",
                                "minecraft:zombie_head",
                            ][index];
                            let rect = category_tab(
                                host,
                                &mut draw,
                                42.0 + position as f32 * 22.0,
                                icon_id,
                                index == self.combat_tab,
                                local,
                            );
                            if contains(rect, local) {
                                tooltip = vec![Text::literal(*label)];
                            }
                            buttons.push((rect, Action::Combat(index)));
                        }
                        (
                            &profile.combat[self.combat_tab],
                            COMBAT_TABS[self.combat_tab],
                            57.0,
                        )
                    } else if tab == 4 {
                        for (index, (_, label, icon)) in COLLECTION_TABS.iter().enumerate() {
                            let rect = category_tab(
                                host,
                                &mut draw,
                                42.0 + index as f32 * 22.0,
                                icon,
                                index == self.collection_tab,
                                local,
                            );
                            if contains(rect, local) {
                                tooltip = vec![Text::literal(*label)];
                            }
                            buttons.push((rect, Action::Collection(index)));
                        }
                        if self.collection_tab == 0 && profile.collections[0].is_empty() {
                            (&profile.sections[4], "Collections", 32.0)
                        } else {
                            (
                                &profile.collections[self.collection_tab],
                                COLLECTION_TABS[self.collection_tab].1,
                                32.0,
                            )
                        }
                    } else {
                        (&profile.sections[tab], TABS[tab].0, 32.0)
                    };
                    if tab == 1 && self.combat_tab == 0 {
                        panels::draw(
                            host,
                            &mut draw,
                            &profile.panels,
                            1,
                            0,
                            local,
                            &mut self.heads,
                            &mut buttons,
                            &mut tooltip,
                        );
                    } else if tab == 1 && self.combat_tab == 1 {
                        bestiary::draw(
                            host,
                            &mut draw,
                            &profile.bestiary,
                            self.page,
                            local,
                            &mut self.heads,
                            &mut buttons,
                            &mut tooltip,
                        );
                    } else if let Some(rows) = rows.chunks(20).nth(self.page) {
                        if tab == 4 {
                            panels::draw_collections(
                                host,
                                &mut draw,
                                rows,
                                title,
                                local,
                                &mut tooltip,
                            );
                        } else {
                            let (left, right) = rows.split_at(rows.len().min(10));
                            rows_card(&mut draw, [8.0, y, 278.0, 167.0], title, left);
                            if !right.is_empty() {
                                rows_card(&mut draw, [296.0, y, 278.0, 167.0], "Continued", right);
                            }
                            for (x, column) in [(8.0, left), (296.0, right)] {
                                if let Some((name, value)) =
                                    column.iter().enumerate().find_map(|(i, row)| {
                                        contains(
                                            [x + 10.0, y + 26.0 + i as f32 * 11.0, 258.0, 11.0],
                                            local,
                                        )
                                        .then_some(row)
                                    })
                                {
                                    tooltip = vec![Text::literal(format!("{name}: {value}"))];
                                }
                            }
                        }
                    } else {
                        centered(
                            &mut draw,
                            if tab == 10 {
                                "Museum data is unavailable from the public profile service."
                            } else {
                                "No public data for this section."
                            },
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
                    "{} {}{}",
                    if profile.selected { "◆" } else { "◇" },
                    profile.name,
                    mode_suffix(profile.mode),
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
            if self.page_count() > 1 && !matches!(self.tab, 6 | 11) {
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
                let label = elide(
                    &draw,
                    &format!(
                        "{} {}{}",
                        if profile.selected { "◆" } else { "◇" },
                        profile.name,
                        mode_suffix(profile.mode)
                    ),
                    88.0,
                );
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
    sprite_tinted(draw, name, [x, y, w, height as f32], region, u32::MAX);
}

fn sprite_tinted(
    draw: &mut dyn DrawContext,
    name: &str,
    [x, y, w, h]: [f32; 4],
    region: Option<[i32; 4]>,
    tint: u32,
) {
    let _ = draw.gui_paint(&[GuiDraw::Sprite {
        sprite: format!("skyblock_core:profile_neu/{name}").into(),
        x: x as i32,
        y: y as i32,
        w: w as i32,
        h: h as i32,
        region,
        color: tint,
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
    details: &HashMap<String, Vec<String>>,
    heads: &mut HashMap<String, Option<ItemStack>>,
) {
    slice(draw, "box/rounded_box_thin", [x, y, w, h]);
    slice(draw, "box/title", [x, y, w, 20.0]);
    centered(draw, title, x + w / 2.0, y + 6.0, TEXT);
    if title == "Skills" {
        sprite(
            draw,
            "icon/item/sword",
            [x + 7.0, y + 5.0, 10.0, 10.0],
            None,
            10,
        );
    }
    if rows.is_empty() {
        centered(draw, "No public data", x + w / 2.0, y + 30.0, MUTED);
    }
    for (row, entries) in rows
        .chunks(columns)
        .take(((h - 23.0) / 20.0) as usize)
        .enumerate()
    {
        let short = |value: &str| {
            if let Some((level, _)) = value.split_once(" · ") {
                level.trim_start_matches("Lv ").to_owned()
            } else if let Ok(n) = value.replace(',', "").parse::<f64>()
                && n >= 1000.0
            {
                compact_number(n)
            } else {
                value.to_owned()
            }
        };
        let widths: Vec<_> = entries
            .iter()
            .map(|(_, value)| 17.0 + draw.text_width(&short(value)))
            .collect();
        let total = widths.iter().sum::<f32>() + (entries.len() - 1) as f32 * 5.0;
        let mut left = x + (w - total) / 2.0;
        for ((name, value), badge_width) in entries.iter().zip(widths) {
            let rect = [left, y + 26.0 + row as f32 * 21.0, badge_width, 15.0];
            left += badge_width + 5.0;
            slice(draw, "box/rounded_box_thin", rect);
            let at = [rect[0] + 2.0, rect[1] + 1.0];
            if title == "Essence" {
                reference_icon(
                    host,
                    draw,
                    heads,
                    neu_reference()["essence"][name.to_ascii_uppercase()].as_str(),
                    "minecraft:experience_bottle",
                    at,
                    12.0,
                );
            } else {
                let path = if title == "Skills" {
                    format!("icon/skill/{}", name.to_ascii_lowercase())
                } else {
                    format!("icon/slayer/{}", slayer_icon(name))
                };
                sprite(draw, &path, [at[0], at[1], 12.0, 12.0], None, 12);
            }
            draw.text(&short(value), [rect[0] + 15.0, rect[1] + 4.0], MUTED, false);
            if contains(rect, mouse) {
                *tooltip = vec![item_text(host, &format!("§e{name}"))];
                if let Some(lines) = details.get(&format!("{title}/{name}")) {
                    tooltip.extend(lines.iter().map(|line| item_text(host, line)));
                } else {
                    tooltip.push(Text::literal(value));
                }
            }
        }
    }
}

fn slayer_icon(name: &str) -> &str {
    match name {
        "Zombie" => "revenant",
        "Spider" => "tarantula",
        "Wolf" => "sven",
        "Enderman" => "voidgloom",
        "Blaze" => "inferno_demonlord",
        _ => "vampire",
    }
}

fn mode_suffix(mode: &str) -> &'static str {
    match mode {
        "Ironman" => " ♻",
        "Bingo" => " Ⓑ",
        "Stranded" => " ☀",
        _ => "",
    }
}

fn reference_icon(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    heads: &mut HashMap<String, Option<ItemStack>>,
    texture: Option<&str>,
    fallback: &str,
    at: [f32; 2],
    size: f32,
) {
    if let Some(texture) = texture
        && let Some(stack) = heads
            .entry(texture.to_owned())
            .or_insert_with(|| crate::skysoft_pet_render::texture_head(host, texture))
    {
        draw.item_stack(stack, at, size);
    } else {
        icon(host, draw, fallback, at, size);
    }
}

fn icon(host: &dyn ClientHost, draw: &mut dyn DrawContext, id: &str, at: [f32; 2], size: f32) {
    if let Ok(id) = Identifier::parse(id)
        && let Some(key) = host.item_key(&id)
    {
        draw.item_stack(&ItemStack::of(key), at, size);
    }
}

fn category_tab(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    y: f32,
    icon_id: &str,
    selected: bool,
    mouse: [f32; 2],
) -> [f32; 4] {
    let rect = [-22.0, y, 31.0, 20.0];
    let texture = match (selected, contains(rect, mouse)) {
        (true, true) => "tabs/left/selected_hovered",
        (true, false) => "tabs/left/selected",
        (false, true) => "tabs/left/hovered",
        (false, false) => "tabs/left/normal",
    };
    sprite(draw, texture, rect, None, 20);
    if !icon_id.is_empty() {
        icon(host, draw, icon_id, [-15.0, y + 2.0], 16.0);
    }
    rect
}

fn inventory_icon(category: &str) -> &'static str {
    match category {
        "Inventory" => "minecraft:chest",
        "Ender Chest" => "minecraft:ender_chest",
        "Backpacks" => "minecraft:chest",
        "Wardrobe" | "Armor" => "minecraft:leather_chestplate",
        "Equipment Sets" | "Equipment" => "minecraft:brown_harness",
        "Personal Vault" => "minecraft:gold_block",
        "Quiver" => "minecraft:arrow",
        "Potion Bag" => "minecraft:potion",
        _ => "minecraft:bundle",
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
    let visible = ((h - 28.0) / 11.0).ceil().max(0.0) as usize;
    for (i, (name, value)) in rows.iter().take(visible).enumerate() {
        let row = y + 26.0 + i as f32 * 11.0;
        let left = if title == "Info" { x + 49.0 } else { x + 10.0 };
        let label = elide(draw, &format!("{name}: {value}"), x + w - left - 10.0);
        if title == "Info" && name == "Cookie Buff" {
            draw.text("Cookie Buff: ", [left, row], MUTED, false);
            let color = if value == "Active" {
                0xff55ff55
            } else {
                0xffff5555
            };
            draw.text(
                value,
                [left + draw.text_width("Cookie Buff: "), row],
                color,
                false,
            );
        } else {
            draw.text(&label, [left, row], MUTED, title != "Info");
        }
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
    [x, y]: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
) -> Option<&'a public_item_data::Item> {
    let columns = if matches!(inventory.category, "Armor" | "Equipment") {
        1
    } else {
        9
    };
    let mut hovered = None;
    for (i, item) in inventory.items.iter().take(54).enumerate() {
        let inventory_gap = if inventory.category == "Inventory" && i >= 27 {
            4.0
        } else {
            0.0
        };
        let rect = [
            x + (i % columns) as f32 * 24.0,
            y + (i / columns) as f32 * 24.0 + inventory_gap,
            23.0,
            23.0,
        ];
        let active = contains(rect, mouse);
        let equipped = inventory
            .first_set
            .zip(inventory.equipped_set)
            .is_some_and(|(first, selected)| first + i % columns == selected);
        sprite(
            draw,
            "inventory/singular",
            [rect[0], rect[1], 24.0, 24.0],
            None,
            24,
        );
        if active || equipped {
            draw.fill(
                [rect[0] + 2.0, rect[1] + 2.0, 20.0, 20.0],
                if equipped { 0x55ffce72 } else { 0x44ffffff },
            );
        }
        if let Some(item) = item {
            let at = [rect[0] + 3.0, rect[1] + 3.0];
            draw_inventory_item(host, draw, item, at, heads);
            if item.count > 1 {
                let count = item.count.to_string();
                draw.text(
                    &count,
                    [rect[0] + 20.0 - draw.text_width(&count), rect[1] + 14.0],
                    TEXT,
                    true,
                );
            }
            if active {
                hovered = Some(item);
            }
        }
    }
    hovered
}

fn draw_inventory_item(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    item: &public_item_data::Item,
    at: [f32; 2],
    heads: &mut HashMap<String, Option<ItemStack>>,
) {
    let catalog = crate::detexturify::catalog_model(&item.id);
    let dye_texture = item
        .id
        .starts_with("DYE_")
        .then(|| pets::dye_texture(&item.id))
        .flatten();
    let texture = item.head_texture.as_deref().or(dye_texture);
    let catalog_texture = texture
        .is_none()
        .then(|| {
            crate::detexturify::head_texture(&item.id).and_then(public_item_data::texture_hash)
        })
        .flatten();
    if let Some(texture) = texture.or(catalog_texture.as_deref())
        && let Some(stack) = heads
            .entry(texture.to_owned())
            .or_insert_with(|| crate::skysoft_pet_render::texture_head(host, texture))
    {
        let mut visual = stack.clone();
        if let Some(glint) = item.glint {
            let _ = visual.apply_components(
                &[(
                    "minecraft:enchantment_glint_override".into(),
                    mod_api::Tag::Byte(i8::from(glint)),
                )]
                .into_iter()
                .collect(),
            );
        }
        draw.item_stack(&visual, at, 17.0);
        return;
    }
    let legacy = legacy_icon(item.legacy_material, item.damage);
    let material = if item.dyed_color.is_some() {
        item.material
            .as_deref()
            .filter(|id| id.starts_with("minecraft:leather_"))
            .or_else(|| legacy.starts_with("minecraft:leather_").then_some(legacy))
            .or(catalog)
    } else {
        catalog
    }
    .or(item.material.as_deref())
    .unwrap_or(legacy);
    let Ok(id) = Identifier::parse(material) else {
        return;
    };
    let Some(key) = host.item_key(&id) else {
        return;
    };
    let mut stack = ItemStack::of(key);
    let mut patch = mod_api::Compound::new();
    if let Some(color) = item.dyed_color {
        patch.insert("minecraft:dyed_color".into(), mod_api::Tag::Int(color));
    }
    if let Some(glint) = item.glint {
        patch.insert(
            "minecraft:enchantment_glint_override".into(),
            mod_api::Tag::Byte(i8::from(glint)),
        );
    }
    if let Some(model) = item.item_model.as_deref()
        && model.starts_with("minecraft:")
        && Identifier::parse(model).is_ok()
    {
        patch.insert(
            "minecraft:item_model".into(),
            mod_api::Tag::String(model.into()),
        );
    }
    if !patch.is_empty() {
        let _ = stack.apply_components(&patch);
    }
    draw.item_stack(&stack, at, 17.0);
}

fn item_text(host: &dyn ClientHost, value: &str) -> Text {
    let value: String = value
        .chars()
        .filter(|ch| !ch.is_control())
        .take(4096)
        .collect();
    if matches!(value.trim_start().chars().next(), Some('{' | '[' | '"'))
        && let Ok(Some(text)) = host.text_from_json(&value)
    {
        return text;
    }
    host.text_from_legacy(&value)
        .unwrap_or_else(|_| Text::literal(clean(&value, 512)))
}

fn public_item_tooltip(
    host: &dyn ClientHost,
    draw: &dyn DrawContext,
    item: &public_item_data::Item,
    enchant_colors: bool,
) -> Vec<Text> {
    let mut lines: Vec<_> = std::iter::once(item_text(host, &item.name))
        .chain(item.lore.iter().take(40).map(|line| item_text(host, line)))
        .collect();
    if enchant_colors && let Some(levels) = item.attributes["enchantments"].as_object() {
        crate::item_tooltips::color_enchant_lines(draw, &item.id, &mut lines, |name| {
            levels.get(name).and_then(Value::as_i64)
        });
    }
    lines
}

fn legacy_icon(id: Option<i64>, damage: Option<u16>) -> &'static str {
    match id {
        Some(261) => "minecraft:bow",
        Some(267 | 272 | 276 | 283) => "minecraft:diamond_sword",
        Some(257 | 274 | 278 | 285) => "minecraft:diamond_pickaxe",
        Some(298) => "minecraft:leather_helmet",
        Some(299) => "minecraft:leather_chestplate",
        Some(300) => "minecraft:leather_leggings",
        Some(301) => "minecraft:leather_boots",
        Some(302) => "minecraft:chainmail_helmet",
        Some(303) => "minecraft:chainmail_chestplate",
        Some(304) => "minecraft:chainmail_leggings",
        Some(305) => "minecraft:chainmail_boots",
        Some(306) => "minecraft:iron_helmet",
        Some(307) => "minecraft:iron_chestplate",
        Some(308) => "minecraft:iron_leggings",
        Some(309) => "minecraft:iron_boots",
        Some(310) => "minecraft:diamond_helmet",
        Some(311) => "minecraft:diamond_chestplate",
        Some(312) => "minecraft:diamond_leggings",
        Some(313) => "minecraft:diamond_boots",
        Some(314) => "minecraft:golden_helmet",
        Some(315) => "minecraft:golden_chestplate",
        Some(316) => "minecraft:golden_leggings",
        Some(317) => "minecraft:golden_boots",
        Some(351) => [
            "minecraft:ink_sac",
            "minecraft:red_dye",
            "minecraft:green_dye",
            "minecraft:cocoa_beans",
            "minecraft:lapis_lazuli",
            "minecraft:purple_dye",
            "minecraft:cyan_dye",
            "minecraft:light_gray_dye",
            "minecraft:gray_dye",
            "minecraft:pink_dye",
            "minecraft:lime_dye",
            "minecraft:yellow_dye",
            "minecraft:light_blue_dye",
            "minecraft:magenta_dye",
            "minecraft:orange_dye",
            "minecraft:bone_meal",
        ]
        .get(usize::from(damage.unwrap_or(0)))
        .copied()
        .unwrap_or("minecraft:barrier"),
        Some(397) => "minecraft:player_head",
        Some(403) => "minecraft:enchanted_book",
        _ => "minecraft:paper",
    }
}

fn fetch(player: &str, fresh: bool) -> Result<Vec<Profile>, &'static str> {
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
    let response = agent
        .get(&format!("{API}/profile"))
        .header("User-Agent", "SkyCore Profile Viewer/0.1")
        .query("uuid", uuid);
    let response = if fresh {
        response.query("fresh", "1")
    } else {
        response
    };
    let mut response = response.call().map_err(|error| match error {
        ureq::Error::StatusCode(404) => "No public SkyBlock profiles found.",
        ureq::Error::StatusCode(429) => "SkyProgression is rate-limiting lookups. Try again later.",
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
    if COLLECTION_DEFINITIONS.get().is_none()
        && let Ok(mut response) = agent
            .get("https://api.hypixel.net/v2/resources/skyblock/collections")
            .call()
        && let Ok(data) = read(response.body_mut(), 2 * 1024 * 1024)
        && data["collections"].is_object()
    {
        let _ = COLLECTION_DEFINITIONS.set(data);
    }
    let mut profiles = profiles(&data, uuid, SKILL_LEVELS.get().unwrap_or(&Value::Null));
    if let Ok(mut response) = agent
        .get(&format!(
            "https://sessionserver.mojang.com/session/minecraft/profile/{uuid}"
        ))
        .call()
        && let Ok(data) = read(response.body_mut(), 32 * 1024)
        && let Some(texture) = data["properties"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|property| property["name"].as_str() == Some("textures"))
            .and_then(|property| property["value"].as_str())
            .and_then(public_item_data::texture_hash)
    {
        for profile in &mut profiles {
            profile.skin = Some(texture.clone());
        }
    }
    Ok(profiles)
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

fn compact_number(n: f64) -> String {
    for (divisor, suffix) in [(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if n >= divisor {
            return format!("{:.2}{suffix}", n / divisor);
        }
    }
    coins(n)
}

fn visible_inventory_value(profile: &Profile, market: &Market) -> Worth {
    let mut worth = Worth::default();
    if let Some(coins) = profile.liquid_coins {
        worth.sources.insert("Purse / Bank", coins);
    }
    for (inventory, i, item) in profile.inventories.iter().flat_map(|inventory| {
        inventory
            .items
            .iter()
            .enumerate()
            .filter_map(move |(i, item)| Some((inventory, i, item.as_ref()?)))
    }) {
        if matches!(
            inventory.category,
            "Sacks Bag" | "Fishing Bag" | "Potion Bag"
        ) {
            continue;
        }
        if inventory
            .first_set
            .zip(inventory.equipped_set)
            .is_some_and(|(first, selected)| first + i % 9 == selected)
        {
            // Currently worn gear is already counted in Armor / Equipment.
            continue;
        }
        let value = crate::valuation::estimate(market, &item.attributes, item.count);
        if value.total.is_finite()
            && value.total > 0.0
            && !value.missing.iter().any(|entry| entry.ends_with(": stale"))
        {
            let source = match inventory.category {
                "Wardrobe" | "Equipment Sets" => "Loadout",
                category => category,
            };
            *worth.sources.entry(source).or_insert(0.0) += value.total;
        } else {
            worth.unpriced += 1;
        }
    }
    for (id, count) in &profile.sacks {
        if let Some(price) = market.sell(id)
            && price.is_finite()
            && price > 0.0
            && !market.stale(id)
        {
            *worth.sources.entry("Sacks").or_insert(0.0) += price * count;
        } else {
            worth.unpriced += 1;
        }
    }
    for pet in &profile.pets {
        if let Some(price) = pet.market_value(market) {
            *worth.sources.entry("Pets").or_insert(0.0) += price;
        } else {
            worth.unpriced += 1;
        }
    }
    worth
}

fn add(rows: &mut Rows, label: &str, value: &Value, suffix: &str) {
    if let Some(n) = number(value) {
        rows.push((label.to_owned(), format!("{}{suffix}", coins(n))));
    }
}

fn skill_level(member: &Value, levels: &Value, name: &str, xp: f64) -> Option<u64> {
    let level = levels["skills"][name]["levels"]
        .as_array()?
        .iter()
        .filter(|level| number(&level["totalExpRequired"]).is_some_and(|required| xp >= required))
        .filter_map(|level| level["level"].as_u64())
        .max()
        .unwrap_or(0);
    let cap = match name {
        "FARMING" => {
            50 + member["jacobs_contest"]["perks"]["farming_level_cap"]
                .as_u64()
                .unwrap_or(0)
                .min(10)
        }
        "TAMING" => {
            50 + member["pets_data"]["pet_care"]["pet_types_sacrificed"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|pet| pet.as_str().is_some_and(|pet| !pet.trim().is_empty()))
                .count() as u64
        }
        "FORAGING" => {
            let tiers = &member["player_data"]["unlocked_coll_tiers"];
            let tier_caps = ["FIG_LOG_9", "MANGROVE_LOG_9", "HELIX_LOG_9"]
                .into_iter()
                .filter(|target| {
                    tiers.as_array().is_some_and(|tiers| {
                        tiers.iter().any(|tier| tier.as_str() == Some(*target))
                    })
                })
                .count() as u64;
            50 + member["player_data"]["experience"]["SKILL_FORAGING_extra_level_cap"]
                .as_u64()
                .unwrap_or(0)
                .min(50)
                + tier_caps
        }
        _ => u64::MAX,
    };
    Some(level.min(cap))
}

fn skill_rows(member: &Value, levels: &Value) -> Rows {
    let mut rows = Vec::new();
    for skill in SKILL_ORDER {
        if let Some(xp) = number(&member["player_data"]["experience"][format!("SKILL_{skill}")]) {
            let level = skill_level(member, levels, skill, xp);
            let value = level.map_or_else(
                || format!("{} XP", coins(xp)),
                |level| format!("Lv {level} · {} XP", coins(xp)),
            );
            rows.push((human(skill), value));
        }
    }
    rows
}

fn skill_badge_details(member: &Value, levels: &Value, details: &mut HashMap<String, Vec<String>>) {
    for skill in SKILL_ORDER {
        let Some(xp) = number(&member["player_data"]["experience"][format!("SKILL_{skill}")])
        else {
            continue;
        };
        let Some(level) = skill_level(member, levels, skill, xp) else {
            continue;
        };
        let Some(curve) = levels["skills"][skill]["levels"].as_array() else {
            continue;
        };
        let threshold = |level| {
            if level == 0 {
                return Some(0.0);
            }
            curve
                .iter()
                .find(|entry| entry["level"].as_u64() == Some(level))
                .and_then(|entry| number(&entry["totalExpRequired"]))
        };
        let mut lines = vec![format!("§7Exp: §e{}", coins(xp))];
        if let Some((current, next)) = threshold(level).zip(threshold(level + 1))
            && next > current
        {
            lines.push(format!(
                "§7Progress: §a{:.2}% to {}",
                ((xp - current) / (next - current)).clamp(0.0, 1.0) * 100.0,
                level + 1
            ));
        }
        if let Some(max) = curve
            .last()
            .and_then(|entry| number(&entry["totalExpRequired"]))
            .filter(|&max| max > 0.0)
        {
            lines.push(format!(
                "§7Progress to Max: §e{}/{} §a({:.2}%)",
                coins(xp),
                compact_number(max),
                (xp / max).min(1.0) * 100.0
            ));
        }
        details.insert(format!("Skills/{}", human(skill)), lines);
    }
}

fn slayer_badges(member: &Value, details: &mut HashMap<String, Vec<String>>) -> Rows {
    let raw = &member["slayer"]["slayer_bosses"];
    let mut rows = Vec::new();
    for (boss, name) in [
        ("zombie", "Zombie"),
        ("spider", "Spider"),
        ("wolf", "Wolf"),
        ("enderman", "Enderman"),
        ("blaze", "Blaze"),
        ("vampire", "Vampire"),
    ] {
        let stats = &raw[boss];
        let Some(xp) = number(&stats["xp"]) else {
            continue;
        };
        let Some(curve) = neu_reference()["slayers"][slayer_icon(name)]["leveling"].as_array()
        else {
            continue;
        };
        let thresholds: Vec<_> = curve.iter().filter_map(number).collect();
        let level = thresholds.partition_point(|&threshold| xp >= threshold);
        rows.push((name.into(), format!("Lv {level} · {} XP", coins(xp))));
        let tiers = (0..5)
            .map(|tier| {
                stats[format!("boss_kills_tier_{tier}")]
                    .as_u64()
                    .map(|kills| kills.to_string())
            })
            .collect::<Vec<_>>();
        let mut lines = Vec::new();
        if tiers.iter().any(Option::is_some) {
            lines.push(format!(
                "§7Kills: {}",
                tiers
                    .iter()
                    .map(|tier| tier.as_deref().unwrap_or("—"))
                    .collect::<Vec<_>>()
                    .join("/")
            ));
        }
        lines.push(format!("§7Exp: §e{}", coins(xp)));
        if let Some(next) = thresholds.get(level) {
            lines.push(format!("§7Next level: §e{} / {}", coins(xp), coins(*next)));
        } else {
            lines.push("§aMaxed".into());
        }
        details.insert(format!("Slayer/{name}"), lines);
    }
    rows
}

fn dungeon_rows(member: &Value) -> Rows {
    let dungeons = &member["dungeons"];
    let normal = &dungeons["dungeon_types"]["catacombs"];
    let master = &dungeons["dungeon_types"]["master_catacombs"];
    let mut rows = Vec::new();
    let display = |xp| {
        let (level, progress) = catacombs_level(xp);
        format!(
            "Lv {level} · {:.2}% · {} XP",
            progress * 100.0,
            coins(xp as f64)
        )
    };
    if let Some(xp) = normal["experience"]
        .as_f64()
        .filter(|xp| *xp >= 0.0 && xp.is_finite())
    {
        rows.push(("Catacombs".into(), display(xp as u64)));
    }
    if let Some(class) = dungeons["selected_dungeon_class"]
        .as_str()
        .filter(|class| !class.is_empty())
    {
        rows.push(("Selected Class".into(), human(class)));
    }
    let runs = [normal, master]
        .into_iter()
        .flat_map(|data| data["tier_completions"].as_object().into_iter().flatten())
        .filter(|(tier, _)| tier.as_str() != "total")
        .filter_map(|(_, count)| number(count))
        .sum::<f64>();
    if runs > 0.0 {
        rows.push(("Total Runs".into(), coins(runs)));
    }
    let secrets = number(&dungeons["secrets"])
        .or_else(|| number(&member["player_stats"]["dungeons"]["secrets_found"]));
    if let Some(secrets) = secrets {
        rows.push(("Secrets".into(), coins(secrets)));
        if runs > 0.0 {
            rows.push(("Secrets/Run".into(), format!("{:.2}", secrets / runs)));
        }
    }
    let mut class_xp = Vec::new();
    for class in ["healer", "mage", "berserk", "archer", "tank"] {
        if let Some(xp) = number(&dungeons["player_classes"][class]["experience"]) {
            let xp = xp as u64;
            class_xp.push(xp);
            rows.push((human(class), display(xp)));
        }
    }
    if class_xp.len() == 5 {
        let levels: usize = class_xp.iter().map(|&xp| catacombs_level(xp).0).sum();
        rows.push((
            "Class Average".into(),
            format!("{:.2}", levels as f64 / 5.0),
        ));
    }
    for (prefix, dungeon) in [("F", normal), ("M", master)] {
        for floor in if prefix == "F" { 0..=7 } else { 1..=7 } {
            let key = floor.to_string();
            let mut stats = Vec::new();
            if let Some(completions) = number(&dungeon["tier_completions"][&key]) {
                stats.push(format!("{} completions", coins(completions)));
            }
            for (name, field) in [("Fastest", "fastest_time"), ("S+", "fastest_time_s_plus")] {
                if let Some(ms) = dungeon[field][&key].as_u64().filter(|ms| *ms != 0) {
                    stats.push(format!(
                        "{name} {}:{:02}.{:03}",
                        ms / 60_000,
                        ms / 1000 % 60,
                        ms % 1000
                    ));
                }
            }
            if let Some(score) = dungeon["best_score"][&key].as_u64() {
                stats.push(format!("Score {score}"));
            }
            if !stats.is_empty() {
                rows.push((format!("{prefix}{floor}"), stats.join(" · ")));
            }
        }
    }
    rows
}

fn catacombs_level(xp: u64) -> (usize, f64) {
    // Cumulative XP in meowdding-repo's pv/catacombs.json, with overflow off.
    const XP: [u64; 50] = [
        50, 125, 235, 395, 625, 955, 1425, 2095, 3045, 4385, 6275, 8940, 12700, 17960, 25340,
        35640, 50040, 70040, 97640, 135640, 188140, 259640, 356640, 488640, 668640, 911640,
        1239640, 1684640, 2284640, 3084640, 4149640, 5559640, 7459640, 9959640, 13259640, 17559640,
        23159640, 30359640, 39559640, 51559640, 66559640, 85559640, 109559640, 139559640,
        177559640, 225559640, 285559640, 360559640, 453559640, 569809640,
    ];
    let level = XP.partition_point(|&needed| xp > needed);
    let Some(&next) = XP.get(level) else {
        return (XP.len(), 1.0);
    };
    let prior = level.checked_sub(1).map_or(0, |previous| XP[previous]);
    (level, (xp - prior) as f64 / (next - prior) as f64)
}

fn collection_sections(profile: &Value, definitions: &Value) -> [Rows; 7] {
    let mut totals: BTreeMap<&str, f64> = BTreeMap::new();
    let mut generators: BTreeMap<&str, u32> = BTreeMap::new();
    let mut have_collections = false;
    for member in profile["members"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, member)| member)
    {
        if let Some(collections) = member["collection"].as_object() {
            have_collections = true;
            for (id, value) in collections {
                if let Some(amount) = number(value) {
                    *totals.entry(id).or_default() += amount;
                }
            }
        }
        for id in member["player_data"]["crafted_generators"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some((kind, tier)) = id.rsplit_once('_')
                && let Ok(tier) = tier.parse::<u32>()
            {
                generators
                    .entry(kind)
                    .and_modify(|previous| *previous = (*previous).max(tier))
                    .or_insert(tier);
            }
        }
    }
    std::array::from_fn(|index| {
        let (category, _, _) = COLLECTION_TABS[index];
        if category == "MINION" {
            return generators
                .iter()
                .map(|(name, tier)| (human(name), format!("Highest unlocked: {tier}")))
                .collect();
        }
        if !have_collections {
            return Vec::new();
        }
        let mut rows = Vec::new();
        for (id, definition) in definitions["collections"][category]["items"]
            .as_object()
            .into_iter()
            .flatten()
        {
            let count = totals.get(id.as_str()).copied().unwrap_or_default();
            let label = definition["name"]
                .as_str()
                .map(|name| clean(name, 70))
                .unwrap_or_else(|| human(id));
            let Some(tiers) = definition["tiers"].as_array() else {
                continue;
            };
            let mut last = 0.0;
            let progress = tiers.iter().find_map(|tier| {
                let needed = number(&tier["amountRequired"])?;
                let index = tier["tier"].as_u64()?;
                if count < needed && needed > last {
                    let percent = (count - last).max(0.0) * 100.0 / (needed - last);
                    Some(format!("{percent:.2}% to Tier {index}"))
                } else {
                    last = needed;
                    None
                }
            });
            let progress = progress.as_deref().unwrap_or(if last > 0.0 {
                "Maxed"
            } else {
                "Progress unavailable"
            });
            rows.push((label, format!("{} · {progress}", coins(count))));
        }
        rows
    })
}

fn creature_rows(kills: &Value, deaths: &Value) -> Rows {
    let entries = |data: &Value| -> Vec<(String, f64)> {
        let mut rows: Vec<_> = data
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| key.as_str() != "total")
            .filter_map(|(key, count)| Some((key.clone(), number(count)?)))
            .collect();
        rows.sort_by(|(a, x), (b, y)| y.total_cmp(x).then_with(|| a.cmp(b)));
        rows
    };
    let mut rows = Vec::new();
    add(&mut rows, "Total Kills", &kills["total"], "");
    add(&mut rows, "Total Deaths", &deaths["total"], "");
    for (label, data) in [("kills", kills), ("deaths", deaths)] {
        rows.extend(
            entries(data)
                .into_iter()
                .map(|(mob, count)| (format!("{} {label}", human(&mob)), coins(count))),
        );
    }
    rows
}

fn crimson_rows(member: &Value) -> Rows {
    let data = &member["nether_island_player_data"];
    let mut rows = Vec::new();
    if let Some(faction) = data["selected_faction"].as_str() {
        rows.push(("Selected Faction".into(), human(faction)));
    }
    add(
        &mut rows,
        "Barbarian Reputation",
        &data["barbarians_reputation"],
        "",
    );
    add(&mut rows, "Mage Reputation", &data["mages_reputation"], "");
    for (tier, count) in data["kuudra_completed_tiers"]
        .as_object()
        .into_iter()
        .flatten()
    {
        if !tier.ends_with("_highest_wave") {
            add(&mut rows, &format!("{} Kuudra", human(tier)), count, "");
        }
    }
    rows
}

fn overview(member: &Value, profile: &Value, levels: &Value) -> Rows {
    let mut rows = Vec::new();
    add(&mut rows, "Purse", &member["currencies"]["coin_purse"], "");
    let bank = [
        number(&member["profile"]["bank_account"]),
        number(&profile["banking"]["balance"]),
    ]
    .into_iter()
    .flatten()
    .map(compact_number)
    .collect::<Vec<_>>();
    if !bank.is_empty() {
        rows.push(("Bank".into(), bank.join("/")));
    }
    if let Some(active) = member["profile"]["cookie_buff_active"].as_bool() {
        rows.push((
            "Cookie Buff".into(),
            if active { "Active" } else { "Inactive" }.into(),
        ));
    }
    if let Some(xp) = member["leveling"]["experience"].as_u64() {
        let level = xp / 100;
        let progress = xp % 100;
        rows.push((
            "SkyBlock Level".into(),
            if progress > 0 {
                format!("{level}.{progress:02}")
            } else {
                level.to_string()
            },
        ));
    }
    if let Some(date) = member["profile"]["first_join"]
        .as_u64()
        .and_then(crate::chat_timestamp::profile_date)
    {
        rows.push(("First Join".into(), date));
    }
    let mut count = 0;
    let mut sum = 0;
    for (key, xp) in member["player_data"]["experience"]
        .as_object()
        .into_iter()
        .flatten()
    {
        if let Some(name) = key.strip_prefix("SKILL_")
            && !matches!(name, "RUNECRAFTING" | "SOCIAL")
            && let Some(level) = number(xp).and_then(|xp| skill_level(member, levels, name, xp))
        {
            count += 1;
            sum += level;
        }
    }
    if count > 0 {
        rows.push((
            "Skill Avg".into(),
            format!("{:.2}", sum as f64 / count as f64),
        ));
    }
    add(
        &mut rows,
        "Fairy Souls",
        &member["fairy_soul"]["total_collected"],
        "",
    );
    add(
        &mut rows,
        "Magical Power",
        &member["accessory_bag_storage"]["highest_magical_power"],
        "",
    );
    if let (Some(kills), Some(deaths)) = (
        number(&member["player_stats"]["kills"]["total"]),
        number(&member["player_stats"]["deaths"]["total"]),
    ) {
        let ratio = if deaths > 0.0 {
            format!("{:.2}", kills / deaths)
        } else {
            "∞".into()
        };
        rows.push((
            "K/D".into(),
            format!(
                "{}/{} ({ratio})",
                compact_number(kills),
                compact_number(deaths)
            ),
        ));
    }
    rows
}

fn inventory_pages(inventory: &Value) -> Vec<Inventory> {
    let mut pages = Vec::new();
    let mut append = |category: &'static str, name: String, data: &Value, slots_per_page: usize| {
        let Some(mut items) = public_item_data::decode_for_viewer(data) else {
            return;
        };
        if category == "Inventory" && items.len() == 36 {
            items.rotate_left(9);
        } else if category == "Armor" {
            items.reverse();
        }
        let paged = items.len() > slots_per_page;
        for (page, items) in items.chunks(slots_per_page).take(18).enumerate() {
            pages.push(Inventory {
                category,
                equipped_set: None,
                first_set: None,
                name: if paged {
                    format!("{name} {}", page + 1)
                } else {
                    name.clone()
                },
                items: items.to_vec(),
            });
        }
    };
    for (name, key) in [
        ("Inventory", "inv_contents"),
        ("Armor", "inv_armor"),
        ("Equipment", "equipment_contents"),
        ("Ender Chest", "ender_chest_contents"),
        ("Personal Vault", "personal_vault_contents"),
        ("Wardrobe", "wardrobe_contents"),
    ] {
        let slots = if key == "ender_chest_contents" {
            45
        } else {
            54
        };
        append(name, name.into(), &inventory[key], slots);
    }
    for slot in 0..18 {
        append(
            "Backpacks",
            format!("Backpack {}", slot + 1),
            &inventory["backpack_contents"][slot.to_string()],
            54,
        );
    }
    for (key, name) in [
        ("talisman_bag", "Accessory Bag"),
        ("potion_bag", "Potion Bag"),
        ("fishing_bag", "Fishing Bag"),
        ("quiver", "Quiver"),
        ("sacks_bag", "Sacks Bag"),
    ] {
        let slots = if key == "talisman_bag" { 45 } else { 54 };
        append(name, name.into(), &inventory["bag_contents"][key], slots);
    }
    pages
}

fn append_loadout_sets(
    pages: &mut Vec<Inventory>,
    sets: &Value,
    category: &'static str,
    worn: &str,
    slots: [&str; 4],
) {
    let active = pages
        .iter()
        .find(|inventory| inventory.category == worn)
        .map(|inventory| inventory.items.clone());
    let equipped_set = sets["equipped_set"]
        .as_u64()
        .and_then(|set| usize::try_from(set).ok())
        .filter(|set| (1..=36).contains(set));
    let last_set = sets
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, _)| id.parse::<usize>().ok())
        .filter(|set| (1..=36).contains(set))
        .chain(equipped_set)
        .max();
    let Some(last_set) = last_set else { return };
    for first_set in (1..=last_set).step_by(9) {
        let items = slots
            .iter()
            .enumerate()
            .flat_map(|(row, slot)| {
                let active = active.as_ref();
                (first_set..first_set + 9).map(move |set| {
                    if Some(set) == equipped_set
                        && let Some(item) = active.and_then(|items| items.get(row))
                    {
                        return item.clone();
                    }
                    public_item_data::decode_for_viewer(&sets[set.to_string()][*slot])?
                        .into_iter()
                        .next()
                        .flatten()
                })
            })
            .collect();
        pages.push(Inventory {
            name: format!("{category} {}", first_set.div_ceil(9)),
            category,
            items,
            equipped_set,
            first_set: Some(first_set),
        });
    }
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
            let overview = overview(member, profile, levels);
            let bank_history = profile["banking"]["transactions"]
                .as_array()
                .into_iter()
                .flatten()
                .rev()
                .take(7)
                .filter_map(|transaction| {
                    Some(format!(
                        "{} {} · {}",
                        clean(transaction["initiator_name"].as_str()?, 28),
                        human(transaction["action"].as_str()?),
                        coins(number(&transaction["amount"])?),
                    ))
                })
                .collect();
            let liquid_coins = [
                number(&member["currencies"]["coin_purse"]),
                number(&member["profile"]["bank_account"]),
                number(&profile["banking"]["balance"]),
            ]
            .into_iter()
            .flatten()
            .reduce(|a, b| a + b);
            let mut essence = Vec::new();
            for name in ESSENCE_ORDER {
                let value = &member["currencies"]["essence"][name.to_ascii_lowercase()];
                let value = if value.is_null() {
                    &member["currencies"]["essence"][name]
                } else {
                    value
                };
                add(&mut essence, &human(name), &value["current"], "");
            }
            let mut badge_details = HashMap::new();
            skill_badge_details(member, levels, &mut badge_details);
            let slayers = slayer_badges(member, &mut badge_details);
            let pets = pets::from_api(&member["pets_data"]["pets"]);
            let collections = collection_sections(
                profile,
                COLLECTION_DEFINITIONS.get().unwrap_or(&Value::Null),
            );
            let collection_fallback = member["collection"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(name, value)| Some((human(name), coins(number(value)?))))
                .collect();
            let mut inventories = inventory_pages(&member["inventory"]);
            let sacks = member["inventory"]["sacks_counts"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(id, count)| Some((id.clone(), number(count)?)))
                .filter(|(_, count)| *count > 0.0)
                .take(1024)
                .collect();
            let loadout = &member["loadout"];
            if loadout["armor"].is_object() {
                inventories.retain(|inventory| inventory.category != "Wardrobe");
            }
            append_loadout_sets(
                &mut inventories,
                &loadout["armor"],
                "Wardrobe",
                "Armor",
                ["HELMET", "CHESTPLATE", "LEGGINGS", "BOOTS"],
            );
            append_loadout_sets(
                &mut inventories,
                &loadout["equipment"],
                "Equipment Sets",
                "Equipment",
                [
                    "EQUIPMENT_SLOT_1",
                    "EQUIPMENT_SLOT_2",
                    "EQUIPMENT_SLOT_3",
                    "EQUIPMENT_SLOT_4",
                ],
            );
            let skills = skill_rows(member, levels);
            let mut combat = dungeon_rows(member);
            let panels = panels::Panels::from_member(member, &combat);
            add(
                &mut combat,
                "Magical Power",
                &member["accessory_bag_storage"]["highest_magical_power"],
                "",
            );
            combat.extend(slayers.iter().cloned());
            let bestiary = bestiary::Bestiary::read(&member["bestiary"]);
            let stats = &member["player_stats"];
            let combat = [
                combat,
                Rows::new(),
                crimson_rows(member),
                creature_rows(&stats["kills"], &stats["deaths"]),
            ];
            let sections = [
                Rows::new(),
                Rows::new(),
                Rows::new(),
                Rows::new(),
                collection_fallback,
                Rows::new(),
                Rows::new(),
                Rows::new(),
                Rows::new(),
                Rows::new(),
                Rows::new(),
                Rows::new(),
                Rows::new(),
            ];
            Some(Profile {
                name: clean(profile["cute_name"].as_str().unwrap_or("Unknown"), 20),
                selected: profile["selected"].as_bool() == Some(true),
                mode,
                level,
                overview,
                bank_history,
                liquid_coins,
                sacks,
                essence,
                skills,
                slayers,
                sections,
                combat,
                bestiary,
                collections,
                pets,
                mining_gear: panels::mining_gear(&inventories),
                inventories,
                rift_inventories: inventory_pages(&member["rift"]["inventory"]),
                panels,
                badge_details,
                skin: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catacombs_xp_matches_the_reference_boundaries_without_overflow() {
        assert_eq!(catacombs_level(50), (0, 1.0));
        assert_eq!(catacombs_level(125), (1, 1.0));
        assert_eq!(catacombs_level(126).0, 2);
        assert_eq!(catacombs_level(769_809_640), (50, 1.0));
    }

    #[test]
    fn collection_and_minion_totals_include_other_members() {
        let profile = serde_json::json!({"members": {
            "first": {"collection":{"WHEAT":75}, "player_data":{"crafted_generators":["WHEAT_1","WHEAT_2"]}},
            "second": {"collection":{"WHEAT":25}, "player_data":{"crafted_generators":["WHEAT_1","WHEAT_3"]}}
        }});
        let definitions = serde_json::json!({"collections":{"FARMING":{"items":{"WHEAT":{
            "name":"Wheat", "tiers":[{"tier":1,"amountRequired":50},{"tier":2,"amountRequired":150}]
        }}}}});
        let sections = collection_sections(&profile, &definitions);
        assert_eq!(
            sections[0],
            vec![("Wheat".to_owned(), "100 · 50.00% to Tier 2".to_owned())]
        );
        assert_eq!(
            sections[6],
            vec![("Wheat".to_owned(), "Highest unlocked: 3".to_owned())]
        );
    }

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
            result[0].combat[0]
                .iter()
                .find(|(floor, _)| floor == "M7")
                .map(|(_, result)| result.as_str()),
            Some("51 completions")
        );
        assert!(result[1].overview.is_empty());
        assert!(result[1].inventories.is_empty());
    }

    #[test]
    fn overview_uses_authoritative_bank_cookie_and_kill_counters() {
        let member = serde_json::json!({
            "profile": {"cookie_buff_active": false, "bank_account": 12_500_000, "first_join": 1_600_000_000_000_u64},
            "currencies": {"coin_purse": 5_000},
            "leveling": {"experience": 245},
            "player_data": {"experience": {"SKILL_MINING": 176, "SKILL_SOCIAL": 51}},
            "player_stats": {"kills": {"total": 400, "zombie": 250}, "deaths": {"total": 20}}
        });
        let profile = serde_json::json!({"banking": {"balance": 500_000_000}});
        let levels = serde_json::json!({"skills": {
            "MINING": {"levels": [{"level": 2, "totalExpRequired": 175}]},
            "SOCIAL": {"levels": [{"level": 1, "totalExpRequired": 50}]}
        }});
        let rows: std::collections::BTreeMap<_, _> =
            overview(&member, &profile, &levels).into_iter().collect();
        assert_eq!(rows["Bank"], "12.50M/500.00M");
        assert_eq!(rows["Cookie Buff"], "Inactive");
        assert_eq!(rows["SkyBlock Level"], "2.45");
        assert_eq!(rows["Skill Avg"], "2.00");
        assert_eq!(rows["K/D"], "400/20 (20.00)");
    }

    #[test]
    fn public_ender_chest_keeps_the_45_slot_page_boundary() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use std::io::Write;

        // A root compound with the inventory list "i" and 46 empty slots.
        let mut nbt = b"\x0a\x00\x00\x09\x00\x01i\x0a\x00\x00\x00\x2e".to_vec();
        nbt.extend([0; 47]);
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gzip.write_all(&nbt).unwrap();
        let inventory = serde_json::json!({
            "ender_chest_contents": {"data": STANDARD.encode(gzip.finish().unwrap())}
        });

        let pages = inventory_pages(&inventory);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].name, "Ender Chest 1");
        assert_eq!(pages[0].items.len(), 45);
        assert_eq!(pages[1].name, "Ender Chest 2");
        assert_eq!(pages[1].items.len(), 1);
    }
}
