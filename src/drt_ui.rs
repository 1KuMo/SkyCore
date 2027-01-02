//! DRT window and menu overlays for the native Horizon UI.
use crate::{drt, drt_style as style, economy};
use mod_api::{ClientHost, DrawContext, ScreenView};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use style::{ACCENT, ALT, BAD, BORDER, GOOD, MUTED, PANEL, SECONDARY, TEXT, WINDOW as BG, Window};
const SELECT: u32 = 0xff202a52;

#[path = "drt_pages.rs"]
mod pages;
use pages::OverviewMetric;

#[derive(Clone, Copy, PartialEq, Eq)]
enum OverviewMenu {
    Metric,
    Period,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Overview,
    Runs,
    Loot,
    Croesus,
    Overlay,
    Settings,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Overview,
        Self::Loot,
        Self::Runs,
        Self::Overlay,
        Self::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Runs => "Runs",
            Self::Loot => "Loot",
            Self::Croesus => "Croesus",
            Self::Overlay => "Overlay",
            Self::Settings => "Settings",
        }
    }

    fn compact_label(self) -> &'static str {
        match self {
            Self::Overview => "Ovr",
            Self::Overlay => "HUD",
            Self::Settings => "Set",
            _ => self.label(),
        }
    }

    pub fn from_command(command: Option<&str>) -> Option<Self> {
        match command {
            None => Some(Self::Overview),
            Some("runs") => Some(Self::Runs),
            Some("loot") => Some(Self::Loot),
            Some("croesus") => Some(Self::Croesus),
            Some("overlay" | "move") => Some(Self::Overlay),
            Some("config" | "settings") => Some(Self::Settings),
            _ => None,
        }
    }
}

pub(super) enum Action {
    None,
    Close,
    Toggle(&'static str),
    Move,
    Scale(f32),
    Preset(drt::Preset),
    ResetPosition,
    Clear(Option<&'static str>),
    Copy(String),
}

#[derive(Clone, Copy)]
enum Target {
    Page(Page),
    Floor(Option<&'static str>),
    Search,
    Chest(Option<usize>),
    Sort(usize),
    Toggle(&'static str),
    Move,
    Scale(f32),
    Preview(drt::Preset),
    ApplyPreset(drt::Preset),
    CancelPreview,
    ResetPosition,
    FloorOffset(isize),
    OpenOverviewMenu(OverviewMenu),
    Metric(OverviewMetric),
    Period(usize),
    OverviewFloor(Option<&'static str>),
    RunSort,
    Run(u64),
    RunLoot(usize),
    Clear,
    Close,
}

pub(super) struct View {
    page: Page,
    floor: Option<&'static str>,
    search: String,
    typing: bool,
    selected: Option<usize>,
    left: usize,
    right: usize,
    sort: usize,
    ascending: bool,
    hits: Vec<([f32; 4], Target)>,
    left_rect: [f32; 4],
    mouse: [f32; 2],
    floor_offset: usize,
    metric: OverviewMetric,
    period: usize,
    overview_floor: Option<&'static str>,
    overview_menu: Option<OverviewMenu>,
    overview_anchor: Option<style::Rect>,
    run_sort: usize,
    run_search: String,
    selected_run: Option<u64>,
    overlay_preview: Option<drt::Preset>,
    clear_armed: Option<Instant>,
    reset_armed: Option<Instant>,
    pub(super) action_error: Option<String>,
    tooltip: Option<String>,
    loot_copy: Vec<([f32; 4], String, String)>,
    loot_focus: Option<String>,
}

impl View {
    pub fn new(page: Page) -> Self {
        Self {
            page,
            floor: None,
            search: String::new(),
            typing: false,
            selected: None,
            left: 0,
            right: 0,
            sort: 3,
            ascending: false,
            hits: Vec::new(),
            left_rect: [0.0; 4],
            mouse: [f32::MIN; 2],
            floor_offset: 0,
            metric: OverviewMetric::CumulativeProfit,
            period: 1,
            overview_floor: None,
            overview_menu: None,
            overview_anchor: None,
            run_sort: 0,
            run_search: String::new(),
            selected_run: None,
            overlay_preview: None,
            clear_armed: None,
            reset_armed: None,
            action_error: None,
            tooltip: None,
            loot_copy: Vec::new(),
            loot_focus: None,
        }
    }

    pub fn click(&mut self, mouse: [f32; 2], button: i32) -> Action {
        if self.page == Page::Loot
            && let Some((_, name, text)) = self
                .loot_copy
                .iter()
                .find(|(rect, _, _)| inside(*rect, mouse))
        {
            self.loot_focus = Some(name.clone());
            if button == 1 {
                return Action::Copy(text.clone());
            }
        }
        if button != 0 {
            return Action::None;
        }
        let target = self
            .hits
            .iter()
            .rev()
            .find(|(rect, _)| inside(*rect, mouse))
            .map(|(_, action)| *action);
        if self.overview_menu.is_some()
            && !matches!(
                target,
                Some(
                    Target::OpenOverviewMenu(_)
                        | Target::Metric(_)
                        | Target::Period(_)
                        | Target::Page(_)
                        | Target::Close
                )
            )
        {
            self.overview_menu = None;
            return Action::None;
        }
        self.typing = matches!(target, Some(Target::Search));
        match target {
            Some(Target::Close) => return Action::Close,
            Some(Target::Move) => return Action::Move,
            Some(Target::Scale(step)) => return Action::Scale(step),
            Some(Target::ApplyPreset(preset)) => {
                self.overlay_preview = None;
                return Action::Preset(preset);
            }
            Some(Target::Preview(preset)) => self.overlay_preview = Some(preset),
            Some(Target::CancelPreview) => self.overlay_preview = None,
            Some(Target::ResetPosition) => {
                if self
                    .reset_armed
                    .take()
                    .is_some_and(|until| Instant::now() < until)
                {
                    return Action::ResetPosition;
                }
                self.reset_armed = Some(Instant::now() + Duration::from_secs(5));
            }
            Some(Target::Clear) => {
                if self
                    .clear_armed
                    .take()
                    .is_some_and(|until| Instant::now() < until)
                {
                    self.selected = None;
                    return Action::Clear(self.floor);
                }
                self.clear_armed = Some(Instant::now() + Duration::from_secs(5));
            }
            Some(Target::FloorOffset(delta)) => {
                self.floor_offset = self.floor_offset.saturating_add_signed(delta);
            }
            Some(Target::OpenOverviewMenu(menu)) => {
                self.overview_menu = (self.overview_menu != Some(menu)).then_some(menu);
            }
            Some(Target::Metric(metric)) => {
                self.metric = metric;
                self.overview_menu = None;
            }
            Some(Target::Period(period)) => {
                self.period = period;
                self.overview_menu = None;
            }
            Some(Target::OverviewFloor(floor)) => self.overview_floor = floor,
            Some(Target::RunSort) => self.run_sort = (self.run_sort + 1) % 4,
            Some(Target::Run(id)) => self.selected_run = Some(id),
            Some(Target::RunLoot(index)) => {
                self.selected = Some(index);
                self.floor = None;
                self.search.clear();
                self.page = Page::Loot;
                self.left = 0;
                self.right = 0;
            }
            Some(Target::Toggle(path)) => return Action::Toggle(path),
            Some(Target::Page(page)) => {
                self.page = page;
                self.overview_menu = None;
                self.clear_armed = None;
                self.loot_focus = None;
                self.floor_offset = 0;
                self.left = 0;
                self.right = 0;
            }
            Some(Target::Floor(floor)) => {
                self.floor = floor;
                self.clear_armed = None;
                self.loot_focus = None;
                self.selected_run = None;
                self.selected = None;
                self.left = 0;
                self.right = 0;
            }
            Some(Target::Chest(index)) => {
                self.selected = index;
                self.loot_focus = None;
                self.right = 0;
            }
            Some(Target::Sort(sort)) => {
                self.ascending = self.sort == sort && !self.ascending;
                self.sort = sort;
                self.right = 0;
            }
            _ => {}
        }
        Action::None
    }

    pub fn scroll(&mut self, mouse: [f32; 2], amount: f64) {
        if amount == 0.0 {
            return;
        }
        let scroll = if self.page != Page::Loot || inside(self.left_rect, mouse) {
            &mut self.left
        } else {
            &mut self.right
        };
        let step = if self.page == Page::Settings { 18 } else { 3 };
        *scroll = scroll.saturating_add_signed(if amount > 0.0 { -step } else { step });
    }

    pub fn key(&mut self, key: &str) -> bool {
        if key == "key.keyboard.escape" {
            return self.overview_menu.take().is_none();
        }
        if self.typing && key == "key.keyboard.backspace" {
            if self.page == Page::Runs {
                self.run_search.pop();
                self.left = 0;
            } else {
                self.search.pop();
            }
            self.right = 0;
        }
        if key == "key.keyboard.enter" {
            self.typing = false;
        }
        false
    }

    pub fn char_typed(&mut self, value: char) {
        let search = if self.page == Page::Runs {
            &mut self.run_search
        } else {
            &mut self.search
        };
        if self.typing && !value.is_control() && search.len() < 100 {
            search.push(value);
            self.left = 0;
            self.right = 0;
        }
    }

    fn button(
        &mut self,
        draw: &mut dyn DrawContext,
        rect: [f32; 4],
        label: &str,
        selected: bool,
        action: Target,
    ) {
        let hover = inside(rect, self.mouse);
        let tab = matches!(action, Target::Page(_) | Target::FloorOffset(_))
            || matches!(action, Target::Floor(_)) && self.page == Page::Loot;
        let (bg, border, color) = if tab {
            if selected {
                (SELECT, 0xff6a6ab0, 0xffe6e8f2)
            } else if hover {
                (0xff17172a, 0xff51557e, 0xffc2c8e0)
            } else {
                (0xff0f0f1d, 0xff343458, style::floor_color(label))
            }
        } else if selected {
            (0xff222642, 0xff6268a8, 0xffe6e8f2)
        } else if hover {
            (0xff222641, 0xff51557e, 0xffe6e8f2)
        } else {
            (
                0xff171b30,
                0xff3f426d,
                if matches!(action, Target::Floor(_)) {
                    style::floor_color(label)
                } else {
                    SECONDARY
                },
            )
        };
        style::panel(draw, rect, bg, border);
        let label = style::truncate(draw, label, (rect[2] - 6.0).max(1.0));
        style::center(draw, rect, &label, color);
        self.hits.push((rect, action));
    }

    pub fn draw(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
        market: &economy::Market,
        settings: &drt::Settings,
    ) {
        self.hits.clear();
        self.loot_copy.clear();
        self.tooltip = None;
        self.overview_anchor = None;
        self.mouse = mouse;
        let [screen_width, screen_height] = draw.size();
        let window = Window::new([screen_width, screen_height]);
        draw.fill([0.0, 0.0, screen_width, screen_height], 0xaa00_0000);
        style::panel(draw, window.rect, BG, style::WINDOW_BORDER);
        self.nav(draw, window);
        let (history, error) = drt::snapshot();
        let content_start = self.hits.len();
        let clipped = draw.push_clip(window.content).is_ok();
        match self.page {
            Page::Overview => self.draw_overview(draw, &history, window.content),
            Page::Runs => self.draw_runs(draw, &history, window.content),
            Page::Loot => self.draw_loot(host, draw, market, &history, window),
            Page::Croesus => self.croesus(draw, window.content),
            Page::Overlay => self.draw_overlay(draw, settings, window.content),
            Page::Settings => self.draw_settings(draw, settings, window.content),
        }
        if clipped {
            let _ = draw.pop_clip();
        }
        self.clip_hits(content_start, window.content);
        if self.page == Page::Overview {
            self.draw_overview_menu(draw, window.rect);
        }
        if let Some(label) = &self.tooltip {
            let [x, y, w, h] = window.rect;
            let label = style::truncate(draw, label, (w - 18.0).max(1.0));
            let tw = draw.text_width(&label) + 10.0;
            let tx = if mouse[0] + 10.0 + tw > x + w - 4.0 {
                mouse[0] - tw - 10.0
            } else {
                mouse[0] + 10.0
            };
            let tx = tx.clamp(x + 4.0, (x + w - tw - 4.0).max(x + 4.0));
            let ty = (mouse[1] + 10.0).clamp(y + 4.0, (y + h - 21.0).max(y + 4.0));
            draw.fill([tx, ty, tw, 17.0], 0xff555a8c);
            draw.fill([tx + 1.0, ty + 1.0, tw - 2.0, 15.0], 0xf218182a);
            draw.text(&label, [tx + 5.0, ty + 4.0], TEXT, false);
        }
        if let Some(error) = self.action_error.as_deref().or(error.as_deref()) {
            let [x, y, w, h] = window.rect;
            draw.text(
                &style::truncate(draw, error, w - 20.0),
                [x + 10.0, y + h - 9.0],
                BAD,
                true,
            );
        }
    }

    fn hover(&mut self, rect: [f32; 4], text: impl Into<String>) {
        if inside(rect, self.mouse) {
            self.tooltip = Some(text.into());
        }
    }

    fn nav(&mut self, draw: &mut dyn DrawContext, window: Window) {
        let [left, top, width, _] = window.rect;
        let y = top + 6.0;
        let brand_x = left + 10.0;
        draw.text("DRT", [brand_x, style::text_y(y, 22.0)], ACCENT, true);
        let mut x = brand_x + draw.text_width("DRT") + 14.0;
        let close_x = left + width - 30.0;
        let full_width = Page::ALL
            .iter()
            .map(|tab| draw.text_width(tab.label()) + 14.0)
            .sum::<f32>()
            + 16.0;
        let compact = x + full_width > close_x - 6.0;
        let padding = if compact { 8.0 } else { 14.0 };
        let gap = if compact { 2.0 } else { 4.0 };
        for page in Page::ALL {
            let label = if compact {
                page.compact_label()
            } else {
                page.label()
            };
            let w = draw.text_width(label) + padding;
            self.button(
                draw,
                [x, y, w, 22.0],
                label,
                self.page == page,
                Target::Page(page),
            );
            x += w + gap;
        }
        let close = [close_x, y, 20.0, 22.0];
        let hover = inside(close, self.mouse);
        style::panel(
            draw,
            close,
            if hover { 0xff222641 } else { 0xff171b30 },
            if hover { 0xffff6b6b } else { 0xff3f426d },
        );
        style::center(draw, close, "x", if hover { 0xffff6b6b } else { SECONDARY });
        self.hits.push((close, Target::Close));
        draw.fill([brand_x, y + 24.0, width - 20.0, 1.0], BORDER);
    }

    fn croesus(&mut self, draw: &mut dyn DrawContext, [x, y, w, h]: style::Rect) {
        let data = drt::croesus_snapshot();
        let mut rows = vec![];
        if !data.page.is_empty() {
            rows.push((
                format!("Last page: {} • {} runs", data.page, data.runs.len()),
                TEXT,
            ));
            rows.extend(data.runs.into_iter().map(|run| (run, MUTED)));
        }
        if !data.offers.is_empty() {
            let mut rewards = vec![(
                format!(
                    "Last chests • {}",
                    data.floor.as_deref().unwrap_or("Unknown floor")
                ),
                TEXT,
            )];
            for (chest, opened) in data.offers {
                let status = if opened { "Opened" } else { "Preview" };
                let value = (!chest.loot.is_empty()).then(|| chest.profit()).flatten();
                rewards.push((
                    format!(
                        "{} • {status} • Cost {} • Est. {}",
                        chest.tier,
                        value_label(chest.cost),
                        profit_label(value)
                    ),
                    profit_color(value),
                ));
                rewards.extend(
                    chest
                        .loot
                        .into_iter()
                        .map(|item| (format!("    {} ×{}", item.name, item.count), MUTED)),
                );
            }
            rewards.append(&mut rows);
            rows = rewards;
        }
        if rows.is_empty() {
            rows.push((
                "Open Croesus to see recent runs; select one to see its chests.".to_owned(),
                MUTED,
            ));
        }
        let visible = ((h - 8.0) / 13.0).max(0.0) as usize;
        self.left = self.left.min(rows.len().saturating_sub(visible));
        for (i, (text, color)) in rows.into_iter().skip(self.left).take(visible).enumerate() {
            draw.text(
                &fit(draw, &text, w - 35.0),
                [x + 8.0, y + 13.0 * i as f32],
                color,
                true,
            );
        }
    }
}

pub(super) fn icon(
    host: &dyn ClientHost,
    market: &economy::Market,
    id: &str,
) -> Option<mod_api::ItemStack> {
    let entry = market.entries.iter().find(|entry| entry.id == id)?;
    let key = host.item_key(&mod_api::Identifier::parse(&entry.material).ok()?)?;
    economy::icon(
        entry,
        &std::collections::HashMap::from([(entry.material.clone(), key)]),
    )
}

fn frame(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], background: u32) {
    if w < 2.0 || h < 2.0 {
        return;
    }
    draw.fill([x, y, w, h], BORDER);
    draw.fill([x + 1.0, y + 1.0, w - 2.0, h - 2.0], background);
}

use style::contains as inside;

fn average((count, total): (u64, Option<i64>)) -> Option<i64> {
    total?.checked_div(i64::try_from(count).ok()?)
}

pub(super) fn value_label(value: Option<i64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| style::coins(value, false))
}

fn profit_label(value: Option<i64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| style::coins(value, true))
}

fn profit_color(value: Option<i64>) -> u32 {
    match value {
        Some(n) if n < 0 => BAD,
        Some(_) => GOOD,
        None => MUTED,
    }
}

pub(super) fn chest_overlay(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    screen: &ScreenView<'_>,
    market: &economy::Market,
    settings: &drt::Settings,
) {
    if !settings.enabled || !settings.croesus {
        return;
    }
    let Some(title) = screen
        .title
        .map(|title| crate::clean_zone_text(&title.plain()))
    else {
        return;
    };
    let [x, y, w, _] = screen.rect;
    let market_options = economy::Settings {
        essence: settings.essence,
        kismet: true,
        ..Default::default()
    };
    if drt::croesus_page(&title) && host.screen_menu().is_some() {
        let data = drt::croesus_snapshot();
        let label = if data.page == title && !data.runs.is_empty() {
            format!("DRT: {} runs on this page", data.runs.len())
        } else {
            "DRT: Select a run to see its chests".to_owned()
        };
        let top = (y - 26.0).max(0.0);
        frame(draw, [x, top, w, 24.0], BG);
        draw.text(
            &fit(draw, &label, w - 10.0),
            [x + 5.0, top + 3.0],
            TEXT,
            true,
        );
        draw.text("/drt croesus", [x + 5.0, top + 13.0], MUTED, true);
    } else if drt::offer_menu(&title) {
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let Some(kinds) = menu.slot_kinds(host) else {
            return;
        };
        let mut offers = Vec::new();
        for (index, kind) in kinds.into_iter().enumerate() {
            if kind != mod_api::MenuSlotKind::Storage {
                continue;
            }
            let Some(stack) = menu.slot(host, index).flatten() else {
                continue;
            };
            let Some(name) = stack
                .display_name_plain(host)
                .map(|name| crate::clean_zone_text(&name))
            else {
                continue;
            };
            if !crate::chest_profit::chest_name(&name) {
                continue;
            }
            let (profit, opened) =
                crate::chest_profit::croesus_stack_info(host, &stack, market, &market_options);
            if profit.cost.is_some() || opened || !profit.missing.is_empty() || profit.value != 0.0
            {
                offers.push((name, profit, opened, stack));
            }
        }
        if offers.is_empty() {
            return;
        }
        offers.sort_by_key(|(name, _, _, _)| {
            ["Bedrock", "Obsidian", "Emerald", "Diamond", "Gold", "Wood"]
                .iter()
                .position(|tier| name.starts_with(tier))
                .unwrap_or(6)
        });
        let best = offers
            .iter()
            .enumerate()
            .filter(|(_, (_, value, opened, _))| !opened && value.complete() && value.value > 0.0)
            .max_by(|(_, a), (_, b)| a.1.value.total_cmp(&b.1.value))
            .map(|(index, _)| index);
        let next = best.and_then(|best| {
            let key = market.sell("DUNGEON_CHEST_KEY")?;
            offers
                .iter()
                .enumerate()
                .filter(|(index, (_, value, opened, _))| {
                    *index != best && !opened && value.complete() && value.value > key
                })
                .max_by(|(_, a), (_, b)| a.1.value.total_cmp(&b.1.value))
                .map(|(index, _)| (index, key))
        });
        let [sw, sh] = draw.size();
        let height = 19.0
            + offers.len() as f32 * 16.0
            + if best.is_some() {
                41.0 + if next.is_some() { 16.0 } else { 0.0 }
            } else {
                0.0
            };
        let scale = 1.0f32.min((sw - 8.0) / 178.0).min((sh - 8.0) / height);
        if scale <= 0.0 {
            return;
        }
        let px = (x + w + 8.0).clamp(4.0, (sw - (178.0 * scale).ceil() - 4.0).max(4.0));
        let py = (y - 2.0).clamp(4.0, (sh - (height * scale).ceil() - 4.0).max(4.0));
        let mut text = vec![mod_api::GuiDraw::Push(vec![
            mod_api::client::hud_layout::PoseOp::Translate(px, py),
            mod_api::client::hud_layout::PoseOp::Scale(scale, scale),
        ])];
        let line = |text: &mut Vec<_>, label: String, x: f32, y: f32, color| {
            text.push(mod_api::GuiDraw::Text {
                text: mod_api::Text::literal(label),
                x: x as i32,
                y: y as i32,
                color,
                shadow: true,
            });
        };
        line(&mut text, "Chests".to_owned(), 0.0, 4.0, TEXT);
        let mut offer_row = |entry: usize, ry: f32, index: Option<(usize, f64)>| {
            let (name, value, opened, stack) = &offers[entry];
            let tier = name.trim().strip_suffix(" Chest").unwrap_or(name.trim());
            let (_, color) = pages::chest_style(tier);
            let mut left = 0.0;
            let mut profit = value.value;
            if let Some((rank, fee)) = index {
                line(&mut text, format!("{rank}."), 0.0, ry + 4.0, 0xff8993ae);
                left = 16.0;
                profit -= fee;
                if rank == 2
                    && let Ok(id) = mod_api::Identifier::parse("minecraft:tripwire_hook")
                    && let Some(key) = host.item_key(&id)
                {
                    draw.item(key, [px + left * scale, py + ry * scale], 16.0 * scale);
                    left += 18.0;
                }
            }
            draw.item_stack(stack, [px + left * scale, py + ry * scale], 16.0 * scale);
            let shown = if *opened {
                "Opened".to_owned()
            } else if value.complete() {
                style::coins(profit.round() as i64, true)
            } else {
                "?".to_owned()
            };
            let value_x = 178.0 - draw.text_width(&shown);
            line(
                &mut text,
                fit(draw, tier, value_x - left - 24.0),
                left + 18.0,
                ry + 4.0,
                color,
            );
            line(
                &mut text,
                shown,
                value_x,
                ry + 4.0,
                if *opened {
                    0xffff55ff
                } else if !value.complete() {
                    MUTED
                } else if profit < 0.0 {
                    0xffff5555
                } else {
                    0xff55ff55
                },
            );
        };
        for i in 0..offers.len() {
            offer_row(i, 19.0 + i as f32 * 16.0, None);
        }
        let open_y = 27.0 + offers.len() as f32 * 16.0;
        if let Some(best) = best {
            offer_row(best, open_y + 17.0, Some((1, 0.0)));
            if let Some((next, fee)) = next {
                offer_row(next, open_y + 33.0, Some((2, fee)));
            }
            line(&mut text, "Open".to_owned(), 0.0, open_y + 4.0, TEXT);
        }
        text.push(mod_api::GuiDraw::Pop);
        let _ = draw.gui_paint(&text);
    }
}

pub(super) fn fit(draw: &dyn DrawContext, text: &str, width: f32) -> String {
    if draw.text_width(text) <= width {
        return text.to_owned();
    }
    let mut fitted = String::new();
    for character in text.chars() {
        fitted.push(character);
        if draw.text_width(&fitted) + draw.text_width("…") > width {
            fitted.pop();
            break;
        }
    }
    fitted.push('…');
    fitted
}
