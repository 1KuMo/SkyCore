// SPDX-License-Identifier: GPL-3.0-only
//! Enhanced Storage 2.0.0-inspired native storage overlay.
//! Only opened pages are captured. Private contents stay in instance data,
//! never in mod assets or telemetry.
use crate::storage_pages::Page;
use mod_api::{ClientHost, DrawContext, ItemStack, LevelRef, MenuSlotKind, Tag};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    time::{Duration, Instant},
};

/// Skysoft StoragePreviews grid, appended to the ordinary item tooltip.
#[derive(Clone)]
pub struct Preview {
    pub items: Vec<Option<ItemStack>>,
    pub last_seen: bool,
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
    document: Value,
    loaded: bool,
    dirty: bool,
    next: Option<Instant>,
    embedded: Option<(u64, Option<Preview>)>,
    pending: Option<PendingAction>,
    navigating_to: Option<(Page, Instant)>,
    overlay_scroll: f32,
    settings: Settings,
    live_page: Option<Page>,
    live_slots: usize,
    encoded_page: Option<Page>,
    screen_size: Option<[f32; 2]>,
}
enum PendingAction {
    Open(Page),
    Slot {
        menu: mod_api::MenuRef,
        slot: usize,
        button: mod_api::MouseButton,
        shift: bool,
    },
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
        let slots = if self.live_page == Some(page) {
            self.live_slots
        } else {
            self.pages.get(&page).map_or(0, Vec::len)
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
        if self
            .navigating_to
            .is_some_and(|(_, at)| at.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        self.overlay_scroll = 0.0;
        self.pending = None;
        self.navigating_to = None;
        self.screen_size = None;
    }

    pub fn sync(&mut self, host: &dyn ClientHost) {
        let level = host.local_player().and_then(|p| p.level(host));
        let namespace = namespace(host);
        // Never mix accounts/profiles. Without a verified profile, keep only
        // the current world's in-memory observations and do not persist them.
        if self.namespace != namespace || (namespace.is_none() && self.level != level) {
            self.save(host);
            self.pages.clear();
            self.encoded_page = None;
            self.namespace = namespace;
            self.next = None;
            self.loaded = false;
        }
        self.level = level;
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.document =
            crate::inventory::load_json(host, FILE, "skyblock_core:storage_previews.json");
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
            let decoded: Option<Vec<_>> = items
                .iter()
                .map(|value| {
                    if value.is_null() {
                        Some(None)
                    } else {
                        host.item_from_snbt(value.as_str()?).map(Some)
                    }
                })
                .collect();
            if let Some(items) = decoded {
                self.pages.insert(page, items);
            }
        }
    }

    pub fn observe(&mut self, host: &dyn ClientHost, force: bool) {
        self.sync(host);
        self.live_page = host
            .screen_title()
            .and_then(|title| Page::from_title(&crate::clean_zone_text(&title)));
        self.live_slots = self
            .live_page
            .and_then(|_| host.screen_menu())
            .and_then(|menu| {
                let kinds = menu.slot_kinds(host)?;
                Some(
                    kinds
                        .iter()
                        .filter(|kind| !matches!(kind, MenuSlotKind::Player(_)))
                        .count()
                        .saturating_sub(9),
                )
            })
            .unwrap_or(0);
        if !force && self.next.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.next = Some(Instant::now() + Duration::from_millis(250));
        let Some(page) = host
            .screen_title()
            .and_then(|t| Page::from_title(&crate::clean_zone_text(&t)))
        else {
            return;
        };
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let kinds = menu.slot_kinds(host).unwrap_or_default();
        let slots: Vec<_> = kinds
            .iter()
            .enumerate()
            .filter_map(|(i, k)| (!matches!(k, MenuSlotKind::Player(_))).then_some(i))
            .collect();
        if slots.len() < 18 || slots.len() > 54 || slots.len() % 9 != 0 {
            return;
        }
        // Skyblocker's storage pages reserve the first row for navigation.
        let Some(items): Option<Vec<_>> = slots[9..].iter().map(|&i| menu.slot(host, i)).collect()
        else {
            return;
        };
        let unchanged = self.pages.get(&page) == Some(&items);
        if unchanged && (self.namespace.is_none() || self.encoded_page == Some(page)) {
            return;
        }
        self.encoded_page = None;
        if let Some(namespace) = &self.namespace {
            let serialized: Option<Vec<_>> = items
                .iter()
                .map(|item| match item {
                    None => Some(Value::Null),
                    Some(item) => encode(host, item).map(Value::String),
                })
                .collect();
            if let Some(items) = serialized {
                self.encoded_page = Some(page);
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
        self.pages.insert(page, items);
    }

    pub fn save(&mut self, host: &dyn ClientHost) {
        if !self.dirty || self.namespace.is_none() {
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
            if let Some(items) = self.pages.get(&page) {
                lines.push(mod_api::Text::literal("§8Last seen contents"));
                return Some(Preview {
                    items: items.clone(),
                    last_seen: true,
                });
            }
            lines.push(mod_api::Text::literal(
                "§8Open this page once to cache its contents.",
            ));
        }
        // This is the active Skysoft module's second path: compressed contents
        // carried by the hovered backpack/cake bag itself, in any inventory.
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
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut hash);
        market.entries_revision.hash(&mut hash);
        let key = hash.finish();
        if let Some((old, preview)) = &self.embedded
            && *old == key
        {
            return preview.clone();
        }
        let preview = crate::public_item_data::container_items(&bytes).and_then(|items| {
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
                last_seen: false,
            })
        });
        self.embedded = Some((key, preview.clone()));
        preview
    }

    pub fn suppress_tooltip(&self, host: &dyn ClientHost, _mouse: [f32; 2]) -> bool {
        Self::is_storage_screen(host)
    }

    fn overlay_page(&self, mouse: [f32; 2], screen: [f32; 2], scroll: f32) -> Option<Page> {
        if mouse[1] >= (screen[1] - 100.0).max(0.0) {
            return None;
        }
        let card_w = 6.0 + self.settings.page_width as f32 * self.settings.slot_size;
        let gap = self.settings.card_spacing;
        let columns = self.columns(screen[0]);
        let total_w = columns as f32 * card_w + (columns - 1) as f32 * gap;
        let left = ((screen[0] - total_w) / 2.0).max(4.0);
        let top = 8.0 + scroll;
        if mouse[0] < left || mouse[1] < top {
            return None;
        }
        let column = ((mouse[0] - left) / (card_w + gap)).floor() as usize;
        let row = (0..27usize.div_ceil(columns)).find(|&row| {
            let y = top + self.row_top(row, columns);
            mouse[1] >= y && mouse[1] < y + self.row_height(row, columns)
        })?;
        if column >= columns {
            return None;
        }
        let x = left + column as f32 * (card_w + gap);
        if mouse[0] > x + card_w {
            return None;
        }
        let index = row * columns + column;
        (index < 27).then(|| Self::page_for_index(index))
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
        if let Some(menu) = host.screen_menu()
            && mouse[1] >= screen[1] - 90.0
        {
            let left = ((screen[0] - 162.0) / 2.0).max(4.0);
            let top = screen[1] - 85.0;
            let col = ((mouse[0] - left) / 18.0).floor() as isize;
            let row = ((mouse[1] - top) / 18.0).floor() as isize;
            let player_slot = match row {
                0..=2 if (0..9).contains(&col) => Some(9 + row as u32 * 9 + col as u32),
                4 if (0..9).contains(&col) => Some(col as u32),
                _ => None,
            };
            if let Some(player_slot) = player_slot {
                let slot = menu
                    .slot_kinds(host)
                    .unwrap_or_default()
                    .iter()
                    .position(|k| *k == MenuSlotKind::Player(player_slot));
                if let Some(slot) = slot {
                    self.pending = Some(PendingAction::Slot {
                        menu,
                        slot,
                        button: if button == 0 {
                            mod_api::MouseButton::Left
                        } else {
                            mod_api::MouseButton::Right
                        },
                        shift: modifiers & 1 != 0,
                    });
                }
            }
            return true;
        }
        let Some(page) = self.overlay_page(mouse, screen, self.overlay_scroll) else {
            return false;
        };
        let current = host
            .screen_title()
            .and_then(|title| Page::from_title(&crate::clean_zone_text(&title)));
        // Only the *live* page accepts inventory clicks. Cached items are
        // display-only, never sent as clicks to the unrelated current menu.
        if current == Some(page) {
            let Some(menu) = host.screen_menu() else {
                return true;
            };
            let slot_size = self.settings.slot_size;
            let columns = self.columns(screen[0]);
            let index = match page {
                Page::Ender(n) => n as usize,
                Page::Backpack(n) => 9 + n as usize,
            };
            let card_w = 6.0 + self.settings.page_width as f32 * slot_size;
            let gap = self.settings.card_spacing;
            let left =
                ((screen[0] - columns as f32 * card_w - (columns - 1) as f32 * gap) / 2.0).max(4.0);
            let x = left + (index % columns) as f32 * (card_w + gap) + 3.0;
            let y = 8.0 + self.overlay_scroll + self.row_top(index / columns, columns) + 13.0;
            let col = ((mouse[0] - x) / slot_size).floor() as isize;
            let row = ((mouse[1] - y) / slot_size).floor() as isize;
            let slots = menu.slot_kinds(host).unwrap_or_default();
            let container: Vec<_> = slots
                .iter()
                .enumerate()
                .filter_map(|(i, k)| (!matches!(k, MenuSlotKind::Player(_))).then_some(i))
                .collect();
            let contents = container.get(9..).unwrap_or(&[]);
            let pos = row * self.settings.page_width as isize + col;
            if (0..self.settings.page_width as isize).contains(&col)
                && row >= 0
                && let Some(&slot) = contents.get(pos as usize)
            {
                self.pending = Some(PendingAction::Slot {
                    menu,
                    slot,
                    button: if button == 0 {
                        mod_api::MouseButton::Left
                    } else {
                        mod_api::MouseButton::Right
                    },
                    shift: modifiers & 1 != 0,
                });
            }
        } else if button == 0 {
            self.pending = Some(PendingAction::Open(page));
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
        let columns = self.columns(screen[0]);
        let rows = 27usize.div_ceil(columns);
        let content_height = self.row_top(rows, columns);
        let viewport_height = (screen[1] - 108.0).max(0.0);
        let minimum = (viewport_height - content_height).min(0.0);
        self.overlay_scroll =
            (self.overlay_scroll - amount as f32 * self.settings.scroll_speed).clamp(minimum, 0.0);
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
            PendingAction::Open(page) => {
                if host.send_chat(&page.command()).is_ok() {
                    self.navigating_to = Some((page, Instant::now()));
                }
            }
            PendingAction::Slot {
                menu,
                slot,
                button,
                shift,
            } if host.screen_menu() == Some(menu) => {
                let click = if shift {
                    mod_api::MenuClick::QuickMove { slot }
                } else {
                    mod_api::MenuClick::Pickup {
                        slot: Some(slot),
                        button,
                    }
                };
                let _ = menu.click(host, &[click]);
            }
            PendingAction::Slot { .. } => {}
        }
    }

    pub fn render(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        if !Self::is_storage_screen(host) {
            return;
        }
        if let Some((page, at)) = self.navigating_to
            && (at.elapsed() > Duration::from_secs(3)
                || host
                    .screen_title()
                    .and_then(|title| Page::from_title(&crate::clean_zone_text(&title)))
                    == Some(page))
        {
            self.navigating_to = None;
        }
        let screen = draw.size();
        self.screen_size = Some(screen);
        let card_w = 6.0 + self.settings.page_width as f32 * self.settings.slot_size;
        let gap = self.settings.card_spacing;
        let columns = self.columns(screen[0]);
        let total_w = columns as f32 * card_w + (columns - 1) as f32 * gap;
        let left = ((screen[0] - total_w) / 2.0).max(4.0);
        let top = 8.0 + self.overlay_scroll;
        let clipped = draw
            .push_clip([0.0, 0.0, screen[0], (screen[1] - 100.0).max(0.0)])
            .is_ok();
        let viewport = [
            left - 8.0,
            0.0,
            total_w + 16.0,
            (screen[1] - 100.0).max(0.0),
        ];
        let current_page = self.live_page;
        let page_sprite = self.settings.theme.sprite("page", "storage_slot");
        draw.gui_nine_slice(
            &self.settings.theme.sprite("panel", "main_panel"),
            viewport,
            u32::MAX,
        );
        let mut hovered_stack = None;
        for index in 0..27usize {
            let column = index % columns;
            let row = index / columns;
            let x = left + column as f32 * (card_w + gap);
            let y = top + self.row_top(row, columns);
            let page = Self::page_for_index(index);
            let card_h = self.card_height(page);
            // The clip already hides these cards. Leave room for icons that
            // extend past their slot before skipping the entire card.
            if clipped && (y + card_h + 32.0 <= 0.0 || y - 32.0 >= viewport[3]) {
                continue;
            }
            let hovered =
                mouse[0] >= x && mouse[0] <= x + card_w && mouse[1] >= y && mouse[1] <= y + card_h;
            let current = current_page == Some(page);
            let card_part = if current {
                "page_card_active"
            } else if hovered {
                "page_card_hover"
            } else {
                "page_card_idle"
            };
            draw.gui_nine_slice(
                &self.settings.theme.sprite("page", card_part),
                [x, y, card_w, card_h],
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
            let live = current;
            let live_items = if live {
                host.screen_menu().and_then(|menu| {
                    let kinds = menu.slot_kinds(host)?;
                    let slots: Vec<_> = kinds
                        .iter()
                        .enumerate()
                        .filter_map(|(i, k)| (!matches!(k, MenuSlotKind::Player(_))).then_some(i))
                        .collect();
                    slots
                        .get(9..)?
                        .iter()
                        .map(|&i| menu.slot(host, i))
                        .collect::<Option<Vec<_>>>()
                })
            } else {
                None
            };
            let items = live_items.as_ref().or_else(|| self.pages.get(&page));
            let known = items.is_some();
            if !known {
                draw.text(
                    "Click To Open",
                    [x + (card_w - 54.0) / 2.0, y + (card_h - 9.0) / 2.0],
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
                            hovered_stack = Some(item.clone());
                        }
                    }
                }
                if self.settings.show_empty_slot_count {
                    let empty = (0..items.len().min(45))
                        .filter(|slot| items.get(*slot).is_none_or(|item| item.is_none()))
                        .count();
                    draw.text(
                        &format!("{empty}/{}", items.len().min(45)),
                        [x + card_w - 25.0, y + 3.0],
                        self.settings.theme.secondary_color(),
                        false,
                    );
                }
            }
        }
        if clipped {
            let _ = draw.pop_clip();
        }
        if let Some(menu) = host.screen_menu() {
            let left = ((screen[0] - 162.0) / 2.0).max(4.0);
            let top = screen[1] - 85.0;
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
            let kinds = menu.slot_kinds(host).unwrap_or_default();
            for (slot, kind) in kinds.iter().enumerate() {
                let MenuSlotKind::Player(index) = kind else {
                    continue;
                };
                let pos = match index {
                    9..=35 => Some(((index - 9) % 9, (index - 9) / 9)),
                    0..=8 => Some((*index, 4)),
                    _ => None,
                };
                let Some((col, row)) = pos else { continue };
                let x = left + col as f32 * 18.0;
                let y = top + row as f32 * 18.0;
                draw.gui_nine_slice(
                    &self.settings.theme.sprite("page", "storage_slot"),
                    [x, y, 18.0, 18.0],
                    u32::MAX,
                );
                if let Some(Some(item)) = menu.slot(host, slot) {
                    let _ = draw.gui_draw_item_with(&item, [x + 1.0, y + 1.0], None);
                }
            }
            if let Some(Some(carried)) = menu.carried(host) {
                let _ = draw.gui_draw_item_with(&carried, [mouse[0] - 8.0, mouse[1] - 8.0], None);
                hovered_stack = None;
            }
        }
        if let Some(item) = hovered_stack {
            let mut lines = Vec::new();
            if let Some(name) = item.display_name(host) {
                lines.push(name);
            }
            lines.extend(item.lore(host));
            if !lines.is_empty() {
                let _ = draw.gui_tooltip(&lines, mouse);
            }
        }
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
