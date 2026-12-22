// SPDX-License-Identifier: GPL-3.0-only
//! Enhanced Storage 2.0.0-inspired native storage overlay.
//! Only opened pages are captured. Private contents stay in instance data,
//! never in mod assets or telemetry.
use crate::storage_pages::Page;
use mod_api::{ClientHost, DrawContext, ItemStack, LevelRef, MenuSlotKind, Tag};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

/// Skysoft StoragePreviews grid, appended to the ordinary item tooltip.
#[derive(Clone)]
pub struct Preview {
    items: Vec<Option<ItemStack>>,
}

impl Preview {
    pub fn size(&self) -> [f32; 2] {
        [162.0, self.items.len().div_ceil(9) as f32 * 18.0 + 2.0]
    }

    pub fn render(&self, draw: &mut dyn DrawContext, at: [f32; 2]) {
        // Absolute coordinates: a gui_paint Push never persists into item calls.
        for i in 0..self.items.len().div_ceil(9) * 9 {
            let x = at[0] + (i % 9) as f32 * 18.0;
            let y = at[1] + (i / 9) as f32 * 18.0;
            draw.fill([x, y, 18.0, 18.0], 0xff555555);
            draw.fill([x + 1.0, y + 1.0, 16.0, 16.0], 0xff161616);
            if let Some(Some(item)) = self.items.get(i) {
                let _ = draw.gui_draw_item_with(item, [x + 1.0, y + 1.0], None);
            }
        }
    }
}

const FILE: &str = "skyblock_core/storage_previews.json";

#[derive(Clone, Copy, Debug, Default)]
pub enum Theme {
    #[default]
    Transparent,
    Dark,
    Light,
}

impl Theme {
    fn sprite(self, group: &str, part: &str) -> String {
        let (folder, suffix) = match self {
            Self::Transparent => ("transparent", "_trans"),
            Self::Dark => ("dark", "_dark"),
            Self::Light => ("light", ""),
        };
        format!("skyblock_core:gui/sprites/storage_overlay/{folder}/{group}/{part}{suffix}")
    }

    fn title_color(self) -> u32 {
        match self {
            Self::Light => 0xff404040,
            Self::Transparent | Self::Dark => 0xffaaaaaa,
        }
    }

    fn secondary_color(self) -> u32 {
        match self {
            Self::Light => 0xff555555,
            Self::Transparent | Self::Dark => 0xff808080,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub max_pages_per_row: usize,
    pub page_width: usize,
    pub card_spacing: f32,
    pub slot_size: f32,
    pub scroll_speed: f32,
    pub theme: Theme,
    pub show_empty_slot_count: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_pages_per_row: 3,
            page_width: 9,
            card_spacing: 3.0,
            slot_size: 18.0,
            scroll_speed: 18.0,
            theme: Theme::Transparent,
            show_empty_slot_count: true,
        }
    }
}

impl Settings {
    pub fn from_json(value: &Value) -> Self {
        let defaults = Self::default();
        Self {
            enabled: value["enabled"].as_bool().unwrap_or(defaults.enabled),
            max_pages_per_row: value["maxPagePerRow"]
                .as_u64()
                .unwrap_or(defaults.max_pages_per_row as u64)
                .clamp(1, 8) as usize,
            page_width: value["pageWidth"]
                .as_u64()
                .unwrap_or(defaults.page_width as u64)
                .clamp(2, 18) as usize,
            card_spacing: value["cardSpacing"]
                .as_f64()
                .unwrap_or(defaults.card_spacing as f64)
                .clamp(0.0, 32.0) as f32,
            slot_size: value["slotSize"]
                .as_f64()
                .unwrap_or(defaults.slot_size as f64)
                .clamp(9.0, 32.0) as f32,
            scroll_speed: value["overlayScrollSpeed"]
                .as_f64()
                .unwrap_or(defaults.scroll_speed as f64)
                .clamp(1.0, 64.0) as f32,
            theme: match value["backgroundType"].as_str() {
                Some("DARK") => Theme::Dark,
                Some("LIGHT") => Theme::Light,
                _ => Theme::Transparent,
            },
            show_empty_slot_count: value["showEmptySlotCount"]
                .as_bool()
                .unwrap_or(defaults.show_empty_slot_count),
        }
    }
}

#[derive(Default)]
pub struct Viewer {
    level: Option<LevelRef>,
    namespace: Option<String>,
    pages: BTreeMap<Page, Vec<Option<ItemStack>>>,
    cached_lengths: BTreeMap<Page, usize>,
    locked_pages: BTreeSet<Page>,
    tooltip: Option<(ItemStack, bool, Vec<mod_api::Text>)>,
    document: Value,
    document_loaded: bool,
    dirty: bool,
    save_at: Option<Instant>,
    identity_at: Option<Instant>,
    capture_at: Option<Instant>,
    live: Option<LiveMenu>,
    embedded: Option<(ItemStack, u64, Option<Preview>)>,
    pending: Option<PendingAction>,
    gesture: Option<StorageGesture>,
    navigating_to: Option<(Page, Instant)>,
    overlay_scroll: f32,
    settings: Settings,
    screen_size: Option<[f32; 2]>,
    displayed_page: Option<Page>,
}

struct LiveMenu {
    menu: mod_api::MenuRef,
    page: Option<Page>,
    navigation: Vec<usize>,
    storage: Vec<usize>,
    player: Vec<(usize, u32)>,
    items: Vec<Option<ItemStack>>,
    inventory: Vec<Option<ItemStack>>,
    refresh_at: Option<Instant>,
    ready: bool,
}

impl LiveMenu {
    fn new(host: &dyn ClientHost, menu: mod_api::MenuRef) -> Option<Self> {
        let page = host
            .screen_title()
            .and_then(|title| Page::from_title(crate::clean_zone_text(&title).trim()));
        let kinds = menu.slot_kinds(host)?;
        let player = kinds
            .iter()
            .enumerate()
            .filter_map(|(slot, kind)| {
                if let MenuSlotKind::Player(index @ 0..=35) = *kind {
                    Some((slot, index))
                } else {
                    None
                }
            })
            .collect();
        let mut storage: Vec<_> = kinds
            .iter()
            .enumerate()
            .filter_map(|(slot, kind)| (*kind == MenuSlotKind::Storage).then_some(slot))
            .collect();
        let navigation =
            if page.is_some() && (18..=54).contains(&storage.len()) && storage.len() % 9 == 0 {
                storage.drain(..9).collect()
            } else {
                storage.clear();
                Vec::new()
            };
        let ready = page.is_none();
        Some(Self {
            menu,
            page,
            navigation,
            storage,
            player,
            items: Vec::new(),
            inventory: Vec::new(),
            refresh_at: None,
            ready,
        })
    }

    fn refresh(&mut self, host: &dyn ClientHost, overlay: bool) {
        self.items.clear();
        self.inventory.clear();
        self.items.extend(
            self.storage
                .iter()
                .map(|&slot| self.menu.slot(host, slot).flatten()),
        );
        if overlay {
            self.inventory.extend(
                self.player
                    .iter()
                    .map(|&(slot, _)| self.menu.slot(host, slot).flatten()),
            );
        }
        self.ready |= self
            .navigation
            .iter()
            .any(|&slot| self.menu.slot(host, slot).flatten().is_some());
        self.refresh_at = Some(Instant::now() + Duration::from_millis(50));
    }
}
enum PendingAction {
    Open(mod_api::MenuRef, Page),
    Click(mod_api::MenuRef, mod_api::MenuClick),
}

struct StorageGesture {
    menu: mod_api::MenuRef,
    button: i32,
    first: usize,
    drag: Vec<usize>,
}

const INVENTORY_SLOT: f32 = 18.0;
const HOTBAR_TOP: f32 = 3.0 * INVENTORY_SLOT + 4.0;

fn inventory_origin(screen: [f32; 2]) -> [f32; 2] {
    [((screen[0] - 162.0) / 2.0).max(4.0), screen[1] - 85.0]
}

fn player_slot_rect(screen: [f32; 2], slot: u32) -> Option<[f32; 4]> {
    let [x, y] = inventory_origin(screen);
    let (column, row) = match slot {
        0..=8 => (slot, HOTBAR_TOP),
        9..=35 => (slot % 9, ((slot - 9) / 9) as f32 * INVENTORY_SLOT),
        _ => return None,
    };
    Some([
        x + column as f32 * INVENTORY_SLOT,
        y + row,
        INVENTORY_SLOT,
        INVENTORY_SLOT,
    ])
}

fn contains([x, y, w, h]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    (x..x + w).contains(&mx) && (y..y + h).contains(&my)
}

fn namespace(host: &dyn ClientHost) -> Option<String> {
    let account = crate::client_local_name(host)?;
    let tab = crate::tab_zone(host);
    let profile = tab.lines().find_map(|line| {
        let line = crate::clean_zone_text(line);
        let profile = line.trim().strip_prefix("Profile: ")?.trim();
        (!profile.is_empty()
            && profile
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(profile.to_owned())
    })?;
    Some(format!("{account}/{profile}"))
}

impl Viewer {
    fn page_for_index(index: usize) -> Page {
        if index < 9 {
            Page::Ender(index as u8)
        } else {
            Page::Backpack((index - 9) as u8)
        }
    }

    fn card_height(&self, page: Page) -> f32 {
        let slots = if let Some(live) = self.live.as_ref().filter(|live| live.page == Some(page)) {
            live.storage.len()
        } else {
            self.cached_lengths.get(&page).copied().unwrap_or(0)
        };
        if slots == 0 {
            return 50.0;
        }
        13.0 + slots.div_ceil(self.settings.page_width) as f32 * self.settings.slot_size + 4.0
    }

    fn row_height(&self, row: usize, columns: usize) -> f32 {
        (row * columns..((row + 1) * columns).min(27))
            .map(|index| self.card_height(Self::page_for_index(index)))
            .fold(0.0, f32::max)
    }

    fn row_top(&self, row: usize, columns: usize) -> f32 {
        (0..row)
            .map(|index| self.row_height(index, columns) + self.settings.card_spacing)
            .sum()
    }

    fn columns(&self, width: f32) -> usize {
        let card = 6.0 + self.settings.page_width as f32 * self.settings.slot_size;
        let fit = ((width - 8.0 + self.settings.card_spacing) / (card + self.settings.card_spacing))
            .floor()
            .max(1.0) as usize;
        self.settings.max_pages_per_row.min(fit)
    }

    fn card_rects(&self, screen: [f32; 2], scroll: f32) -> [[f32; 4]; 27] {
        let columns = self.columns(screen[0]);
        let w = 6.0 + self.settings.page_width as f32 * self.settings.slot_size;
        let gap = self.settings.card_spacing;
        let left = ((screen[0] - columns as f32 * w - (columns - 1) as f32 * gap) / 2.0).max(4.0);
        let mut y = 8.0 + scroll;
        let mut row_height = 0.0_f32;
        std::array::from_fn(|index| {
            let column = index % columns;
            let height = self.card_height(Self::page_for_index(index));
            let rect = [left + column as f32 * (w + gap), y, w, height];
            row_height = row_height.max(height);
            if column + 1 == columns {
                y += row_height + gap;
                row_height = 0.0;
            }
            rect
        })
    }

    fn lower_scroll_bound(&self, screen: [f32; 2]) -> f32 {
        let columns = self.columns(screen[0]);
        let content_height =
            self.row_top(27usize.div_ceil(columns), columns) - self.settings.card_spacing;
        ((screen[1] - 108.0).max(0.0) - content_height).min(0.0)
    }

    fn reveal_live_page(&mut self, screen: [f32; 2], page: Page) {
        let columns = self.columns(screen[0]);
        let index = match page {
            Page::Ender(index) => usize::from(index),
            Page::Backpack(index) => 9 + usize::from(index),
        };
        let top = self.row_top(index / columns, columns);
        let height = self.card_height(page);
        let viewport = (screen[1] - 108.0).max(0.0);
        if top + self.overlay_scroll < 0.0 || height >= viewport {
            self.overlay_scroll = -top;
        } else if top + self.overlay_scroll + height > viewport {
            self.overlay_scroll = viewport - top - height;
        }
    }

    pub fn configure(&mut self, settings: &Settings) {
        self.settings = settings.clone();
    }

    pub fn is_storage_screen(host: &dyn ClientHost) -> bool {
        host.screen_title().is_some_and(|title| {
            let title = crate::clean_zone_text(&title);
            let title = title.trim();
            title == "Storage" || Page::from_title(title).is_some()
        })
    }

    pub fn close_overlay(&mut self) {
        self.pending = None;
        self.gesture = None;
        self.live = None;
        self.tooltip = None;
        self.capture_at = None;
        self.screen_size = None;
        self.displayed_page = None;
        if self.dirty {
            self.save_at = Some(Instant::now() + Duration::from_millis(250));
        }
        if self
            .navigating_to
            .is_some_and(|(_, at)| at.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        self.overlay_scroll = 0.0;
        self.navigating_to = None;
    }

    pub fn sync(&mut self, host: &dyn ClientHost) {
        let now = Instant::now();
        if self.identity_at.is_some_and(|at| now < at) {
            return;
        }
        self.identity_at = Some(now + Duration::from_millis(500));
        let level = host.local_player().and_then(|p| p.level(host));
        let namespace = namespace(host);
        // Never mix accounts/profiles. Without a verified profile, keep only
        // the current world's in-memory observations and do not persist them.
        let changed = self.namespace != namespace || (namespace.is_none() && self.level != level);
        if changed {
            self.pages.clear();
            self.cached_lengths.clear();
            self.locked_pages.clear();
            self.namespace = namespace;
            self.capture_at = None;
        }
        self.level = level;
        if !self.document_loaded && self.namespace.is_some() {
            self.document =
                crate::inventory::load_json(host, FILE, "skyblock_core:storage_previews.json");
            self.document_loaded = true;
        }
        if !changed {
            return;
        }
        let Some(namespace) = &self.namespace else {
            return;
        };
        for page in (0..9).map(Page::Ender).chain((0..18).map(Page::Backpack)) {
            let Some(items) = self.document["profiles"][namespace][page.key()].as_array() else {
                continue;
            };
            if items.is_empty() || items.len() > 45 || items.len() % 9 != 0 {
                continue;
            }
            self.cached_lengths.insert(page, items.len());
        }
    }

    fn decode_cached_page(&mut self, host: &dyn ClientHost, page: Page) {
        if self.pages.contains_key(&page) || !self.cached_lengths.contains_key(&page) {
            return;
        }
        let decoded: Option<Vec<_>> = self.namespace.as_ref().and_then(|namespace| {
            self.document["profiles"][namespace][page.key()]
                .as_array()?
                .iter()
                .map(|value| {
                    if value.is_null() {
                        Some(None)
                    } else {
                        host.item_from_snbt(value.as_str()?).map(Some)
                    }
                })
                .collect()
        });
        if let Some(items) = decoded {
            self.pages.insert(page, items);
        } else {
            self.cached_lengths.remove(&page);
        }
    }

    pub fn observe(&mut self, host: &dyn ClientHost, force: bool, overlay: bool) {
        let menu = host.screen_menu();
        if menu != self.live.as_ref().map(|live| live.menu) {
            self.live = menu.and_then(|menu| LiveMenu::new(host, menu));
            self.capture_at = None;
            self.identity_at = None;
        }
        self.sync(host);
        let Some(live) = &mut self.live else { return };
        let now = Instant::now();
        if force
            || (overlay && live.inventory.len() != live.player.len())
            || live.refresh_at.is_none_or(|at| now >= at)
        {
            live.refresh(host, overlay);
        }
        if !force && self.capture_at.is_some_and(|at| now < at) {
            return;
        }
        self.capture_at = Some(now + Duration::from_millis(250));
        let Some(page) = live.page else {
            if host
                .screen_title()
                .is_some_and(|title| crate::clean_zone_text(&title).trim() == "Storage")
            {
                for (slot, page) in (9..18)
                    .chain(27..45)
                    .filter_map(|slot| Some((slot, Page::from_slot(slot)?)))
                {
                    if let Some(item) = live.menu.slot(host, slot).flatten() {
                        if item.item().id(host) == "minecraft:red_stained_glass_pane" {
                            self.locked_pages.insert(page);
                        } else {
                            self.locked_pages.remove(&page);
                        }
                    }
                }
            }
            return;
        };
        self.locked_pages.remove(&page);
        // The title can arrive before the first contents packet. Wait for the
        // navigation row so those placeholder empty slots never erase a page.
        if !live.ready || live.items.is_empty() || self.pages.get(&page) == Some(&live.items) {
            return;
        }
        let items = live.items.clone();
        if let Some(namespace) = &self.namespace {
            let serialized: Option<Vec<_>> = items
                .iter()
                .map(|item| match item {
                    None => Some(Value::Null),
                    Some(item) => encode(host, item).map(Value::String),
                })
                .collect();
            if let Some(items) = serialized {
                let next = json!(items);
                let key = page.key();
                if self.document["profiles"][namespace][&key] != next {
                    if !self.document.is_object() {
                        self.document = json!({});
                    }
                    if !self.document["profiles"].is_object() {
                        self.document["profiles"] = json!({});
                    }
                    if !self.document["profiles"][namespace].is_object() {
                        self.document["profiles"][namespace] = json!({});
                    }
                    self.document["profiles"][namespace][key] = next;
                    self.dirty = true;
                }
            }
        }
        self.cached_lengths.insert(page, items.len());
        self.pages.insert(page, items);
    }

    pub fn save(&mut self, host: &dyn ClientHost) {
        if !self.dirty {
            return;
        }
        let Some(path) = mod_api::ConfigPath::new(FILE).ok() else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec(&self.document) else {
            return;
        };
        if host.data_files().write(&path, &bytes).is_ok() {
            self.dirty = false;
            self.save_at = None;
        }
    }

    pub fn flush_closed(&mut self, host: &dyn ClientHost) {
        if self.save_at.is_some_and(|at| Instant::now() >= at) && !Self::is_storage_screen(host) {
            self.save_at = Some(Instant::now() + Duration::from_secs(2));
            self.save(host);
        }
    }

    fn hovered(&self, host: &dyn ClientHost, mouse: [f32; 2]) -> Option<Page> {
        if host
            .screen_title()
            .is_none_or(|t| crate::clean_zone_text(&t).trim() != "Storage")
        {
            return None;
        }
        let menu = host.screen_menu()?;
        let slot = menu
            .slot_boxes(host)?
            .iter()
            .position(|r| r.is_some_and(|r| crate::leap::hit(r, mouse)))?;
        let stack = menu.slot(host, slot)??;
        if stack.item().id(host) == "minecraft:red_stained_glass_pane" {
            return None;
        }
        let page = Page::from_slot(slot)?;
        Some(page)
    }

    pub fn tooltip_for(
        &mut self,
        host: &dyn ClientHost,
        stack: &ItemStack,
        mouse: [f32; 2],
        market: &crate::economy::Market,
        lines: &mut Vec<mod_api::Text>,
    ) -> Option<Preview> {
        self.sync(host);
        if let Some(page) = self.hovered(host, mouse) {
            self.decode_cached_page(host, page);
            if let Some(items) = self.pages.get(&page) {
                lines.push(mod_api::Text::literal("§8Last seen contents"));
                return Some(Preview {
                    items: items.clone(),
                });
            }
            lines.push(mod_api::Text::literal(
                "§8Open this page once to cache its contents.",
            ));
        }
        // This is the active Skysoft module's second path: compressed contents
        // carried by the hovered backpack/cake bag itself, in any inventory.
        if let Some((old, revision, preview)) = &self.embedded
            && old == stack
            && *revision == market.entries_revision
        {
            return preview.clone();
        }
        let preview = Self::embedded_preview(host, stack, market);
        self.embedded = Some((stack.clone(), market.entries_revision, preview.clone()));
        preview
    }

    fn embedded_preview(
        host: &dyn ClientHost,
        stack: &ItemStack,
        market: &crate::economy::Market,
    ) -> Option<Preview> {
        let components = stack.components()?;
        let custom = components
            .as_nbt()
            .iter()
            .find(|(k, _)| k.to_string_lossy() == "minecraft:custom_data")?
            .1;
        let Tag::Compound(custom) = custom else {
            return None;
        };
        let id = crate::protection::custom_string(stack, "id").unwrap_or_default();
        let bytes = custom.iter().find_map(|(key, value)| {
            let key = key.to_string_lossy();
            let wanted = key.ends_with("backpack_data")
                || (id == "NEW_YEAR_CAKE_BAG" && key == "new_year_cake_bag_data");
            if !wanted {
                return None;
            }
            if let Tag::ByteArray(bytes) = value {
                Some(bytes.iter().map(|b| *b as u8).collect::<Vec<_>>())
            } else {
                None
            }
        })?;
        crate::public_item_data::container_items(&bytes).and_then(|items| {
            let items = items
                .iter()
                .map(|item| decode_icon(host, item, market))
                .collect::<Option<Vec<_>>>()?;
            Some(Preview {
                items: if items.is_empty() {
                    vec![None; 9]
                } else {
                    items
                },
            })
        })
    }

    pub fn suppress_tooltip(&self, host: &dyn ClientHost, _mouse: [f32; 2]) -> bool {
        Self::is_storage_screen(host)
    }

    fn overlay_page(&self, mouse: [f32; 2], screen: [f32; 2], scroll: f32) -> Option<Page> {
        if !(0.0..(screen[1] - 100.0).max(0.0)).contains(&mouse[1]) {
            return None;
        }
        self.card_rects(screen, scroll)
            .iter()
            .position(|&rect| contains(rect, mouse))
            .map(Self::page_for_index)
    }

    fn hovered_slot(&self, menu: mod_api::MenuRef, mouse: [f32; 2]) -> Option<usize> {
        let screen = self.screen_size?;
        let live = self.live.as_ref().filter(|live| live.menu == menu)?;
        if !live.ready || self.navigating_to.is_some() {
            return None;
        }
        if let Some(&(slot, _)) = live.player.iter().find(|(_, index)| {
            player_slot_rect(screen, *index).is_some_and(|rect| contains(rect, mouse))
        }) {
            return Some(slot);
        }
        if mouse[1] < 0.0 || mouse[1] >= screen[1] - 100.0 {
            return None;
        }
        let page = live.page?;
        let slot_size = self.settings.slot_size;
        let index = match page {
            Page::Ender(n) => n as usize,
            Page::Backpack(n) => 9 + n as usize,
        };
        let [x, y, _, _] = self.card_rects(screen, self.overlay_scroll)[index];
        let x = x + 3.0;
        let y = y + 13.0;
        let col = ((mouse[0] - x) / slot_size).floor() as isize;
        let row = ((mouse[1] - y) / slot_size).floor() as isize;
        if !(0..self.settings.page_width as isize).contains(&col) || row < 0 {
            return None;
        }
        let pos = row as usize * self.settings.page_width + col as usize;
        live.storage.get(pos).copied()
    }

    pub fn click(
        &mut self,
        host: &dyn ClientHost,
        mouse: [f32; 2],
        button: i32,
        modifiers: u32,
    ) -> bool {
        if !matches!(button, 0 | 1) || !Self::is_storage_screen(host) {
            return false;
        }
        let Some(screen) = self.screen_size else {
            return false;
        };
        if self.navigating_to.is_some() || self.pending.is_some() || self.gesture.is_some() {
            return true;
        }
        let Some(menu) = host.screen_menu() else {
            return true;
        };
        if let Some(slot) = self.hovered_slot(menu, mouse) {
            if modifiers & 1 != 0 {
                self.pending = Some(PendingAction::Click(
                    menu,
                    mod_api::MenuClick::QuickMove { slot },
                ));
            } else if menu.carried(host).flatten().is_some() {
                self.gesture = Some(StorageGesture {
                    menu,
                    button,
                    first: slot,
                    drag: Vec::new(),
                });
            } else {
                self.pending = Some(PendingAction::Click(menu, pickup(slot, button)));
            }
        } else if button == 0
            && menu.carried(host) == Some(None)
            && let Some(page) = self.overlay_page(mouse, screen, self.overlay_scroll)
            && !self.locked_pages.contains(&page)
            && Some(page) != self.live.as_ref().and_then(|live| live.page)
            && self
                .live
                .as_ref()
                .is_some_and(|live| live.menu == menu && live.ready)
        {
            self.pending = Some(PendingAction::Open(menu, page));
        }
        true
    }

    pub fn drag(&mut self, host: &dyn ClientHost, mouse: [f32; 2], button: i32) {
        let Some(gesture) = &self.gesture else { return };
        if gesture.button != button || host.screen_menu() != Some(gesture.menu) {
            return;
        }
        let Some(slot) = self.hovered_slot(gesture.menu, mouse) else {
            return;
        };
        let gesture = self.gesture.as_mut().unwrap();
        if slot != gesture.first && !gesture.drag.contains(&slot) {
            gesture.drag.push(slot);
        }
    }

    pub fn release(&mut self, host: &dyn ClientHost, mouse: [f32; 2], button: i32) {
        if self
            .gesture
            .as_ref()
            .is_none_or(|gesture| button != gesture.button)
        {
            return;
        }
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        if host.screen_menu() != Some(gesture.menu)
            || gesture.menu.carried(host).flatten().is_none()
        {
            return;
        }
        let click = if gesture.drag.is_empty() {
            if self.hovered_slot(gesture.menu, mouse) != Some(gesture.first) {
                return;
            }
            pickup(gesture.first, button)
        } else {
            gesture.drag.insert(0, gesture.first);
            mod_api::MenuClick::Drag {
                kind: if button == 0 {
                    mod_api::DragKind::Split
                } else {
                    mod_api::DragKind::One
                },
                slots: gesture.drag,
            }
        };
        self.pending = Some(PendingAction::Click(gesture.menu, click));
    }

    pub fn hotbar_key(
        &mut self,
        host: &dyn ClientHost,
        mouse: [f32; 2],
        key: &str,
        repeat: bool,
    ) -> bool {
        let Some(hotbar) = (0..9).find(|index| {
            crate::vanilla_key_matches(host, &format!("key.hotbar.{}", index + 1), key)
        }) else {
            return false;
        };
        if !repeat
            && self.pending.is_none()
            && self.gesture.is_none()
            && self.navigating_to.is_none()
            && let Some(menu) = host.screen_menu()
            && menu.carried(host) == Some(None)
            && let Some(slot) = self.hovered_slot(menu, mouse)
        {
            let click = mod_api::MenuClick::Swap {
                slot,
                with: mod_api::SwapWith::Hotbar(hotbar),
            };
            self.pending = Some(PendingAction::Click(menu, click));
        }
        true
    }

    pub fn scroll(&mut self, host: &dyn ClientHost, _mouse: [f32; 2], amount: f64) -> bool {
        if !Self::is_storage_screen(host) {
            return false;
        }
        let Some(screen) = self.screen_size else {
            return false;
        };
        if self.gesture.is_some() || !amount.is_finite() {
            return true;
        }
        let minimum = self.lower_scroll_bound(screen);
        self.overlay_scroll =
            (self.overlay_scroll + amount as f32 * self.settings.scroll_speed).clamp(minimum, 0.0);
        true
    }

    pub fn activate_pending(&mut self, host: &mut dyn ClientHost) {
        let Some(action) = self.pending.take() else {
            return;
        };
        if !Self::is_storage_screen(host) {
            return;
        }
        match action {
            PendingAction::Open(menu, page) => {
                if host.screen_menu() == Some(menu)
                    && menu.carried(host) == Some(None)
                    && host.send_chat(&page.command()).is_ok()
                {
                    self.navigating_to = Some((page, Instant::now()));
                }
            }
            PendingAction::Click(menu, click) if host.screen_menu() == Some(menu) => {
                let _ = menu.click(host, &[click]);
                if let Some(live) = &mut self.live {
                    live.refresh_at = None;
                }
            }
            PendingAction::Click(..) => {}
        }
    }

    pub fn render(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let live_page = self.live.as_ref().and_then(|live| live.page);
        if let Some((page, at)) = self.navigating_to
            && (at.elapsed() > Duration::from_secs(3) || live_page == Some(page))
        {
            self.navigating_to = None;
        }
        let screen = draw.size();
        self.screen_size = Some(screen);
        if self.displayed_page != live_page {
            self.displayed_page = live_page;
            if let Some(page) = live_page {
                self.reveal_live_page(screen, page);
            }
        }
        self.overlay_scroll = self
            .overlay_scroll
            .clamp(self.lower_scroll_bound(screen), 0.0);
        let cards = self.card_rects(screen, self.overlay_scroll);
        let card_w = 6.0 + self.settings.page_width as f32 * self.settings.slot_size;
        let gap = self.settings.card_spacing;
        let columns = self.columns(screen[0]);
        let total_w = columns as f32 * card_w + (columns - 1) as f32 * gap;
        let left = ((screen[0] - total_w) / 2.0).max(4.0);
        let clipped = draw
            .push_clip([0.0, 0.0, screen[0], (screen[1] - 100.0).max(0.0)])
            .is_ok();
        let viewport = [
            left - 8.0,
            0.0,
            total_w + 16.0,
            (screen[1] - 100.0).max(0.0),
        ];
        let current_page = live_page;
        let page_sprite = self.settings.theme.sprite("page", "storage_slot");
        draw.gui_nine_slice(
            &self.settings.theme.sprite("panel", "main_panel"),
            viewport,
            u32::MAX,
        );
        let mut hovered_stack = None;
        let mut decode_budget = 2;
        for (index, rect @ [x, y, card_w, card_h]) in cards.into_iter().enumerate() {
            let page = Self::page_for_index(index);
            if y + card_h <= 0.0 || y >= viewport[3] {
                continue;
            }
            let hovered = (0.0..viewport[3]).contains(&mouse[1]) && contains(rect, mouse);
            let current = current_page == Some(page);
            let opening = self.navigating_to.is_some_and(|(target, _)| target == page);
            let card_part = if current || opening {
                "page_card_active"
            } else if hovered {
                "page_card_hover"
            } else {
                "page_card_idle"
            };
            draw.gui_nine_slice(
                &self.settings.theme.sprite("page", card_part),
                rect,
                u32::MAX,
            );
            let label = if index < 9 {
                format!("Ender Chest {}", index + 1)
            } else {
                format!("Backpack {}", index - 8)
            };
            draw.text(
                &label,
                [x + 3.0, y + 3.0],
                self.settings.theme.title_color(),
                !matches!(self.settings.theme, Theme::Light),
            );
            let live_ready = current && self.live.as_ref().is_some_and(|live| live.ready);
            if !live_ready
                && decode_budget > 0
                && self.cached_lengths.contains_key(&page)
                && !self.pages.contains_key(&page)
            {
                self.decode_cached_page(host, page);
                decode_budget -= 1;
            }
            let items = if live_ready {
                self.live.as_ref().map(|live| live.items.as_slice())
            } else {
                self.pages.get(&page).map(Vec::as_slice)
            };
            let locked = self.locked_pages.contains(&page);
            let known = items.is_some() || self.cached_lengths.contains_key(&page);
            if !known {
                let hint = if current || opening {
                    "Loading…"
                } else if locked {
                    "Locked"
                } else {
                    "Click To Open"
                };
                draw.text(
                    hint,
                    [
                        x + (card_w - draw.text_width(hint)) / 2.0,
                        y + (card_h - 9.0) / 2.0,
                    ],
                    self.settings.theme.title_color(),
                    !matches!(self.settings.theme, Theme::Light),
                );
            }
            if let Some(items) = items {
                for slot in 0..items.len().min(45) {
                    let sx = x
                        + 3.0
                        + (slot % self.settings.page_width) as f32 * self.settings.slot_size;
                    let sy = y
                        + 13.0
                        + (slot / self.settings.page_width) as f32 * self.settings.slot_size;
                    if sy + self.settings.slot_size <= 0.0 || sy >= viewport[3] {
                        continue;
                    }
                    draw.gui_nine_slice(
                        &page_sprite,
                        [sx, sy, self.settings.slot_size, self.settings.slot_size],
                        u32::MAX,
                    );
                    if let Some(Some(item)) = items.get(slot) {
                        let _ = draw.gui_draw_item_with(item, [sx + 1.0, sy + 1.0], None);
                        if mouse[0] >= sx
                            && mouse[0] < sx + self.settings.slot_size
                            && mouse[1] >= sy
                            && mouse[1] < sy + self.settings.slot_size
                            && mouse[1] < screen[1] - 100.0
                        {
                            hovered_stack = Some((item.clone(), !live_ready));
                        }
                    }
                }
                if self.settings.show_empty_slot_count {
                    let empty = (0..items.len().min(45))
                        .filter(|slot| items.get(*slot).is_none_or(|item| item.is_none()))
                        .count();
                    let label = format!("{empty}/{}", items.len().min(45));
                    draw.text(
                        &label,
                        [x + card_w - draw.text_width(&label) - 3.0, y + 3.0],
                        self.settings.theme.secondary_color(),
                        false,
                    );
                }
            }
        }
        if clipped {
            let _ = draw.pop_clip();
        }
        if let Some(live) = &self.live {
            let [left, top] = inventory_origin(screen);
            draw.gui_nine_slice(
                &self.settings.theme.sprite("panel", "storage_inventory"),
                [left - 7.0, top - 15.0, 176.0, 98.0],
                u32::MAX,
            );
            draw.text(
                "Inventory",
                [left, top - 12.0],
                self.settings.theme.title_color(),
                !matches!(self.settings.theme, Theme::Light),
            );
            for (&(_, index), item) in live.player.iter().zip(&live.inventory) {
                let Some(rect) = player_slot_rect(screen, index) else {
                    continue;
                };
                let [x, y, _, _] = rect;
                draw.gui_nine_slice(&page_sprite, rect, u32::MAX);
                if let Some(item) = item {
                    let _ = draw.gui_draw_item_with(item, [x + 1.0, y + 1.0], None);
                    if contains(rect, mouse) {
                        hovered_stack = Some((item.clone(), false));
                    }
                }
            }
            if let Some(Some(carried)) = live.menu.carried(host) {
                let _ = draw.gui_draw_item_with(&carried, [mouse[0] - 8.0, mouse[1] - 8.0], None);
                hovered_stack = None;
            }
        }
        if let Some((item, cached)) = hovered_stack {
            if self
                .tooltip
                .as_ref()
                .is_none_or(|(previous, was_cached, _)| *previous != item || *was_cached != cached)
            {
                let mut lines: Vec<_> = item.display_name(host).into_iter().collect();
                lines.extend(item.lore(host));
                if cached {
                    let mut label = mod_api::Text::literal("Last seen");
                    label.style.color = Some("dark_gray".into());
                    lines.push(label);
                }
                self.tooltip = Some((item, cached, lines));
            }
            if let Some((_, _, lines)) = &self.tooltip
                && !lines.is_empty()
            {
                let _ = draw.gui_tooltip(lines, mouse);
            }
        } else {
            self.tooltip = None;
        }
    }
}

fn pickup(slot: usize, button: i32) -> mod_api::MenuClick {
    mod_api::MenuClick::Pickup {
        slot: Some(slot),
        button: if button == 0 {
            mod_api::MouseButton::Left
        } else {
            mod_api::MouseButton::Right
        },
    }
}

fn decode_icon(
    host: &dyn ClientHost,
    item: &Value,
    market: &crate::economy::Market,
) -> Option<Option<ItemStack>> {
    if item.as_object()?.is_empty() {
        return Some(None);
    }
    if item["id"].as_str().is_some_and(|id| id.contains(':')) {
        return host
            .item_from_snbt(&serde_json::to_string(item).ok()?)
            .map(Some);
    }
    let id = item["tag"]["ExtraAttributes"]["id"].as_str();
    let entry = id.and_then(|id| market.entries.iter().find(|e| e.id == id));
    let mut stack = if let Some(entry) = entry {
        let key =
            host.item_key(mod_api::Identifier::parse_namespaced(&entry.material).as_ref()?)?;
        crate::economy::icon(entry, &[(entry.material.clone(), key)].into())?
    } else {
        // Unknown/uncatalogued is NOT an empty slot.
        ItemStack::of(
            host.item_key(mod_api::Identifier::parse_namespaced("minecraft:barrier").as_ref()?)?,
        )
    };
    let count = item["Count"].as_u64().unwrap_or(1).clamp(1, 99) as u32;
    stack.set_count(count).ok()?;
    Some(Some(stack))
}

fn encode(host: &dyn ClientHost, stack: &ItemStack) -> Option<String> {
    let id = serde_json::to_string(&stack.item().id(host)).ok()?;
    let components = stack
        .components()
        .map(|c| Tag::Compound(c.as_nbt().clone()))
        .unwrap_or_else(|| Tag::Compound(Default::default()));
    Some(format!(
        "{{id:{id},count:{},components:{}}}",
        stack.count(),
        snbt(&components, 0)?
    ))
}

fn snbt(tag: &Tag, depth: usize) -> Option<String> {
    if depth > 64 {
        return None;
    }
    Some(match tag {
        Tag::Byte(v) => format!("{v}b"),
        Tag::Short(v) => format!("{v}s"),
        Tag::Int(v) => v.to_string(),
        Tag::Long(v) => format!("{v}L"),
        Tag::Float(v) => format!("{}f", f32::from_bits(*v)),
        Tag::Double(v) => format!("{}d", f64::from_bits(*v)),
        Tag::String(v) => serde_json::to_string(&v.to_string_lossy()).ok()?,
        Tag::List(v) => format!(
            "[{}]",
            v.iter()
                .map(|v| snbt(v, depth + 1))
                .collect::<Option<Vec<_>>>()?
                .join(",")
        ),
        Tag::Compound(v) => format!(
            "{{{}}}",
            v.iter()
                .map(|(k, v)| {
                    Some(format!(
                        "{}:{}",
                        serde_json::to_string(&k.to_string_lossy()).ok()?,
                        snbt(v, depth + 1)?
                    ))
                })
                .collect::<Option<Vec<_>>>()?
                .join(",")
        ),
        Tag::ByteArray(v) => format!(
            "[B;{}]",
            v.iter()
                .map(|v| format!("{v}b"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Tag::IntArray(v) => format!(
            "[I;{}]",
            v.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Tag::LongArray(v) => format!(
            "[L;{}]",
            v.iter()
                .map(|v| format!("{v}L"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_imported_themes_have_valid_card_and_slot_artwork() {
        let assets = [
            include_bytes!("../assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/page/page_card_idle_trans.png").as_slice(),
            include_bytes!("../assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/page/page_card_idle_dark.png").as_slice(),
            include_bytes!("../assets/skyblock_core/textures/gui/sprites/storage_overlay/light/page/page_card_idle.png").as_slice(),
            include_bytes!("../assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/page/storage_slot_trans.png").as_slice(),
            include_bytes!("../assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/page/storage_slot_dark.png").as_slice(),
            include_bytes!("../assets/skyblock_core/textures/gui/sprites/storage_overlay/light/page/storage_slot.png").as_slice(),
        ];
        for png in assets {
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        }
    }

    #[test]
    fn three_page_rows_keep_hitboxes_aligned_after_scrolling_and_exclude_player_inventory() {
        let viewer = Viewer::default();
        let screen = [960.0, 620.0];
        let left = (screen[0] - 3.0 * 168.0 - 2.0 * 3.0) / 2.0;
        assert_eq!(
            viewer.overlay_page([left + 4.0, 12.0], screen, 0.0),
            Some(Page::Ender(0))
        );
        assert_eq!(
            viewer.overlay_page([left + 168.0 + 7.0, 12.0], screen, 0.0),
            Some(Page::Ender(1))
        );
        assert_eq!(
            viewer.overlay_page([left + 4.0, 12.0], screen, -53.0),
            Some(Page::Ender(3))
        );
        assert_eq!(
            viewer.overlay_page([left + 4.0, 600.0], screen, -53.0),
            None
        );
        assert_eq!(viewer.overlay_page([left + 169.0, 12.0], screen, 0.0), None);
        assert_eq!(viewer.columns(960.0), 3);
        assert_eq!(viewer.columns(380.0), 2);
    }

    #[test]
    fn cached_geometry_does_not_require_decoding_and_rejects_gaps() {
        let mut viewer = Viewer::default();
        viewer.cached_lengths.insert(Page::Ender(0), 45);
        let screen = [960.0, 620.0];
        let [[x, y, w, h], second, _, fourth, ..] = viewer.card_rects(screen, 0.0);
        assert_eq!(h, 107.0);
        assert_eq!(fourth[1], y + h + 3.0);
        assert_eq!(second[1], y);
        assert_eq!(
            viewer.overlay_page([x + w + 1.0, y + 3.0], screen, 0.0),
            None
        );
        assert_eq!(
            viewer.overlay_page([x + 4.0, y + h + 1.0], screen, 0.0),
            None
        );
        assert!(viewer.pages.is_empty());
    }

    #[test]
    fn inventory_hotbar_has_the_original_four_pixel_gap_and_fits_the_screen() {
        let screen = [360.0, 200.0];
        let first = player_slot_rect(screen, 9).unwrap();
        let last_main_row = player_slot_rect(screen, 27).unwrap();
        let hotbar = player_slot_rect(screen, 0).unwrap();
        let last_hotbar = player_slot_rect(screen, 8).unwrap();
        assert_eq!(first[0], hotbar[0]);
        assert_eq!(hotbar[1] - (last_main_row[1] + last_main_row[3]), 4.0);
        assert_eq!(last_hotbar[1] + last_hotbar[3], 191.0);
        assert!(contains(hotbar, [hotbar[0] + 8.0, hotbar[1] + 17.0]));
        assert!(!contains(hotbar, [hotbar[0] + 8.0, hotbar[1] - 1.0]));
    }

    #[test]
    fn cached_components_keep_nbt_numeric_types_and_escaped_strings() {
        let tag = Tag::Compound(
            [
                ("byte".into(), Tag::Byte(1)),
                ("float".into(), Tag::Float(1.25f32.to_bits())),
                ("longs".into(), Tag::LongArray(vec![1, -2])),
                ("text".into(), Tag::String("quote: \"ok\"".into())),
            ]
            .into(),
        );
        assert_eq!(
            snbt(&tag, 0).unwrap(),
            r#"{"byte":1b,"float":1.25f,"longs":[L;1L,-2L],"text":"quote: \"ok\""}"#
        );
    }
}
