//! Skysoft Item List: right-hand catalogue, search and local Info/Recipes/Uses navigation.
use crate::{
    economy::{self, Entry, Market, Settings},
    leap::hit,
};
use mod_api::{ClientHost, DrawContext, ScreenView, Text};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

#[derive(Clone, Copy, PartialEq)]
struct LayoutKey {
    size: [f32; 2],
    container: [f32; 4],
    columns: usize,
    rows: usize,
    top: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PriceKey {
    index: usize,
    market: (u64, [bool; 3]),
    options: [bool; 3],
}

struct VisibleCell {
    key: usize,
    rect: [f32; 4],
    background: u32,
    favorite: bool,
    icon: Option<mod_api::ItemStack>,
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub panel: [f32; 4],
    pub search: [f32; 4],
    pub previous: [f32; 4],
    pub next: [f32; 4],
    pub config: [f32; 4],
    pub columns: usize,
    pub rows: usize,
}
impl Layout {
    pub fn create([width, height]: [f32; 2], container: [f32; 4], s: &Settings) -> Option<Self> {
        Self::below([width, height], container, s, 4.0)
    }

    fn below(
        [width, height]: [f32; 2],
        container: [f32; 4],
        s: &Settings,
        top: f32,
    ) -> Option<Self> {
        let columns = s.columns.min(
            ((width - 4.0 - container[0] - container[2] - 5.0) / 18.0)
                .floor()
                .max(0.0) as usize,
        );
        if columns < 2 {
            return None;
        }
        let w = columns as f32 * 18.0;
        let x = width - 4.0 - w;
        let navigation_y = height - 4.0 - 20.0 - 3.0 - 16.0;
        let available = ((navigation_y - 3.0 - top) / 18.0).floor().max(0.0) as usize;
        let rows = if s.rows == 0 {
            available
        } else {
            available.min(s.rows)
        };
        if rows < 2 {
            return None;
        }
        let nav = if rows == available {
            navigation_y
        } else {
            top + rows as f32 * 18.0 + 3.0
        };
        let bw = 24.0_f32.min((w - 6.0) / 3.0);
        Some(Self {
            panel: [x, top, w, nav + 16.0 - top],
            search: [x, height - 24.0, w - 27.0, 20.0],
            previous: [x, nav, bw, 16.0],
            next: [x + w - bw, nav, bw, 16.0],
            config: [x + w - 24.0, height - 24.0, 24.0, 20.0],
            columns,
            rows,
        })
    }
    fn slot(self, index: usize) -> [f32; 4] {
        [
            self.panel[0] + (index % self.columns) as f32 * 18.0,
            self.panel[1] + (index / self.columns) as f32 * 18.0,
            18.0,
            18.0,
        ]
    }
    fn page_size(self) -> usize {
        self.columns * self.rows
    }
    fn visible(self, page: usize, total: usize) -> Range<usize> {
        let start = page.saturating_mul(self.page_size()).min(total);
        start..start.saturating_add(self.page_size()).min(total)
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Info,
    Recipes,
    Uses,
    Settings,
}

pub struct Browser {
    pub settings: Settings,
    loaded: bool,
    keys: HashMap<String, mod_api::ItemKey>,
    icons: HashMap<String, Option<mod_api::ItemStack>>,
    pub focused: bool,
    hidden: bool,
    pub query: String,
    cursor: usize,
    select_all: bool,
    page: usize,
    page_label: ((usize, usize), String),
    revision: u64,
    search_index: Vec<SearchEntry>,
    entries_by_id: HashMap<String, usize>,
    recipes: RecipeIndex,
    loading_skyblock: bool,
    favorites_changed: bool,
    search_revision: String,
    normalized_query: String,
    results: Vec<usize>,
    pub layout: Option<Layout>,
    layout_key: Option<LayoutKey>,
    visible_key: Option<(usize, LayoutKey)>,
    visible_cells: Vec<VisibleCell>,
    hovered: Option<usize>,
    tooltip_entry: Option<PriceKey>,
    tooltip_lines: Vec<Text>,
    price_key: Option<PriceKey>,
    price_lines: Vec<String>,
    info_id: String,
    highlight_menu: Option<mod_api::MenuRef>,
    highlight_slots: crate::inventory_perf::Slots<String>,
    selected: Option<usize>,
    selected_id: Option<String>,
    tab: Tab,
    detail_page: usize,
    scroll: usize,
    history: Vec<String>,
    links: Vec<([f32; 4], usize)>,
    size: [f32; 2],
    favorites: HashSet<String>,
    document: Value,
    last_click: Option<(u64, [f32; 2])>,
    highlight_inventory: bool,
    consumed_buttons: HashSet<i32>,
}
impl Default for Browser {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            loaded: false,
            keys: HashMap::new(),
            icons: HashMap::new(),
            focused: false,
            hidden: false,
            query: String::new(),
            cursor: 0,
            select_all: false,
            page: 0,
            page_label: ((0, 0), String::new()),
            revision: u64::MAX,
            search_index: Vec::new(),
            entries_by_id: HashMap::new(),
            recipes: RecipeIndex::default(),
            loading_skyblock: true,
            favorites_changed: false,
            search_revision: String::new(),
            normalized_query: String::new(),
            results: vec![],
            layout: None,
            layout_key: None,
            visible_key: None,
            visible_cells: Vec::new(),
            hovered: None,
            tooltip_entry: None,
            tooltip_lines: Vec::new(),
            price_key: None,
            price_lines: Vec::new(),
            info_id: String::new(),
            highlight_menu: None,
            highlight_slots: Default::default(),
            selected: None,
            selected_id: None,
            tab: Tab::Info,
            detail_page: 0,
            scroll: 0,
            history: vec![],
            links: vec![],
            size: [0.0; 2],
            favorites: HashSet::new(),
            document: json!({}),
            last_click: None,
            highlight_inventory: false,
            consumed_buttons: HashSet::new(),
        }
    }
}
struct SearchEntry {
    name: String,
    text: String,
    rarity: u32,
}

impl From<&Entry> for SearchEntry {
    fn from(entry: &Entry) -> Self {
        Self {
            name: entry.name.to_lowercase(),
            text: entry.searchable(),
            rarity: rarity_color(entry),
        }
    }
}

fn search(
    entries: &[Entry],
    index: &[SearchEntry],
    query: &str,
    favorites: &HashSet<String>,
) -> Vec<usize> {
    let tokens = query.split_whitespace().collect::<Vec<_>>();
    let plain = tokens
        .iter()
        .copied()
        .filter(|t| !t.starts_with(['@', '#']))
        .map(|token| (token, format!(" {token}")))
        .collect::<Vec<_>>();
    let mut ranked = entries
        .iter()
        .zip(index)
        .enumerate()
        .filter_map(|(i, (e, indexed))| {
            if !tokens.iter().all(|t| {
                if let Some(t) = t.strip_prefix('@') {
                    (if e.vanilla {
                        "vanilla minecraft"
                    } else {
                        "skyblock hypixel"
                    })
                    .contains(t)
                } else if let Some(t) = t.strip_prefix('#') {
                    e.tags.contains(t)
                } else {
                    indexed.text.contains(t)
                }
            }) {
                return None;
            }
            let name = indexed.name.as_str();
            let rank = if plain.is_empty() {
                2
            } else if plain.iter().all(|(token, _)| name == *token) {
                0
            } else if plain
                .iter()
                .all(|(token, prefixed)| name.starts_with(token) || name.contains(prefixed))
            {
                1
            } else {
                2
            };
            Some((!favorites.contains(&e.id), rank, name, i))
        })
        .collect::<Vec<_>>();
    ranked.sort();
    ranked.into_iter().map(|(_, _, _, i)| i).collect()
}
impl Browser {
    pub fn init(&mut self, host: &dyn ClientHost, settings: &Settings) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.settings = settings.clone();
        self.keys = host
            .item_keys()
            .into_iter()
            .filter_map(|key| Some((mod_api::__private::item_key_id(key)?.to_owned(), key)))
            .collect();
        self.icons.clear();
        if let Some(doc) = mod_api::ConfigPath::new("skyblock_core/item_list.json")
            .ok()
            .and_then(|p| host.data_files().read(&p).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
        {
            self.favorites = doc["favorites"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            for (key, target) in [
                ("npc_sell_price", &mut self.settings.npc),
                ("bazaar_sell_price", &mut self.settings.bazaar_sell),
                ("bazaar_buy_price", &mut self.settings.bazaar_buy),
            ] {
                if let Some(value) = doc[key].as_bool() {
                    *target = value;
                }
            }
            self.document = doc;
        }
    }
    fn save(&mut self, host: &dyn ClientHost) {
        let mut favorites = self.favorites.iter().collect::<Vec<_>>();
        favorites.sort();
        self.document["favorites"] = json!(favorites);
        self.document["npc_sell_price"] = json!(self.settings.npc);
        self.document["bazaar_sell_price"] = json!(self.settings.bazaar_sell);
        self.document["bazaar_buy_price"] = json!(self.settings.bazaar_buy);
        if let (Ok(path), Ok(bytes)) = (
            mod_api::ConfigPath::new("skyblock_core/item_list.json"),
            serde_json::to_vec_pretty(&self.document),
        ) {
            if let Err(e) = host.data_files().write(&path, &bytes) {
                eprintln!("skyblock_core: cannot save Item List: {e:?}");
            }
        }
    }
    pub fn close(&mut self) {
        self.focused = false;
        self.selected = None;
        self.tab = Tab::Info;
        self.hovered = None;
        self.layout = None;
        self.layout_key = None;
        self.visible_key = None;
        self.visible_cells.clear();
        self.highlight_menu = None;
        self.highlight_slots.clear();
        self.links.clear();
        self.consumed_buttons.clear();
    }
    pub fn viewer(&self) -> bool {
        self.selected.is_some() || self.tab == Tab::Settings
    }
    pub fn apply_visibility(&mut self, settings: &Settings) {
        self.settings.enabled = settings.enabled;
        self.settings.browser = settings.browser;
        if !settings.item_list_enabled() {
            self.close();
        }
    }
    pub fn suppress_tooltip(&self, mouse: [f32; 2]) -> bool {
        self.viewer()
            || self.layout.is_some_and(|l| {
                hit(l.panel, mouse) || hit(l.search, mouse) || hit(l.config, mouse)
            })
    }
    fn update(&mut self, m: &Market) {
        let catalogue_changed = self.revision != m.entries_revision;
        if catalogue_changed || self.search_revision != self.query || self.favorites_changed {
            self.visible_key = None;
            if catalogue_changed {
                self.search_index = m.entries.iter().map(SearchEntry::from).collect();
                self.entries_by_id = m
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| (entry.id.clone(), index))
                    .collect();
                self.loading_skyblock = m.entries.iter().all(|e| e.vanilla);
                self.icons.clear();
                self.tooltip_entry = None;
                self.price_key = None;
                if self.selected.is_some() {
                    self.selected = self
                        .selected_id
                        .as_ref()
                        .and_then(|id| self.entries_by_id.get(id).copied());
                }
                self.hovered = None;
            }
            if self.search_revision != self.query {
                self.page = 0;
                self.normalized_query = self.query.to_lowercase();
            }
            self.results = search(
                &m.entries,
                &self.search_index,
                &self.normalized_query,
                &self.favorites,
            );
            self.revision = m.entries_revision;
            self.search_revision = self.query.clone();
            self.favorites_changed = false;
        }
    }
    pub fn render(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        screen: &ScreenView<'_>,
        m: &Market,
        top: f32,
    ) {
        self.size = draw.size();
        self.update(m);
        if self.viewer() {
            self.render_viewer(host, draw, screen.mouse, m);
            return;
        }
        if self.hidden || !self.settings.browser {
            self.layout = None;
            self.layout_key = None;
            return;
        }
        let Some(l) = self.layout_for(self.size, screen.rect, top) else {
            return;
        };
        let pages = self.results.len().div_ceil(l.page_size()).max(1);
        self.page = self.page.min(pages - 1);
        let page_key = self.layout_key.map(|layout| (self.page, layout));
        if self.visible_key != page_key {
            self.visible_key = page_key;
            self.visible_cells.clear();
            for (index, offset) in l.visible(self.page, self.results.len()).enumerate() {
                let key = self.results[offset];
                let entry = &m.entries[key];
                self.visible_cells.push(VisibleCell {
                    key,
                    rect: l.slot(index),
                    background: (self.search_index[key].rarity & 0xffffff) | 0x50000000,
                    favorite: self.favorites.contains(&entry.id),
                    icon: cached_icon(&mut self.icons, &self.keys, entry).cloned(),
                });
            }
        }
        self.hovered = None;
        for cell in &self.visible_cells {
            let rect = cell.rect;
            let [x, y, _, _] = rect;
            draw.fill(rect, cell.background);
            if let Some(icon) = &cell.icon {
                draw.item_stack(icon, [x + 1.0, y + 1.0], 16.0);
            }
            if cell.favorite {
                draw.text("★", [x + 10.0, y], 0xffffff55, true);
            }
            if hit(rect, screen.mouse) {
                draw.fill(rect, 0x55ffffff);
                self.hovered = Some(cell.key);
            }
        }
        let _ = draw.widget_button(
            l.previous,
            &Text::literal("<"),
            self.page > 0,
            hit(l.previous, screen.mouse),
        );
        let _ = draw.widget_button(
            l.next,
            &Text::literal(">"),
            self.page + 1 < pages,
            hit(l.next, screen.mouse),
        );
        if self.page_label.0 != (self.page, pages) {
            self.page_label = ((self.page, pages), format!("{}/{}", self.page + 1, pages));
        }
        let label = &self.page_label.1;
        let width = draw.text_width(label);
        draw.text(
            label,
            [l.panel[0] + (l.panel[2] - width) / 2.0, l.previous[1] + 4.0],
            0xffffffff,
            true,
        );
        draw.fill(l.search, if self.focused { 0xff888888 } else { 0xff333333 });
        draw.fill(
            [
                l.search[0] + 1.0,
                l.search[1] + 1.0,
                l.search[2] - 2.0,
                l.search[3] - 2.0,
            ],
            0xee000000,
        );
        let _ = draw.push_clip(l.search);
        draw.text(
            if self.query.is_empty() && !self.focused {
                "Search..."
            } else {
                &self.query
            },
            [l.search[0] + 4.0, l.search[1] + 6.0],
            if self.select_all {
                0xffffff55
            } else {
                0xffffffff
            },
            true,
        );
        if self.focused && host.millis() % 1000 < 500 {
            let x = l.search[0]
                + 4.0
                + draw.text_width(&self.query[..self.cursor.min(self.query.len())]);
            draw.fill([x, l.search[1] + 5.0, 1.0, 10.0], 0xffffffff);
        }
        let _ = draw.pop_clip();
        let _ = draw.widget_button(
            l.config,
            &Text::literal("⚙"),
            true,
            hit(l.config, screen.mouse),
        );
        if self.loading_skyblock {
            draw.text("Loading SkyBlock...", [l.panel[0], 4.0], 0xffaaaaaa, true);
        }
        if let Some(key) = self.hovered {
            let _ = draw.gui_tooltip(self.prepare_tooltip(key, m), screen.mouse);
        }
        if self.highlight_inventory && !self.query.is_empty() {
            if let Some(menu) = host.screen_menu() {
                if self.highlight_menu != Some(menu) {
                    self.highlight_menu = Some(menu);
                    self.highlight_slots.clear();
                }
                for (i, rect) in menu
                    .slot_boxes(host)
                    .unwrap_or_default()
                    .into_iter()
                    .enumerate()
                {
                    if let Some(rect) = rect {
                        if self
                            .highlight_slots
                            .observe(i, menu.slot(host, i).flatten(), |stack| {
                                stack
                                    .display_name_plain(host)
                                    .unwrap_or_default()
                                    .to_lowercase()
                            })
                            .is_some_and(|name| name.contains(&self.normalized_query))
                        {
                            draw.fill(rect, 0x6055ff55);
                        }
                    }
                }
            }
        }
    }
    fn layout_for(&mut self, size: [f32; 2], container: [f32; 4], top: f32) -> Option<Layout> {
        let key = LayoutKey {
            size,
            container,
            columns: self.settings.columns,
            rows: self.settings.rows,
            top,
        };
        if self.layout_key != Some(key) {
            self.layout_key = Some(key);
            self.layout = if top == 4.0 {
                Layout::create(size, container, &self.settings)
            } else {
                Layout::below(size, container, &self.settings, top)
            };
        }
        self.layout
    }

    fn prepare_prices(&mut self, index: usize, market: &Market) -> PriceKey {
        let key = PriceKey {
            index,
            market: market.price_stamp(),
            options: [
                self.settings.npc,
                self.settings.bazaar_sell,
                self.settings.bazaar_buy,
            ],
        };
        if self.price_key != Some(key) {
            let entry = &market.entries[index];
            self.price_lines.clear();
            self.price_lines
                .extend(entry_prices(market, entry, &self.settings));
            self.info_id.clear();
            self.info_id.push_str("§8");
            self.info_id.push_str(&entry.id);
            self.price_key = Some(key);
        }
        key
    }

    fn prepare_tooltip(&mut self, index: usize, market: &Market) -> &[Text] {
        let key = self.prepare_prices(index, market);
        if self.tooltip_entry != Some(key) {
            let entry = &market.entries[index];
            self.tooltip_lines.clear();
            self.tooltip_lines.push(Text::literal(entry.name.clone()));
            self.tooltip_lines
                .extend(entry.lore.iter().cloned().map(Text::literal));
            self.tooltip_lines
                .extend(self.price_lines.iter().cloned().map(Text::literal));
            self.tooltip_lines
                .push(Text::literal("§8Click: Info · I: Info · A: Favorite"));
            self.tooltip_entry = Some(key);
        }
        &self.tooltip_lines
    }
    fn open(&mut self, index: usize, m: &Market) {
        if self.selected.is_some() {
            if let Some(id) = &self.selected_id {
                self.history.push(id.clone());
            }
        }
        self.selected = Some(index);
        self.selected_id = m.entries.get(index).map(|e| e.id.clone());
        self.focused = false;
        self.tab = Tab::Info;
        self.scroll = 0;
        self.detail_page = 0;
    }
    pub fn click(
        &mut self,
        host: &dyn ClientHost,
        m: &Market,
        mouse: [f32; 2],
        button: i32,
    ) -> bool {
        self.update(m);
        if self.viewer() {
            self.consumed_buttons.insert(button);
            let panel = self.viewer_rect();
            if hit(
                [panel[0] + panel[2] - 22.0, panel[1] + 4.0, 18.0, 18.0],
                mouse,
            ) {
                self.selected = None;
                self.tab = Tab::Info;
                return true;
            }
            for (i, tab) in [Tab::Info, Tab::Recipes, Tab::Uses].into_iter().enumerate() {
                if hit(
                    [
                        panel[0] + 8.0 + i as f32 * 80.0,
                        panel[1] + 30.0,
                        76.0,
                        18.0,
                    ],
                    mouse,
                ) {
                    self.tab = tab;
                    self.detail_page = 0;
                    self.scroll = 0;
                    return true;
                }
            }
            if self.tab == Tab::Settings {
                for i in 0..3 {
                    if hit(
                        [
                            panel[0] + 12.0,
                            panel[1] + 58.0 + i as f32 * 24.0,
                            panel[2] - 24.0,
                            20.0,
                        ],
                        mouse,
                    ) {
                        let flag = match i {
                            0 => &mut self.settings.npc,
                            1 => &mut self.settings.bazaar_sell,
                            _ => &mut self.settings.bazaar_buy,
                        };
                        *flag = !*flag;
                        self.save(host);
                        return true;
                    }
                }
            }
            if let Some((_, index)) = self.links.iter().find(|(rect, _)| hit(*rect, mouse)) {
                self.open(*index, m);
                return true;
            }
            if hit(
                [panel[0] + 8.0, panel[1] + panel[3] - 24.0, 24.0, 18.0],
                mouse,
            ) {
                self.detail_page = self.detail_page.saturating_sub(1);
            }
            if hit(
                [
                    panel[0] + panel[2] - 32.0,
                    panel[1] + panel[3] - 24.0,
                    24.0,
                    18.0,
                ],
                mouse,
            ) {
                self.detail_page = self.detail_page.saturating_add(1);
            }
            return true;
        }
        if self.hidden {
            return false;
        }
        let Some(l) = self.layout else {
            return false;
        };
        let inside = hit(l.panel, mouse) || hit(l.search, mouse) || hit(l.config, mouse);
        if !inside {
            self.focused = false;
            return false;
        }
        self.consumed_buttons.insert(button);
        if hit(l.search, mouse) {
            let doubled = self.last_click.is_some_and(|(t, p)| {
                host.millis().saturating_sub(t) < 250
                    && (p[0] - mouse[0]).abs() < 4.0
                    && (p[1] - mouse[1]).abs() < 4.0
            });
            self.last_click = Some((host.millis(), mouse));
            self.focused = true;
            self.cursor = self.query.len();
            if button == 1 {
                self.query.clear();
                self.cursor = 0;
            } else if doubled {
                self.highlight_inventory = !self.highlight_inventory;
            }
        } else {
            self.focused = false;
            if hit(l.config, mouse) {
                self.tab = Tab::Settings;
            } else if hit(l.previous, mouse) {
                self.page = self.page.saturating_sub(1);
            } else if hit(l.next, mouse) {
                self.page = self.page.saturating_add(1);
            } else {
                for (i, index) in self
                    .results
                    .iter()
                    .skip(self.page * l.page_size())
                    .take(l.page_size())
                    .copied()
                    .enumerate()
                {
                    if hit(l.slot(i), mouse) {
                        self.open(index, m);
                        break;
                    }
                }
            }
        }
        let _ = m;
        true
    }
    pub fn release(&mut self, button: i32) -> bool {
        self.consumed_buttons.remove(&button)
    }
    pub fn char_typed(&mut self, c: char) -> bool {
        if !self.focused {
            return self.viewer();
        }
        if !c.is_control() && self.query.chars().count() < 128 {
            if self.select_all {
                self.query.clear();
                self.cursor = 0;
                self.select_all = false;
            }
            self.query.insert(self.cursor, c);
            self.cursor += c.len_utf8();
        }
        true
    }
    pub fn key(&mut self, host: &dyn ClientHost, key: &str, modifiers: u32, m: &Market) -> bool {
        if !self.settings.item_list_enabled() {
            return false;
        }
        self.update(m);
        if self.viewer() {
            if crate::vanilla_key_matches(host, "key.inventory", key) {
                self.selected = None;
                self.tab = Tab::Info;
                return true;
            }
            match key {
                "key.keyboard.escape" => {
                    self.selected = None;
                    self.tab = Tab::Info;
                }
                "key.keyboard.backspace" => {
                    if let Some(id) = self.history.pop() {
                        self.selected = self.entries_by_id.get(&id).copied();
                        self.selected_id = Some(id);
                        self.detail_page = 0;
                    } else {
                        self.selected = None;
                        self.tab = Tab::Info;
                    }
                }
                "key.keyboard.left" => self.detail_page = self.detail_page.saturating_sub(1),
                "key.keyboard.right" => self.detail_page = self.detail_page.saturating_add(1),
                _ => {}
            }
            return true;
        }
        if self.focused {
            match key {
                "key.keyboard.escape" | "key.keyboard.enter" => self.focused = false,
                "key.keyboard.a" if modifiers & 2 != 0 => self.select_all = true,
                "key.keyboard.v" if modifiers & 2 != 0 => {
                    if let Some(text) = host.clipboard_text() {
                        for c in text.chars() {
                            self.char_typed(c);
                        }
                    }
                }
                "key.keyboard.backspace" => {
                    if self.select_all {
                        self.query.clear();
                        self.cursor = 0;
                        self.select_all = false;
                    } else if self.cursor > 0 {
                        let before = self.query[..self.cursor]
                            .char_indices()
                            .last()
                            .map_or(0, |(i, _)| i);
                        self.query.drain(before..self.cursor);
                        self.cursor = before;
                    }
                }
                "key.keyboard.delete" => {
                    if self.select_all {
                        self.query.clear();
                        self.cursor = 0;
                        self.select_all = false;
                    } else if let Some(c) = self.query[self.cursor..].chars().next() {
                        self.query.drain(self.cursor..self.cursor + c.len_utf8());
                    }
                }
                "key.keyboard.home" => self.cursor = 0,
                "key.keyboard.end" => self.cursor = self.query.len(),
                "key.keyboard.left" => {
                    self.cursor = self.query[..self.cursor]
                        .char_indices()
                        .last()
                        .map_or(0, |(i, _)| i)
                }
                "key.keyboard.right" => {
                    self.cursor += self.query[self.cursor..]
                        .chars()
                        .next()
                        .map_or(0, char::len_utf8)
                }
                _ => {}
            }
            return true;
        }
        if key == "key.keyboard.keypad.decimal" {
            self.hidden = !self.hidden;
            return true;
        }
        if self.hidden {
            return false;
        }
        match key {
            "key.keyboard.tab" if self.layout.is_some() => {
                self.focused = true;
                self.cursor = self.query.len();
                true
            }
            "key.keyboard.left" if self.layout.is_some() => {
                self.page = self.page.saturating_sub(1);
                true
            }
            "key.keyboard.right" if self.layout.is_some() => {
                self.page = self.page.saturating_add(1);
                true
            }
            "key.keyboard.i" => {
                let selected = self.hovered.or_else(|| {
                    host.screen_menu()
                        .and_then(|menu| {
                            menu.hovered_slot(host)
                                .and_then(|i| menu.slot(host, i).flatten())
                        })
                        .and_then(|stack| economy::api_id(&stack))
                        .and_then(|id| m.entries.iter().position(|e| e.id == id))
                });
                if let Some(index) = selected {
                    self.open(index, m);
                    true
                } else {
                    false
                }
            }
            "key.keyboard.a" if self.hovered.is_some() => {
                let id = &m.entries[self.hovered.unwrap()].id;
                if !self.favorites.remove(id) {
                    self.favorites.insert(id.clone());
                }
                self.favorites_changed = true;
                self.save(host);
                true
            }
            _ => false,
        }
    }
    pub fn scroll(&mut self, mouse: [f32; 2], amount: f64) -> bool {
        if self.viewer() {
            if amount > 0.0 {
                self.scroll = self.scroll.saturating_sub(2);
            } else {
                self.scroll = self.scroll.saturating_add(2);
            }
            return true;
        }
        if self.layout.is_some_and(|l| hit(l.panel, mouse)) {
            if amount > 0.0 {
                self.page = self.page.saturating_sub(1);
            } else {
                self.page = self.page.saturating_add(1);
            }
            true
        } else {
            false
        }
    }
    fn viewer_rect(&self) -> [f32; 4] {
        let w = (self.size[0] - 16.0).clamp(0.0, 450.0);
        let h = (self.size[1] - 16.0).clamp(0.0, 330.0);
        [(self.size[0] - w) / 2.0, (self.size[1] - h) / 2.0, w, h]
    }
    fn render_viewer(
        &mut self,
        _host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
        m: &Market,
    ) {
        let [x, y, w, h] = self.viewer_rect();
        self.links.clear();
        draw.fill([0.0, 0.0, self.size[0], self.size[1]], 0xc0000000);
        draw.fill([x, y, w, h], 0xf0202028);
        let _ = draw.widget_button(
            [x + w - 22.0, y + 4.0, 18.0, 18.0],
            &Text::literal("×"),
            true,
            false,
        );
        if self.tab == Tab::Settings {
            draw.text(
                "Item List · Price Lines",
                [x + 8.0, y + 10.0],
                0xffffffff,
                true,
            );
            for (i, (label, value)) in [
                ("NPC Sell Price", self.settings.npc),
                ("Bazaar Sell Price", self.settings.bazaar_sell),
                ("Bazaar Buy Price", self.settings.bazaar_buy),
            ]
            .into_iter()
            .enumerate()
            {
                let _ = draw.widget_button(
                    [x + 12.0, y + 58.0 + i as f32 * 24.0, w - 24.0, 20.0],
                    &Text::literal(format!("[{}] {label}", if value { "x" } else { " " })),
                    true,
                    false,
                );
            }
            return;
        }
        let Some(index) = self.selected.filter(|&index| index < m.entries.len()) else {
            self.selected = None;
            return;
        };
        let entry = &m.entries[index];
        if let Some(icon) = cached_icon(&mut self.icons, &self.keys, entry) {
            draw.item_stack(icon, [x + 6.0, y + 5.0], 20.0);
        }
        draw.text(
            &entry.name,
            [x + 30.0, y + 10.0],
            self.search_index[index].rarity,
            true,
        );
        for (i, (label, tab)) in [
            ("Info", Tab::Info),
            ("Recipes", Tab::Recipes),
            ("Uses", Tab::Uses),
        ]
        .into_iter()
        .enumerate()
        {
            let _ = draw.widget_button(
                [x + 8.0 + i as f32 * 80.0, y + 30.0, 76.0, 18.0],
                &Text::literal(label),
                true,
                self.tab == tab,
            );
        }
        let _ = draw.push_clip([x + 6.0, y + 54.0, w - 12.0, h - 82.0]);
        if self.tab == Tab::Info {
            self.prepare_prices(index, m);
            let total = 2 + self.price_lines.len() + entry.lore.len();
            self.scroll = self.scroll.min(total.saturating_sub(3));
            let lines = std::iter::once(self.info_id.as_str())
                .chain(self.price_lines.iter().map(String::as_str))
                .chain(std::iter::once(""))
                .chain(entry.lore.iter().map(String::as_str));
            for (i, line) in lines.skip(self.scroll).enumerate() {
                let top = y + 58.0 + i as f32 * 12.0;
                if top >= y + h - 28.0 {
                    break;
                }
                draw.text(line, [x + 10.0, top], 0xffffffff, true);
            }
        } else {
            self.recipes.update(m);
            let recipes = self.recipes.for_item(&entry.id, self.tab);
            if recipes.is_empty() {
                draw.text(
                    "No recipe / use in the catalogue",
                    [x + 10.0, y + 60.0],
                    0xffaaaaaa,
                    true,
                );
            } else {
                self.detail_page = self.detail_page.min(recipes.len() - 1);
                let recipe = &self.recipes.recipes[recipes[self.detail_page]];
                draw.text(
                    &format!(
                        "{} · {}/{}",
                        recipe.kind,
                        self.detail_page + 1,
                        recipes.len()
                    ),
                    [x + 10.0, y + 58.0],
                    0xffaaaaaa,
                    true,
                );
                let lines = &recipe.lines;
                self.scroll = self.scroll.min(lines.len().saturating_sub(1));
                for (i, (id, count)) in lines.iter().skip(self.scroll).enumerate() {
                    let rect = [x + 10.0, y + 76.0 + i as f32 * 23.0, w - 20.0, 21.0];
                    if rect[1] + rect[3] > y + h - 40.0 {
                        break;
                    }
                    if let Some(&index) = self.entries_by_id.get(id) {
                        let e = &m.entries[index];
                        if hit(rect, mouse) {
                            draw.fill(rect, 0x40ffffff);
                        }
                        if let Some(icon) = cached_icon(&mut self.icons, &self.keys, e) {
                            draw.item_stack(icon, [rect[0] + 1.0, rect[1] + 1.0], 18.0);
                        }
                        draw.text(
                            &format!("{} ×{}", e.name, count),
                            [rect[0] + 24.0, rect[1] + 6.0],
                            0xffffffff,
                            true,
                        );
                        self.links.push((rect, index));
                    } else {
                        draw.text(
                            &format!("{id} ×{count}"),
                            [rect[0], rect[1] + 6.0],
                            0xffaaaaaa,
                            true,
                        );
                    }
                }
                draw.text(
                    &format!("{} / {}", self.detail_page + 1, recipes.len()),
                    [x + w / 2.0 - 14.0, y + h - 18.0],
                    0xffffffff,
                    true,
                );
                let costs = format!(
                    "Coins: {} · Time: {}s",
                    economy::coins(recipe.coins),
                    recipe.time
                );
                draw.text(&costs, [x + 40.0, y + h - 40.0], 0xffffff55, true);
            }
        }
        let _ = draw.pop_clip();
        let _ = draw.widget_button(
            [x + 8.0, y + h - 24.0, 24.0, 18.0],
            &Text::literal("<"),
            true,
            false,
        );
        let _ = draw.widget_button(
            [x + w - 32.0, y + h - 24.0, 24.0, 18.0],
            &Text::literal(">"),
            true,
            false,
        );
    }
}
fn cached_icon<'a>(
    icons: &'a mut HashMap<String, Option<mod_api::ItemStack>>,
    keys: &HashMap<String, mod_api::ItemKey>,
    entry: &Entry,
) -> Option<&'a mod_api::ItemStack> {
    if !icons.contains_key(&entry.id) {
        icons.insert(entry.id.clone(), economy::icon(entry, keys));
    }
    icons.get(&entry.id).and_then(Option::as_ref)
}
#[derive(Default)]
struct RecipeIndex {
    revision: Option<u64>,
    recipes: Vec<Recipe>,
    outputs: HashMap<String, Vec<usize>>,
    uses: HashMap<String, Vec<usize>>,
}

struct Recipe {
    kind: String,
    lines: Vec<(String, u32)>,
    coins: f64,
    time: u64,
}

impl RecipeIndex {
    fn update(&mut self, market: &Market) {
        if self.revision == Some(market.recipes_revision) {
            return;
        }
        self.recipes.clear();
        self.outputs.clear();
        self.uses.clear();
        for (index, recipe) in market.recipes.iter().enumerate() {
            let mut lines = recipe_ingredients(recipe);
            for (id, _) in &lines {
                self.uses.entry(id.clone()).or_default().push(index);
            }
            if let Some((id, count)) = recipe_output(recipe) {
                self.outputs.entry(id.clone()).or_default().push(index);
                lines.push((id, count));
            }
            self.recipes.push(Recipe {
                kind: recipe["type"].as_str().unwrap_or("Recipe").to_owned(),
                lines,
                coins: recipe["coins"].as_f64().unwrap_or(0.0),
                time: recipe["time"].as_u64().unwrap_or(0),
            });
        }
        self.revision = Some(market.recipes_revision);
    }

    fn for_item(&self, id: &str, tab: Tab) -> &[usize] {
        let index = if tab == Tab::Recipes {
            &self.outputs
        } else {
            &self.uses
        };
        index.get(id).map_or(&[], Vec::as_slice)
    }
}
fn rarity_color(e: &Entry) -> u32 {
    let all = e.lore.join(" ");
    for (name, color) in [
        ("MYTHIC", 0xffff55ff),
        ("LEGENDARY", 0xffffaa00),
        ("EPIC", 0xffaa00aa),
        ("RARE", 0xff5555ff),
        ("UNCOMMON", 0xff55ff55),
    ] {
        if all.contains(name) {
            return color;
        }
    }
    0xffffffff
}
fn entry_prices(
    market: &Market,
    entry: &Entry,
    settings: &Settings,
) -> impl Iterator<Item = String> {
    let estimate = if !entry.vanilla && !market.bazaar.contains_key(&entry.id) {
        let estimate =
            crate::valuation::estimate(market, &entry.components["minecraft:custom_data"], 1);
        (estimate.total > 0.0).then(|| {
            let suffix = if estimate.missing.is_empty() {
                ""
            } else {
                " (partial)"
            };
            format!(
                "§6Est. Item Value: §e{} Coins{suffix}",
                economy::coins(estimate.total)
            )
        })
    } else {
        None
    };
    market
        .price_lines(&entry.id, 1, settings)
        .into_iter()
        .chain(estimate)
}
pub fn recipe_ingredients(recipe: &Value) -> Vec<(String, u32)> {
    let mut counts = HashMap::<String, u32>::new();
    if let Some(pattern) = recipe["pattern"].as_array() {
        if let Some(keys) = recipe["keys"].as_array() {
            for key in pattern
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|n| keys.get(n as usize))
            {
                if let Some(id) = key["id"].as_str() {
                    *counts.entry(id.into()).or_default() +=
                        key["count"].as_u64().unwrap_or(1).min(u32::MAX as u64) as u32;
                }
            }
        }
    } else {
        for key in recipe
            .get("ingredients")
            .or_else(|| recipe.get("inputs"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some((id, count)) = ingredient(key) {
                *counts.entry(id).or_default() += count;
            }
        }
    }
    if let Some(input) = recipe.get("input").and_then(ingredient) {
        *counts.entry(input.0).or_default() += input.1;
    }
    for key in recipe
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some((id, count)) = ingredient(key) {
            *counts.entry(id).or_default() += count;
        }
    }
    let mut out = counts.into_iter().collect::<Vec<_>>();
    out.sort();
    out
}
fn ingredient(value: &Value) -> Option<(String, u32)> {
    let id = if value["type"] == "pet" {
        format!(
            "LVL_1_{}_{}",
            value["tier"].as_str()?,
            value["pet"].as_str()?
        )
    } else {
        value["id"].as_str()?.to_owned()
    };
    Some((
        id,
        value["count"].as_u64().unwrap_or(1).min(u32::MAX as u64) as u32,
    ))
}
fn recipe_output(recipe: &Value) -> Option<(String, u32)> {
    ingredient(recipe.get("result").or_else(|| recipe.get("output"))?)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_layout_follows_resize_and_reopens_after_either_toggle() {
        let mut browser = Browser::default();
        let container = [50.0, 40.0, 176.0, 160.0];
        let wide = browser.layout_for([640.0, 420.0], container, 4.0).unwrap();
        let narrow = browser.layout_for([300.0, 210.0], container, 4.0).unwrap();
        assert!(wide.columns > narrow.columns);
        assert!(wide.rows > narrow.rows);
        assert_eq!(
            browser
                .layout_for([300.0, 210.0], container, 4.0)
                .unwrap()
                .panel,
            narrow.panel
        );
        for (enabled, browser_enabled) in [(false, true), (true, false)] {
            browser.apply_visibility(&Settings {
                enabled,
                browser: browser_enabled,
                ..Settings::default()
            });
            assert!(browser.layout.is_none());
            assert!(browser.layout_key.is_none());
            browser.apply_visibility(&Settings::default());
            assert_eq!(
                browser
                    .layout_for([640.0, 420.0], container, 4.0)
                    .unwrap()
                    .panel,
                wide.panel
            );
        }
    }

    #[test]
    #[ignore = "manual CPU microbenchmark; run in release with --nocapture"]
    fn measure_hover_price_cpu() {
        use std::{hint::black_box, time::Instant};
        const FRAMES: u32 = 50_000;
        let mut market = Market::default();
        let id = "HYPERION";
        market.entries.push(Entry {
            id: id.into(),
            name: "Hyperion".into(),
            material: "minecraft:iron_sword".into(),
            lore: (0..15).map(|i| format!("Fixture lore line {i}")).collect(),
            components: json!({"minecraft:custom_data":{"id":id,"upgrade_level":10,"rarity_upgrades":1}}),
            vanilla: false,
            tags: String::new(),
        });
        market.lowest.insert(id.into(), 1_234_567_890.0);
        let mut browser = Browser::default();
        let mut lines = browser.prepare_tooltip(0, &market)[..16].to_vec();
        let baseline = Instant::now();
        for _ in 0..FRAMES {
            lines.extend(
                entry_prices(black_box(&market), &market.entries[0], &browser.settings)
                    .map(Text::literal),
            );
            lines.push(Text::literal("§8Click: Info · I: Info · A: Favorite"));
            black_box(&lines);
            lines.truncate(16);
        }
        let baseline = baseline.elapsed();
        let cached = Instant::now();
        for _ in 0..FRAMES {
            black_box(browser.prepare_tooltip(0, black_box(&market)));
        }
        let cached = cached.elapsed();
        let us = |d: std::time::Duration| d.as_secs_f64() * 1_000_000.0 / f64::from(FRAMES);
        eprintln!(
            "Item List, single stable hover CPU: {:.3} -> {:.3} µs/frame",
            us(baseline),
            us(cached)
        );
    }

    #[test]
    fn disabling_item_list_closes_its_settings_viewer_and_clears_input_state() {
        let mut browser = Browser {
            tab: Tab::Settings,
            focused: true,
            consumed_buttons: HashSet::from([0]),
            ..Browser::default()
        };
        let settings = Settings::load(&json!({"item_list": false, "chest_profit": true}));

        assert!(browser.viewer());
        browser.apply_visibility(&settings);
        assert!(!browser.viewer());
        assert!(!browser.suppress_tooltip([0.0, 0.0]));
        assert!(!browser.char_typed('a'));
        assert!(!browser.release(0));
    }

    #[test]
    fn item_list_toggle_closes_an_open_item_and_prices_stay_live_under_cached_lore() {
        let mut market = Market::default();
        market.entries.push(Entry {
            id: "TEST_ITEM".into(),
            name: "Test Item".into(),
            material: "minecraft:stone".into(),
            lore: vec!["Static lore".into()],
            components: Value::Null,
            vanilla: false,
            tags: String::new(),
        });
        let mut browser = Browser::default();
        let enabled = Settings::load(&json!({"item_list": true, "chest_profit": false}));
        assert!(enabled.item_list_enabled());
        browser.apply_visibility(&enabled);
        browser.update(&market);
        browser.open(0, &market);
        market.lowest.insert("TEST_ITEM".into(), 1234.0);
        let lines = browser.prepare_tooltip(0, &market);
        assert_eq!(lines[1].plain(), "Static lore");
        assert!(lines[2].plain().contains("1,234"));

        market.lowest.insert("TEST_ITEM".into(), 2345.0);
        market.revision += 1;
        browser.update(&market);
        assert!(
            browser.prepare_tooltip(0, &market)[2]
                .plain()
                .contains("2,345")
        );

        let disabled = Settings::load(&json!({"item_list": false, "chest_profit": true}));
        assert!(!disabled.item_list_enabled());
        assert!(disabled.profit);
        assert!(browser.viewer());
        browser.apply_visibility(&disabled);
        assert!(!browser.viewer());
        browser.apply_visibility(&enabled);
        assert!(!browser.viewer());
    }
    #[test]
    fn kat_pet_recipes_keep_their_tier_and_extra_items() {
        let r = json!({"type":"kat","input":{"type":"pet","pet":"SPIRIT","tier":"EPIC","count":1},
            "output":{"type":"pet","pet":"SPIRIT","tier":"LEGENDARY","count":1},
            "items":[{"id":"ENCHANTED_GOLD","count":10}]});
        assert_eq!(
            recipe_output(&r),
            Some(("LVL_1_LEGENDARY_SPIRIT".into(), 1))
        );
        assert_eq!(
            recipe_ingredients(&r),
            vec![
                ("ENCHANTED_GOLD".into(), 10),
                ("LVL_1_EPIC_SPIRIT".into(), 1)
            ]
        );
    }
    #[test]
    fn skysoft_layout_keeps_container_gap_and_does_not_overlay_tight_inventories() {
        let l = Layout::create(
            [426.0, 240.0],
            [125.0, 37.0, 176.0, 166.0],
            &Settings::default(),
        )
        .unwrap();
        assert_eq!(l.columns, 6);
        assert!(l.panel[0] >= 306.0);
        assert_eq!(l.search[1], 216.0);
        assert!(
            Layout::create(
                [320.0, 240.0],
                [125.0, 37.0, 176.0, 166.0],
                &Settings::default()
            )
            .is_none()
        );
    }
    #[test]
    fn search_supports_source_tags_words_and_case() {
        let entry = |id: &str, name: &str, lore: &str| Entry {
            id: id.into(),
            name: name.into(),
            material: "minecraft:stone".into(),
            lore: vec![lore.into()],
            components: Value::Null,
            vanilla: false,
            tags: lore.into(),
        };
        let entries = [
            entry("HYPERION", "Hyperion", "legendary sword"),
            entry("STAR", "Hyperion Star", "rare"),
        ];
        let index = entries.iter().map(SearchEntry::from).collect::<Vec<_>>();
        let find = |query: &str| search(&entries, &index, &query.to_lowercase(), &HashSet::new());
        assert_eq!(find("HYPERION @skyblock #legendary"), vec![0]);
        assert!(find("@vanilla").is_empty());
        assert_eq!(find("hyperion"), vec![0, 1]);

        let mut market = Market::default();
        market.entries.extend(entries);
        let mut browser = Browser::default();
        browser.update(&market);
        browser.icons.insert("HYPERION".into(), None);
        let cached_index = browser.search_index.as_ptr();
        browser.query = "hyperion".into();
        browser.update(&market);
        let cached_results = browser.results.as_ptr();
        browser.update(&market);
        assert_eq!(browser.results.as_ptr(), cached_results);
        browser.favorites.insert("STAR".into());
        browser.favorites_changed = true;
        browser.update(&market);
        assert_eq!(browser.results, [1, 0]);
        assert_eq!(browser.search_index.as_ptr(), cached_index);
        assert!(browser.icons.contains_key("HYPERION"));
        browser.prepare_tooltip(0, &market);
        market.lowest.insert("HYPERION".into(), 1234.0);
        market.revision += 1;
        assert!(
            browser.prepare_tooltip(0, &market)[2]
                .plain()
                .contains("1,234")
        );
        market.entries[0].name = "Renamed".into();
        market.entries_revision += 1;
        browser.update(&market);
        assert_eq!(browser.search_index[0].name, "renamed");
        assert!(browser.icons.is_empty());
    }
    #[test]
    fn visible_page_visits_only_existing_slots() {
        let mut layout = Layout::create(
            [426.0, 240.0],
            [125.0, 37.0, 176.0, 166.0],
            &Settings::default(),
        )
        .unwrap();
        layout.columns = 3;
        layout.rows = 2;
        assert_eq!(layout.visible(0, 100), 0..6);
        assert_eq!(layout.visible(16, 100), 96..100);
        assert!(layout.visible(0, 0).is_empty());
    }
    #[test]
    fn recipes_count_every_pattern_occurrence_not_every_key_once() {
        let recipe =
            json!({"keys":[{"id":"IRON","count":2},{"id":"GEM","count":1}],"pattern":[0,0,-1,1]});
        assert_eq!(
            recipe_ingredients(&recipe),
            vec![("GEM".into(), 1), ("IRON".into(), 4)]
        );
    }

    #[test]
    fn recipe_index_preserves_order_and_invalidates_only_for_recipes() {
        let mut market = Market::default();
        market.recipes = vec![
            json!({"output":{"id":"RESULT","count":1},"ingredients":[{"id":"GEM","count":2}]}),
            json!({"output":{"id":"RESULT","count":2},"input":{"id":"GEM","count":3}}),
        ];
        let mut index = RecipeIndex::default();
        index.update(&market);
        assert_eq!(index.for_item("RESULT", Tab::Recipes), [0, 1]);
        assert_eq!(index.for_item("GEM", Tab::Uses), [0, 1]);
        assert!(index.for_item("RESULT", Tab::Uses).is_empty());
        assert_eq!(index.recipes[1].lines[0], ("GEM".into(), 3));
        market.revision += 1;
        index.update(&market);
        assert_eq!(index.revision, Some(0));
        market.recipes.remove(0);
        market.recipes_revision += 1;
        index.update(&market);
        assert_eq!(index.for_item("RESULT", Tab::Recipes), [0]);
        assert_eq!(index.recipes[0].lines[1], ("RESULT".into(), 2));
    }
}
