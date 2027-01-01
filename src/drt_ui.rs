//! DRT window and menu overlays for the native Horizon UI.
use crate::{drt, economy};
use mod_api::{ClientHost, DrawContext, ScreenView};
use std::collections::BTreeMap;

const BG: u32 = 0xff101020;
const PANEL: u32 = 0xff141426;
const BORDER: u32 = 0xff3a3b65;
const TEXT: u32 = 0xffe6e8f4;
const MUTED: u32 = 0xffa4adc7;
const SELECT: u32 = 0xff202f55;
const GOOD: u32 = 0xff83dba5;
const BAD: u32 = 0xffed7777;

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
    const ALL: [Self; 6] = [
        Self::Overview,
        Self::Runs,
        Self::Loot,
        Self::Croesus,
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
        }
    }

    pub fn click(&mut self, mouse: [f32; 2], button: i32) -> Action {
        if button != 0 {
            return Action::None;
        }
        let target = self
            .hits
            .iter()
            .rev()
            .find(|(rect, _)| inside(*rect, mouse))
            .map(|(_, action)| *action);
        self.typing = matches!(target, Some(Target::Search));
        match target {
            Some(Target::Close) => return Action::Close,
            Some(Target::Move) => return Action::Move,
            Some(Target::Scale(step)) => return Action::Scale(step),
            Some(Target::Toggle(path)) => return Action::Toggle(path),
            Some(Target::Page(page)) => {
                self.page = page;
                self.left = 0;
                self.right = 0;
            }
            Some(Target::Floor(floor)) => {
                self.floor = floor;
                self.selected = None;
                self.left = 0;
                self.right = 0;
            }
            Some(Target::Chest(index)) => {
                self.selected = index;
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
        *scroll = scroll.saturating_add_signed(if amount > 0.0 { -3 } else { 3 });
    }

    pub fn key(&mut self, key: &str) -> bool {
        if key == "key.keyboard.escape" {
            return true;
        }
        if self.typing && key == "key.keyboard.backspace" {
            self.search.pop();
            self.right = 0;
        }
        if key == "key.keyboard.enter" {
            self.typing = false;
        }
        false
    }

    pub fn char_typed(&mut self, value: char) {
        if self.typing && !value.is_control() && self.search.len() < 100 {
            self.search.push(value);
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
        frame(draw, rect, if selected { SELECT } else { PANEL });
        draw.text(
            label,
            [
                rect[0] + (rect[2] - draw.text_width(label)) * 0.5,
                rect[1] + (rect[3] - 8.0) * 0.5,
            ],
            if selected { TEXT } else { MUTED },
            true,
        );
        self.hits.push((rect, action));
    }

    pub fn draw(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        market: &economy::Market,
        settings: &drt::Settings,
    ) {
        self.hits.clear();
        let [screen_width, screen_height] = draw.size();
        let w = (screen_width * 0.94).min(490.0);
        let h = (screen_height * 0.90).min(284.0);
        let panel = [8.0, 8.0, (w - 16.0).max(1.0), (h - 16.0).max(1.0)];
        frame(draw, panel, BG);
        draw.text("DRT", [18.0, 19.0], TEXT, true);
        let tab_width = ((w - 106.0) / Page::ALL.len() as f32).clamp(28.0, 68.0);
        for (index, page) in Page::ALL.into_iter().enumerate() {
            self.button(
                draw,
                [45.0 + index as f32 * tab_width, 13.0, tab_width - 3.0, 19.0],
                page.label(),
                self.page == page,
                Target::Page(page),
            );
        }
        self.button(
            draw,
            [w - 53.0, 13.0, 40.0, 19.0],
            "Close",
            false,
            Target::Close,
        );
        let (history, error) = drt::snapshot();
        let mut y = 40.0;
        if let Some(error) = error {
            draw.text(&error, [18.0, y], BAD, true);
            y += 14.0;
        }
        if matches!(self.page, Page::Overview | Page::Runs | Page::Loot) {
            let columns = ((w - 32.0) / 24.0).floor().max(1.0) as usize;
            for (index, filter) in std::iter::once(None)
                .chain(drt::FLOORS.into_iter().map(Some))
                .enumerate()
            {
                let at = [
                    16.0 + (index % columns) as f32 * 24.0,
                    y + (index / columns) as f32 * 18.0,
                    22.0,
                    16.0,
                ];
                self.button(
                    draw,
                    at,
                    filter.unwrap_or("All"),
                    self.floor == filter,
                    Target::Floor(filter),
                );
            }
            y += (drt::FLOORS.len() + 1).div_ceil(columns) as f32 * 18.0 + 8.0;
        }
        match self.page {
            Page::Overview => self.overview(draw, &history, y, w, h),
            Page::Runs => self.runs(draw, &history, y, w, h),
            Page::Loot => self.loot(host, draw, market, &history, y, w, h),
            Page::Croesus => self.croesus(draw, y, w, h),
            Page::Overlay => {
                draw.text("Overlay preview", [20.0, y], TEXT, true);
                draw.text("DRT [All]", [21.0, y + 22.0], 0xff55c8ff, true);
                draw.text("Runs 12 | 31:42", [21.0, y + 33.0], TEXT, true);
                draw.text("Profit +26.4M", [21.0, y + 44.0], GOOD, true);
                self.button(
                    draw,
                    [19.0, y + 65.0, 105.0, 20.0],
                    "Move / Resize HUD",
                    false,
                    Target::Move,
                );
                self.button(
                    draw,
                    [19.0, y + 90.0, 105.0, 20.0],
                    if settings.hud_always {
                        "Always visible"
                    } else {
                        "In dungeons"
                    },
                    settings.hud_always,
                    Target::Toggle("/drt/hud_always"),
                );
                let size_y = y + 116.0;
                draw.text(
                    &format!("HUD size: {:.0}%", settings.pos[2] * 100.0),
                    [20.0, size_y + 5.0],
                    TEXT,
                    true,
                );
                self.button(
                    draw,
                    [108.0, size_y, 24.0, 19.0],
                    "−",
                    false,
                    Target::Scale(-0.1),
                );
                self.button(
                    draw,
                    [135.0, size_y, 24.0, 19.0],
                    "+",
                    false,
                    Target::Scale(0.1),
                );
            }
            Page::Settings => {
                for (index, (label, key, enabled)) in [
                    ("Enabled", "/drt/enabled", settings.enabled),
                    ("Tracking", "/drt/tracking", settings.tracking),
                    ("HUD", "/drt/hud", settings.hud),
                    ("Croesus overlay", "/drt/croesus", settings.croesus),
                    ("Fancy Menu", "/drt/fancy", settings.fancy),
                    (
                        "Essence counts toward profit",
                        "/drt/essence",
                        settings.essence,
                    ),
                    (
                        "Bazaar sell offer pricing",
                        "/drt/bazaar_order",
                        settings.bazaar_order,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let row = y + index as f32 * 21.0;
                    draw.text(label, [20.0, row + 5.0], TEXT, true);
                    self.button(
                        draw,
                        [197.0_f32.min(w - 62.0), row, 43.0, 17.0],
                        if enabled { "On" } else { "Off" },
                        enabled,
                        Target::Toggle(key),
                    );
                }
            }
        }
    }

    fn croesus(&mut self, draw: &mut dyn DrawContext, y: f32, w: f32, h: f32) {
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
        let visible = ((h - y - 22.0) / 13.0).max(0.0) as usize;
        self.left = self.left.min(rows.len().saturating_sub(visible));
        for (i, (text, color)) in rows.into_iter().skip(self.left).take(visible).enumerate() {
            draw.text(
                &fit(draw, &text, w - 35.0),
                [18.0, y + 13.0 * i as f32],
                color,
                true,
            );
        }
    }

    fn overview(&self, draw: &mut dyn DrawContext, history: &drt::History, y: f32, w: f32, h: f32) {
        let mut counts = BTreeMap::<&str, (usize, u64)>::new();
        for run in history
            .runs
            .iter()
            .filter(|run| self.floor.is_none_or(|floor| floor == run.floor))
        {
            let totals = counts.entry(&run.floor).or_default();
            totals.0 += 1;
            totals.1 = totals.1.saturating_add(run.millis);
        }
        let profit = total_profit(history.chests.iter().filter(|chest| {
            self.floor
                .is_none_or(|floor| chest.floor.as_deref() == Some(floor))
        }));
        let runs = counts.values().map(|(count, _)| count).sum::<usize>();
        let duration = counts
            .values()
            .map(|(_, duration)| *duration)
            .fold(0u64, u64::saturating_add);
        draw.text("Overview", [19.0, y], TEXT, true);
        draw.text(
            &format!(
                "Runs {runs}   |   Time {}   |   Profit {}",
                drt::time(duration),
                profit_label(profit)
            ),
            [19.0, y + 19.0],
            profit_color(profit),
            true,
        );
        frame(
            draw,
            [17.0, y + 35.0, w - 34.0, (h - y - 53.0).max(0.0)],
            PANEL,
        );
        for (index, (floor, (count, time))) in counts
            .into_iter()
            .take(((h - y - 55.0) / 14.0).max(0.0) as usize)
            .enumerate()
        {
            draw.text(
                &format!("{floor}   {count} runs   {}", drt::time(time)),
                [24.0, y + 42.0 + index as f32 * 14.0],
                MUTED,
                true,
            );
        }
    }

    fn runs(&mut self, draw: &mut dyn DrawContext, history: &drt::History, y: f32, w: f32, h: f32) {
        draw.text("Runs", [18.0, y], TEXT, true);
        let runs: Vec<_> = history
            .runs
            .iter()
            .rev()
            .filter(|run| self.floor.is_none_or(|floor| floor == run.floor))
            .collect();
        let shown = ((h - y - 38.0) / 15.0).max(0.0) as usize;
        self.left = self.left.min(runs.len().saturating_sub(shown));
        frame(
            draw,
            [16.0, y + 16.0, w - 32.0, (h - y - 33.0).max(0.0)],
            PANEL,
        );
        if runs.is_empty() {
            draw.text(
                "No local runs recorded. Recent runs are under Croesus.",
                [22.0, y + 22.0],
                MUTED,
                true,
            );
        }
        for (i, run) in runs.iter().skip(self.left).take(shown).enumerate() {
            let score = run
                .score
                .map_or_else(|| "--".to_owned(), |score| score.to_string());
            draw.text(
                &format!("{}   {}    Score {score}", run.floor, drt::time(run.millis)),
                [22.0, y + 22.0 + 15.0 * i as f32],
                TEXT,
                true,
            );
        }
    }

    fn loot(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        market: &economy::Market,
        history: &drt::History,
        y: f32,
        w: f32,
        h: f32,
    ) {
        let left = (w * 0.30).max(80.0);
        let right = left + 22.0;
        let width = w - right - 16.0;
        let list_y = y + 29.0;
        let list_h = (h - list_y - 29.0).max(1.0);
        self.left_rect = [16.0, list_y, left - 3.0, list_h];
        let chests: Vec<_> = history
            .chests
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, chest)| {
                self.floor
                    .is_none_or(|floor| chest.floor.as_deref() == Some(floor))
            })
            .collect();
        let search = [right, y, width, 18.0];
        frame(draw, search, PANEL);
        self.hits.push((search, Target::Search));
        draw.text(
            if self.search.is_empty() {
                "Search loot"
            } else {
                &self.search
            },
            [right + 5.0, y + 5.0],
            if self.typing { TEXT } else { MUTED },
            true,
        );
        frame(draw, self.left_rect, PANEL);
        frame(draw, [right, list_y, width, list_h], PANEL);
        if chests.is_empty() {
            draw.text(
                &fit(draw, "No confirmed loot recorded yet.", width - 10.0),
                [right + 5.0, list_y + 22.0],
                MUTED,
                true,
            );
        }
        let visible = ((list_h - 18.0) / 16.0).max(0.0) as usize;
        self.left = self.left.min(chests.len().saturating_sub(visible));
        let label = format!("All Chests ({})", chests.len());
        self.button(
            draw,
            [17.0, list_y + 1.0, left - 5.0, 15.0],
            &label,
            self.selected.is_none(),
            Target::Chest(None),
        );
        for (index, &(id, chest)) in chests.iter().skip(self.left).take(visible).enumerate() {
            let label = format!("#{} {} Chest", id + 1, chest.tier);
            let pos = list_y + 16.0 + 16.0 * index as f32;
            let profit = chest.profit();
            let rect = [17.0, pos, left - 5.0, 16.0];
            if self.selected == Some(id) {
                draw.fill(rect, SELECT);
            }
            self.hits.push((rect, Target::Chest(Some(id))));
            draw.text(&label, [21.0, pos + 4.0], TEXT, true);
            let profit_text = profit_label(profit);
            draw.text(
                &profit_text,
                [left + 9.0 - draw.text_width(&profit_text), pos + 4.0],
                profit_color(profit),
                true,
            );
        }
        let mut items = BTreeMap::<(&str, Option<&str>), (u64, Option<i64>)>::new();
        let search = self.search.to_ascii_lowercase();
        for (_, chest) in chests
            .iter()
            .filter(|(index, _)| self.selected.is_none_or(|selection| *index == selection))
        {
            for item in chest
                .loot
                .iter()
                .filter(|item| item.name.to_ascii_lowercase().contains(&search))
            {
                let entry = items
                    .entry((&item.name, item.id.as_deref()))
                    .or_insert((0, Some(0)));
                entry.0 = entry.0.saturating_add(u64::from(item.count));
                entry.1 = entry.1.zip(item.each).map(|(total, each)| {
                    total.saturating_add(each.saturating_mul(i64::from(item.count)))
                });
            }
        }
        let mut items: Vec<_> = items.into_iter().collect();
        items.sort_by(|a, b| {
            let ordering = match self.sort {
                0 => a.0.cmp(&b.0),
                1 => a.1.0.cmp(&b.1.0),
                2 => average(a.1).cmp(&average(b.1)),
                _ => a.1.1.cmp(&b.1.1),
            };
            if self.ascending {
                ordering
            } else {
                ordering.reverse()
            }
        });
        let col = [
            right + 5.0,
            right + width * 0.60,
            right + width * 0.71,
            right + width * 0.86,
        ];
        for (index, label) in ["Item", "Qty", "Each", "Total"].into_iter().enumerate() {
            self.button(
                draw,
                [
                    col[index],
                    list_y + 1.0,
                    if index == 0 {
                        44.0
                    } else {
                        (width * 0.13).max(17.0)
                    },
                    14.0,
                ],
                label,
                self.sort == index,
                Target::Sort(index),
            );
        }
        self.right = self.right.min(items.len().saturating_sub(visible));
        for (index, &((name, id), (count, total))) in
            items.iter().skip(self.right).take(visible).enumerate()
        {
            let line_y = list_y + 19.0 + index as f32 * 16.0;
            if index % 2 == 0 {
                draw.fill([right + 1.0, line_y - 2.0, width - 2.0, 15.0], 0xff19192c);
            }
            if let Some(stack) = id.and_then(|id| icon(host, market, id)) {
                draw.item_stack(&stack, [col[0], line_y - 2.0], 12.0);
            }
            draw.text(name, [col[0] + 15.0, line_y + 1.0], TEXT, true);
            draw.text(&count.to_string(), [col[1], line_y + 1.0], MUTED, true);
            draw.text(
                &value_label(average((count, total))),
                [col[2], line_y + 1.0],
                GOOD,
                true,
            );
            draw.text(&value_label(total), [col[3], line_y + 1.0], GOOD, true);
        }
        let profit = total_profit(
            chests
                .iter()
                .filter(|(index, _)| self.selected.is_none_or(|selected| *index == selected))
                .map(|(_, chest)| *chest),
        );
        draw.text(
            &format!("Profit {}", profit_label(profit)),
            [18.0, h - 22.0],
            profit_color(profit),
            true,
        );
    }
}

fn icon(host: &dyn ClientHost, market: &economy::Market, id: &str) -> Option<mod_api::ItemStack> {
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

fn inside([x, y, w, h]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

fn average((count, total): (u64, Option<i64>)) -> Option<i64> {
    total?.checked_div(i64::try_from(count).ok()?)
}

fn value_label(value: Option<i64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| drt::money(value, false))
}

fn profit_label(value: Option<i64>) -> String {
    value.map_or_else(|| "—".to_owned(), |value| drt::money(value, true))
}

fn profit_color(value: Option<i64>) -> u32 {
    match value {
        Some(n) if n < 0 => BAD,
        Some(_) => GOOD,
        None => MUTED,
    }
}

fn total_profit<'a>(mut chests: impl Iterator<Item = &'a drt::Chest>) -> Option<i64> {
    chests.try_fold(0i64, |total, chest| {
        Some(total.saturating_add(chest.profit()?))
    })
}

pub(super) fn chest_overlay(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    screen: &ScreenView<'_>,
    market: &economy::Market,
    settings: &drt::Settings,
) {
    if !settings.enabled || !settings.croesus && !settings.fancy {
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
    if settings.croesus && drt::croesus_page(&title) && host.screen_menu().is_some() {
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
    } else if settings.croesus && drt::offer_menu(&title) {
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
                offers.push((name, profit, opened));
            }
        }
        if offers.is_empty() {
            return;
        }
        let panel_width = 123.0;
        let panel_x = if x + w + panel_width + 4.0 <= draw.size()[0] {
            x + w + 4.0
        } else {
            (x - panel_width - 4.0).max(2.0)
        };
        frame(
            draw,
            [panel_x, y, panel_width, 20.0 + offers.len() as f32 * 13.0],
            BG,
        );
        draw.text("DRT Chest Profit", [panel_x + 5.0, y + 5.0], TEXT, true);
        let best = offers
            .iter()
            .filter(|(_, value, opened)| !opened && value.complete())
            .map(|(_, value, _)| value.value)
            .max_by(f64::total_cmp);
        for (i, (name, value, opened)) in offers.iter().enumerate() {
            let profit = value.complete().then_some(value.value.round() as i64);
            let label = profit_label(profit);
            let top = y + 17.0 + i as f32 * 13.0;
            if !opened && best == Some(value.value) && value.value > 0.0 {
                draw.fill([panel_x + 2.0, top - 1.0, panel_width - 4.0, 12.0], SELECT);
            }
            draw.text(
                name,
                [panel_x + 4.0, top],
                if *opened { MUTED } else { TEXT },
                true,
            );
            draw.text(
                &label,
                [panel_x + panel_width - draw.text_width(&label) - 4.0, top],
                profit_color(profit),
                true,
            );
        }
    } else if settings.fancy
        && let Some((tier, _, cost, _, _, loot)) = drt::preview(host, &title)
        && !loot.is_empty()
    {
        let screen_width = draw.size()[0];
        let side = x.max(screen_width - x - w);
        let panel_width = (side - 8.0).min(236.0);
        if panel_width < 90.0 {
            return;
        }
        let panel_x = if side == x {
            x - panel_width - 4.0
        } else {
            x + w + 4.0
        };
        let available = ((draw.size()[1] - y - 40.0) / 16.0).max(0.0) as usize;
        let rows = loot.len().min(available);
        frame(
            draw,
            [panel_x, y, panel_width, 37.0 + rows as f32 * 16.0],
            BG,
        );
        draw.text(
            &format!("{tier} Chest"),
            [panel_x + 6.0, y + 6.0],
            TEXT,
            true,
        );
        for (index, item) in loot.iter().take(rows).enumerate() {
            let top = y + 20.0 + index as f32 * 16.0;
            let value = drt::unit_value(market, item, settings)
                .map(|each| each.saturating_mul(i64::from(item.count)));
            let value = value_label(value);
            if let Some(stack) = item.id.as_deref().and_then(|id| icon(host, market, id)) {
                draw.item_stack(&stack, [panel_x + 4.0, top - 3.0], 12.0);
            }
            let name = if item.count > 1 {
                format!("{} ×{}", item.name, item.count)
            } else {
                item.name.clone()
            };
            let value_width = draw.text_width(&value);
            draw.text(
                &fit(draw, &name, panel_width - 26.0 - value_width),
                [panel_x + 19.0, top],
                TEXT,
                true,
            );
            draw.text(
                &value,
                [panel_x + panel_width - value_width - 5.0, top],
                GOOD,
                true,
            );
        }
        draw.text(
            &format!("Open Cost {}", value_label(cost)),
            [panel_x + 6.0, y + 21.0 + rows as f32 * 16.0],
            MUTED,
            true,
        );
    }
}

fn fit(draw: &dyn DrawContext, text: &str, width: f32) -> String {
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
