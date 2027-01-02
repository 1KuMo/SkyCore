//! Main DRT pages, adapted from Vyriv's DrtScreen 1.2.2 (MIT).
use super::*;
use style::Rect;

const ROW: f32 = 18.0;
const SHORT_PERIODS: [&str; 4] = ["7D", "30D", "90D", "All"];
const PERIOD_DAYS: [u64; 4] = [7, 30, 90, 0];
const RUN_SORTS: [&str; 4] = ["Newest", "Oldest", "Fastest", "Score"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OverviewMetric {
    CumulativeProfit,
    ProfitPerDay,
    RunsCompleted,
    RunTimes,
    ProfitPerRun,
}

impl OverviewMetric {
    const ALL: [Self; 5] = [
        Self::CumulativeProfit,
        Self::ProfitPerDay,
        Self::RunsCompleted,
        Self::RunTimes,
        Self::ProfitPerRun,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::CumulativeProfit => "Cumulative Profit",
            Self::ProfitPerDay => "Profit per Day",
            Self::RunsCompleted => "Runs Completed",
            Self::RunTimes => "Run Times",
            Self::ProfitPerRun => "Profit per Run",
        }
    }
}

#[derive(Clone, Copy)]
enum Setting {
    Switch(bool, Option<&'static str>),
    Button(&'static str, Option<Target>),
    Step(&'static str),
    Dropdown(&'static str, Option<&'static str>),
}

impl View {
    pub(super) fn draw_settings(
        &mut self,
        draw: &mut dyn DrawContext,
        settings: &drt::Settings,
        [x, y, w, h]: Rect,
    ) {
        let viewport = page_intro(draw, [x, y, w, h], "Settings");
        let [_, top, _, height] = viewport;
        if height <= 0.0 {
            return;
        }
        let row_h = ((height - 69.0) / 10.0).floor().clamp(18.0, 32.0);
        let total_h = row_h * 10.0 + 69.0;
        self.left = self.left.min((total_h - height).max(0.0) as usize);
        let col_w = ((w - 6.0 - if total_h > height { 6.0 } else { 0.0 }) / 2.0).floor();
        let first = top - self.left as f32;
        let start = self.hits.len();
        let clipping = draw.push_clip(viewport).is_ok();
        let mut left = first;
        let mut right = first;
        let visibility = if settings.hud_always {
            "Global"
        } else {
            "Default"
        };
        let price = if settings.bazaar_order {
            "Buy Order"
        } else {
            "Instant Sell"
        };
        for (title, rows) in [
            (
                "General",
                &[
                    (
                        "HUD Overlay",
                        Setting::Switch(settings.hud, Some("/drt/hud")),
                    ),
                    (
                        "Tracking Engine",
                        Setting::Switch(settings.tracking, Some("/drt/tracking")),
                    ),
                    (
                        "Fancy Menu",
                        Setting::Switch(settings.fancy, Some("/drt/fancy")),
                    ),
                    (
                        "Croesus Overlay",
                        Setting::Switch(settings.croesus, Some("/drt/croesus")),
                    ),
                    ("Chest Panel", Setting::Button("Edit Position", None)),
                    (
                        "HUD Display",
                        Setting::Dropdown(visibility, Some("/drt/hud_always")),
                    ),
                ][..],
            ),
            (
                "Loot & Pricing",
                &[
                    (
                        "Bazaar Pricing",
                        Setting::Dropdown(price, Some("/drt/bazaar_order")),
                    ),
                    (
                        "Include Essence",
                        Setting::Switch(settings.essence, Some("/drt/essence")),
                    ),
                ][..],
            ),
            (
                "Account & Privacy",
                &[
                    ("Statistics Sharing", Setting::Switch(false, None)),
                    (
                        "Historical Run Import",
                        Setting::Button("Import Records", None),
                    ),
                ][..],
            ),
        ] {
            left = self.settings_section(draw, [x, left, col_w, row_h], title, rows) + 6.0;
        }
        for (title, rows) in [
            (
                "Kuudra",
                &[
                    ("Faction", Setting::Dropdown("None", None)),
                    ("Essence Shards", Setting::Step("+0%")),
                    ("Kuudra Pet", Setting::Switch(false, None)),
                    ("Pet Level", Setting::Step("1")),
                    ("Forced Salvage", Setting::Switch(false, None)),
                    ("Cool Forged", Setting::Switch(false, None)),
                ][..],
            ),
            (
                "Themes",
                &[
                    ("Theme", Setting::Dropdown("Default", None)),
                    ("Themes Folder", Setting::Button("Open Themes Folder", None)),
                    ("Theme Discovery", Setting::Button("Reload Themes", None)),
                    ("Theme Editor", Setting::Button("Edit Theme", None)),
                ][..],
            ),
        ] {
            right =
                self.settings_section(draw, [x + col_w + 6.0, right, col_w, row_h], title, rows)
                    + 6.0;
        }
        scrollbar(draw, viewport, self.left, total_h as usize, height as usize);
        if clipping {
            let _ = draw.pop_clip();
        }
        self.clip_hits(start, viewport);
    }

    pub(super) fn clip_hits(&mut self, start: usize, rect: Rect) {
        let [x, y, w, h] = rect;
        for (hit, _) in &mut self.hits[start..] {
            let left = hit[0].max(x);
            let top = hit[1].max(y);
            let right = (hit[0] + hit[2]).min(x + w);
            let bottom = (hit[1] + hit[3]).min(y + h);
            *hit = [left, top, (right - left).max(0.0), (bottom - top).max(0.0)];
        }
    }

    fn settings_section(
        &mut self,
        draw: &mut dyn DrawContext,
        [x, y, w, rh]: Rect,
        title: &str,
        rows: &[(&str, Setting)],
    ) -> f32 {
        let height = 19.0 + rh * rows.len() as f32;
        style::panel(draw, [x, y, w, height], PANEL, BORDER);
        draw.text(&title.to_uppercase(), [x + 7.0, y + 7.0], ACCENT, true);
        for (index, &(label, setting)) in rows.iter().enumerate() {
            let ty = y + 17.0 + index as f32 * rh;
            let rect = [x + 7.0, ty, w - 14.0, rh];
            self.settings_row_base(draw, rect, label, index > 0);
            self.hover(rect, setting_description(label));
            let right = x + w - 13.0;
            let ch = (rh - 4.0).clamp(14.0, 20.0);
            let cy = ty + ((rh - ch) / 2.0).floor();
            match setting {
                Setting::Switch(on, path) => self.toggle(
                    draw,
                    [right - 30.0, ty + ((rh - 14.0) / 2.0).floor(), 30.0, 14.0],
                    on,
                    path,
                ),
                Setting::Button(label, action) => {
                    let cw = (draw.text_width(label) + 16.0).min((w * 0.48).max(22.0));
                    self.optional_button(draw, [right - cw, cy, cw, ch], label, false, action);
                }
                Setting::Step(value) => {
                    disabled(draw, [right - 69.0, cy, 17.0, ch], "-");
                    disabled(draw, [right - 51.0, cy, 33.0, ch], value);
                    disabled(draw, [right - 17.0, cy, 17.0, ch], "+");
                }
                Setting::Dropdown(value, path) => {
                    let cw = (draw.text_width(value) + 28.0)
                        .clamp(60.0, 110.0)
                        .min(w * 0.48);
                    self.optional_button(
                        draw,
                        [right - cw, cy, cw, ch],
                        &format!("{value}  ⌄"),
                        false,
                        path.map(Target::Toggle),
                    );
                }
            }
        }
        y + height
    }

    fn settings_row_base(
        &self,
        draw: &mut dyn DrawContext,
        rect: Rect,
        label: &str,
        separator: bool,
    ) {
        let [x, y, w, h] = rect;
        if inside(rect, self.mouse) {
            style::rounded(draw, rect, 4.0, 0xff1a1a2d);
        }
        if separator {
            draw.fill([x + 4.0, y, w - 8.0, 1.0], BORDER);
        }
        draw.text(
            &style::truncate(draw, label, (w * 0.53 - 5.0).max(8.0)),
            [x + 4.0, style::text_y(y, h)],
            TEXT,
            false,
        );
    }

    fn optional_button(
        &mut self,
        draw: &mut dyn DrawContext,
        rect: Rect,
        label: &str,
        selected: bool,
        action: Option<Target>,
    ) {
        if let Some(action) = action {
            self.button(draw, rect, label, selected, action);
        } else {
            disabled(draw, rect, label);
        }
    }

    fn toggle(
        &mut self,
        draw: &mut dyn DrawContext,
        rect: Rect,
        on: bool,
        path: Option<&'static str>,
    ) {
        let [x, y, w, h] = rect;
        style::rounded(draw, rect, 7.0, 0xff35385d);
        if on {
            style::rounded(draw, [x + 1.0, y + 1.0, w - 2.0, h - 2.0], 6.0, 0xff6268a8);
        }
        style::rounded(
            draw,
            [if on { x + w - 12.0 } else { x + 2.0 }, y + 2.0, 10.0, 10.0],
            5.0,
            if on { 0xffe6e8f2 } else { SECONDARY },
        );
        if let Some(path) = path {
            self.hits.push((rect, Target::Toggle(path)));
        }
    }

    pub(super) fn draw_overlay(
        &mut self,
        draw: &mut dyn DrawContext,
        settings: &drt::Settings,
        rect: Rect,
    ) {
        let viewport = page_intro(draw, rect, "Overlay");
        let [x, y, w, h] = viewport;
        if h <= 0.0 {
            return;
        }
        let start = self.hits.len();
        let clipping = draw.push_clip(viewport).is_ok();
        let inner = w - 14.0;
        let label_w = |label| draw.text_width(label) + 6.0;
        let move_w = draw.text_width("Move Overlay") + 16.0;
        let reset_w = draw
            .text_width("Confirm Reset")
            .max(draw.text_width("Reset"))
            + 16.0;
        let groups = [
            label_w("HUD Overlay") + 30.0,
            label_w("HUD Display") + 70.0,
            label_w("Scale") + 78.0,
            move_w + 4.0 + reset_w,
        ];
        let (toolbar_rows, positions) = toolbar(groups, inner);
        let toolbar_h = 4.0 + toolbar_rows as f32 * 26.0;
        let rh = ((h - toolbar_h - 6.0 - 19.0) / 6.0)
            .floor()
            .clamp(18.0, 36.0);
        let body_h = rh * 6.0 + 19.0;
        let lw = (w * 0.4).floor().clamp(200.0, 300.0).min(w * 0.53);
        style::panel(draw, [x, y, lw, body_h], PANEL, BORDER);
        draw.text("LAYOUT", [x + 7.0, y + 7.0], ACCENT, true);
        let preview = self.overlay_preview.unwrap_or(settings.preset);
        let ch = (rh - 4.0).clamp(14.0, 20.0);
        let bw = draw.text_width("Preview").max(draw.text_width("Active")) + 12.0;
        for (index, preset) in drt::Preset::ALL.into_iter().enumerate() {
            let (label, description) = preset.display();
            let row = y + 17.0 + index as f32 * rh;
            self.settings_row_base(draw, [x + 7.0, row, lw - 14.0, rh], label, index > 0);
            self.hover([x + 7.0, row, lw - 14.0, rh], description);
            let bx = x + lw - 13.0 - bw;
            let by = row + ((rh - ch) / 2.0).floor();
            self.button(
                draw,
                [bx, by, bw, ch],
                if preset == settings.preset {
                    "Active"
                } else {
                    "Preview"
                },
                preset == preview,
                Target::Preview(preset),
            );
            if preset == drt::Preset::Custom && lw >= 186.0 {
                disabled(draw, [bx - 61.0, by, 57.0, ch], "Edit Text");
            }
        }

        let px = x + lw + 6.0;
        let pw = w - lw - 6.0;
        style::panel(draw, [px, y, pw, body_h], PANEL, BORDER);
        let apply_w = draw.text_width("Apply") + 28.0;
        let cancel_w = draw.text_width("Cancel") + 20.0;
        let apply_x = px + pw - 7.0 - apply_w;
        let cancel_x = apply_x - 4.0 - cancel_w;
        let pending = preview != settings.preset;
        let (name, description) = preview.display();
        self.optional_button(
            draw,
            [apply_x, y + 5.0, apply_w, ch],
            "Apply",
            pending,
            pending.then_some(Target::ApplyPreset(preview)),
        );
        self.optional_button(
            draw,
            [cancel_x, y + 5.0, cancel_w, ch],
            "Cancel",
            false,
            pending.then_some(Target::CancelPreview),
        );
        draw.text(
            &style::truncate(
                draw,
                &format!("Preview - {name}"),
                (cancel_x - px - 13.0).max(5.0),
            ),
            [px + 7.0, style::text_y(y + 5.0, ch)],
            ACCENT,
            true,
        );
        draw.text(
            &style::truncate(draw, description, pw - 14.0),
            [px + 7.0, y + ch + 9.0],
            SECONDARY,
            false,
        );
        let area = [px + 7.0, y + ch + 23.0, pw - 14.0, body_h - ch - 30.0];
        if area[3] > 16.0 {
            style::panel(draw, area, 0xff10101f, 0xff3f426d);
            drt::preview_hud(draw, area, preview, settings.pos[2]);
        }

        let toolbar_y = y + body_h + 6.0;
        style::panel(draw, [x, toolbar_y, w, toolbar_h], PANEL, BORDER);
        for (i, (row, left)) in positions.into_iter().enumerate() {
            let gx = x + 7.0 + left;
            let row_y = toolbar_y + 2.0 + row as f32 * 26.0;
            let ty = style::text_y(row_y, 26.0);
            let cy = row_y + ((26.0 - ch) / 2.0).floor();
            match i {
                0 => {
                    draw.text("HUD Overlay", [gx, ty], TEXT, false);
                    self.toggle(
                        draw,
                        [gx + groups[0] - 30.0, row_y + 6.0, 30.0, 14.0],
                        settings.hud,
                        Some("/drt/hud"),
                    );
                }
                1 => {
                    draw.text("HUD Display", [gx, ty], TEXT, false);
                    self.button(
                        draw,
                        [gx + groups[1] - 70.0, cy, 70.0, ch],
                        if settings.hud_always {
                            "Global  ⌄"
                        } else {
                            "Default  ⌄"
                        },
                        false,
                        Target::Toggle("/drt/hud_always"),
                    );
                }
                2 => {
                    draw.text("Scale", [gx, ty], TEXT, false);
                    let sx = gx + groups[2] - 78.0;
                    self.button(draw, [sx, cy, 19.0, ch], "-", false, Target::Scale(-0.1));
                    style::panel(draw, [sx + 19.0, cy, 40.0, ch], ALT, BORDER);
                    style::center(
                        draw,
                        [sx + 19.0, cy, 40.0, ch],
                        &format!("{:.0}%", settings.pos[2] * 100.0),
                        TEXT,
                    );
                    self.button(
                        draw,
                        [sx + 59.0, cy, 19.0, ch],
                        "+",
                        false,
                        Target::Scale(0.1),
                    );
                }
                _ => {
                    self.button(
                        draw,
                        [gx, cy, move_w, ch],
                        "Move Overlay",
                        false,
                        Target::Move,
                    );
                    let armed = self.reset_armed.is_some_and(|until| Instant::now() < until);
                    self.button(
                        draw,
                        [gx + move_w + 4.0, cy, reset_w, ch],
                        if armed { "Confirm Reset" } else { "Reset" },
                        armed,
                        Target::ResetPosition,
                    );
                }
            }
        }
        if clipping {
            let _ = draw.pop_clip();
        }
        self.clip_hits(start, viewport);
    }

    pub(super) fn draw_overview(
        &mut self,
        draw: &mut dyn DrawContext,
        history: &drt::History,
        [x, y, w, h]: Rect,
    ) {
        let available_floors: Vec<_> = drt::FLOORS
            .into_iter()
            .filter(|floor| {
                history.runs.iter().any(|run| run.floor == *floor)
                    || history
                        .chests
                        .iter()
                        .any(|chest| chest.floor.as_deref() == Some(*floor))
            })
            .collect();
        self.overview_floor = self
            .overview_floor
            .filter(|floor| available_floors.contains(floor));
        let scope = self.overview_floor.unwrap_or("All floors");
        let next_floor = match self.overview_floor {
            Some(floor) => available_floors
                .iter()
                .copied()
                .skip_while(|entry| *entry != floor)
                .nth(1),
            None => available_floors.first().copied(),
        };
        let runs: Vec<_> = history
            .runs
            .iter()
            .filter(|run| self.overview_floor.is_none_or(|floor| run.floor == floor))
            .collect();
        let chests: Vec<_> = history
            .chests
            .iter()
            .filter(|chest| {
                self.overview_floor
                    .is_none_or(|floor| chest.floor.as_deref() == Some(floor))
            })
            .collect();
        let times: Vec<_> = runs
            .iter()
            .map(|run| run.millis)
            .filter(|time| *time > 0)
            .collect();
        let mut floors = BTreeMap::<&str, (usize, i64)>::new();
        for run in &runs {
            floors.entry(&run.floor).or_default().0 += 1;
        }
        let mut linked = BTreeMap::<u64, i64>::new();
        let run_floors: BTreeMap<_, _> = runs
            .iter()
            .map(|run| (run.id, run.floor.as_str()))
            .collect();
        for chest in &chests {
            if let Some(profit) = chest.profit() {
                if let Some(floor) = chest.floor.as_deref() {
                    let value = &mut floors.entry(floor).or_default().1;
                    *value = value.saturating_add(profit);
                }
                if let Some(run) = chest.run
                    && run_floors.get(&run).is_some_and(|floor| {
                        chest
                            .floor
                            .as_deref()
                            .is_none_or(|chest_floor| chest_floor == *floor)
                    })
                {
                    let value = linked.entry(run).or_default();
                    *value = value.saturating_add(profit);
                }
            }
        }
        let total = chests
            .iter()
            .filter_map(|chest| chest.profit())
            .fold(0i64, i64::saturating_add);
        let average_profit = linked
            .values()
            .copied()
            .fold(0i64, i64::saturating_add)
            .checked_div(linked.len() as i64);
        let average_time = times
            .iter()
            .copied()
            .fold(0u64, u64::saturating_add)
            .checked_div(times.len() as u64);
        let quickest = times.iter().min().copied();
        let slowest = times.iter().max().copied();
        let best_floor = floors
            .iter()
            .filter(|(floor, _)| {
                chests.iter().any(|chest| {
                    chest.floor.as_deref() == Some(**floor) && chest.profit().is_some()
                })
            })
            .max_by_key(|(_, (_, profit))| *profit)
            .map_or_else(
                || "Unknown".to_owned(),
                |(floor, (_, profit))| format!("{floor}  {}", style::coins(*profit, true)),
            );
        draw.text("Overview", [x, y + 2.0], TEXT, true);
        style::right(draw, x + w, y + 2.0, scope, ACCENT);
        let card_w = ((w - 10.0) / 3.0).floor();
        for (index, (label, value, color)) in [
            ("Total Runs", runs.len().to_string(), TEXT),
            (
                "Total Profit",
                style::coins(total, true),
                profit_color(Some(total)),
            ),
            (
                "Average Profit / Run",
                average_profit
                    .map_or_else(|| "Unknown".to_owned(), |profit| style::coins(profit, true)),
                profit_color(average_profit),
            ),
            ("Average Run Time", optional_time(average_time), 0xff8fb9ff),
            ("Best Run Time", optional_time(quickest), GOOD),
            (
                "Most Profitable Floor",
                best_floor,
                profit_color(floors.values().map(|(_, profit)| *profit).max()),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            metric(
                draw,
                [
                    x + (index % 3) as f32 * (card_w + 5.0),
                    y + 15.0 + (index / 3) as f32 * 35.0,
                    card_w,
                    30.0,
                ],
                label,
                &value,
                color,
            );
        }
        let graph_y = y + 86.0;
        let available = h - 92.0;
        let graph_h = (available - 88.0).min((available * 0.62).round()).max(60.0);
        let graph_h = if graph_h + (available - graph_h).max(36.0) > available {
            (available - 36.0).max(60.0)
        } else {
            graph_h
        };
        let graph = [x, graph_y, w, graph_h];
        self.overview_controls(draw, graph, scope, next_floor);
        let days = PERIOD_DAYS[self.period];
        let cutoff = if days == 0 {
            0
        } else {
            economy::now_ms().saturating_sub(days * 86_400_000)
        };
        let points = overview_points(self.metric, &runs, &chests, &linked, cutoff);
        if points.is_empty() {
            style::center(
                draw,
                graph,
                if self.metric == OverviewMetric::ProfitPerRun {
                    "No reliably linked run profits in this range"
                } else {
                    "No recorded data in this range"
                },
                MUTED,
            );
        } else {
            chart(draw, graph, &points, self.metric);
        }
        let ay = graph_y + graph_h + 6.0;
        let ah = (h + y - ay).max(36.0);
        let aw = ((w - 12.0) / 3.0).floor();
        let rows = ((ah - 23.0) / 13.0).max(0.0) as usize;
        for (index, title) in ["Recent runs", "Recent chest profits", "Floor performance"]
            .into_iter()
            .enumerate()
        {
            section(draw, [x + index as f32 * (aw + 6.0), ay, aw, ah], title);
        }
        if runs.is_empty() {
            draw.text(
                &style::truncate(draw, "No completed runs recorded", aw - 14.0),
                [x + 7.0, ay + 20.0],
                MUTED,
                false,
            );
        }
        for (i, run) in runs.iter().rev().take(rows).enumerate() {
            activity(
                draw,
                x,
                ay + 20.0 + i as f32 * 13.0,
                aw,
                &format!("{}  {}", run.floor, grade(run)),
                &optional_time((run.millis > 0).then_some(run.millis)),
                0xff8fb9ff,
            );
        }
        let chest_x = x + aw + 6.0;
        if chests.is_empty() {
            draw.text(
                &style::truncate(draw, "No chest history recorded", aw - 14.0),
                [chest_x + 7.0, ay + 20.0],
                MUTED,
                false,
            );
        }
        for (i, chest) in chests.iter().rev().take(rows).enumerate() {
            let profit = chest.profit();
            activity(
                draw,
                chest_x,
                ay + 20.0 + i as f32 * 13.0,
                aw,
                &format!("{}  {}", chest.floor.as_deref().unwrap_or("?"), chest.tier),
                &profit_label(profit),
                profit_color(profit),
            );
        }
        let floor_x = chest_x + aw + 6.0;
        let timing = format!(
            "Best {}  Worst {}",
            optional_time(quickest),
            optional_time(slowest)
        );
        draw.text(
            &style::truncate(draw, &timing, aw - 12.0),
            [floor_x + 6.0, ay + 20.0],
            MUTED,
            false,
        );
        if floors.is_empty() && rows > 1 {
            draw.text(
                &style::truncate(draw, "No floor statistics recorded", aw - 14.0),
                [floor_x + 7.0, ay + 33.0],
                MUTED,
                false,
            );
        }
        for (i, (floor, (runs, profit))) in floors.iter().take(rows.saturating_sub(1)).enumerate() {
            activity(
                draw,
                floor_x,
                ay + 33.0 + i as f32 * 13.0,
                aw,
                &format!("{floor}  {runs} runs"),
                &style::coins(*profit, true),
                profit_color(Some(*profit)),
            );
        }
    }

    fn overview_controls(
        &mut self,
        draw: &mut dyn DrawContext,
        rect: Rect,
        floor: &str,
        next_floor: Option<&'static str>,
    ) {
        let [x, y, w, _] = rect;
        style::panel(draw, rect, PANEL, BORDER);
        let y = y + 6.0;
        let ty = style::text_y(y, 17.0);
        let metric_x = x + 13.0 + draw.text_width("Metric");
        let metric_w = (draw.text_width(self.metric.label()) + 20.0).max(80.0);
        let floor_w = (draw.text_width(floor) + 14.0).max(46.0);
        let floor_x = x + w - floor_w - 7.0;
        let floor_label_x = floor_x - draw.text_width("Floor") - 5.0;
        let period_x = metric_x + metric_w + 11.0;
        let mut px = period_x + draw.text_width("Period") + 5.0;
        let periods_w = SHORT_PERIODS
            .iter()
            .map(|label| draw.text_width(label) + 10.0)
            .sum::<f32>()
            + 9.0;
        let inline_periods = px + periods_w <= floor_label_x - 3.0;
        let compact_period_w = draw.text_width("90D") + 19.0;
        let metric_right = if inline_periods {
            metric_x + metric_w
        } else {
            floor_label_x - compact_period_w - 11.0
        };
        let metric_rect = [
            metric_x,
            y,
            metric_w.min((metric_right - metric_x).max(26.0)),
            17.0,
        ];
        draw.text("Metric", [x + 8.0, ty], MUTED, false);
        self.overview_dropdown(draw, metric_rect, self.metric.label(), OverviewMenu::Metric);
        if inline_periods {
            draw.text("Period", [period_x, ty], MUTED, false);
            for (index, label) in SHORT_PERIODS.into_iter().enumerate() {
                let width = draw.text_width(label) + 10.0;
                self.button(
                    draw,
                    [px, y, width, 17.0],
                    label,
                    self.period == index,
                    Target::Period(index),
                );
                px += width + 3.0;
            }
        } else {
            let period_rect = [
                floor_label_x - compact_period_w - 5.0,
                y,
                compact_period_w,
                17.0,
            ];
            self.overview_dropdown(
                draw,
                period_rect,
                SHORT_PERIODS[self.period],
                OverviewMenu::Period,
            );
        }
        draw.text("Floor", [floor_label_x, ty], MUTED, false);
        self.button(
            draw,
            [floor_x, y, floor_w, 17.0],
            floor,
            true,
            Target::OverviewFloor(next_floor),
        );
    }

    fn overview_dropdown(
        &mut self,
        draw: &mut dyn DrawContext,
        [x, y, w, h]: Rect,
        label: &str,
        menu: OverviewMenu,
    ) {
        self.button(draw, [x, y, w, h], "", true, Target::OpenOverviewMenu(menu));
        draw.text(
            &style::truncate(draw, label, w - 19.0),
            [x + 6.0, style::text_y(y, h)],
            TEXT,
            false,
        );
        draw.text("⌄", [x + w - 11.0, style::text_y(y, h)], ACCENT, false);
        if self.overview_menu == Some(menu) {
            self.overview_anchor = Some([x, y, w, h]);
        }
    }

    pub(super) fn draw_overview_menu(&mut self, draw: &mut dyn DrawContext, [x, y, w, h]: Rect) {
        let (Some(menu), Some(anchor)) = (self.overview_menu, self.overview_anchor) else {
            return;
        };
        self.tooltip = None;
        let options: Vec<_> = match menu {
            OverviewMenu::Metric => OverviewMetric::ALL
                .into_iter()
                .map(|metric| {
                    (
                        metric.label(),
                        self.metric == metric,
                        Target::Metric(metric),
                    )
                })
                .collect(),
            OverviewMenu::Period => SHORT_PERIODS
                .into_iter()
                .enumerate()
                .map(|(i, label)| (label, self.period == i, Target::Period(i)))
                .collect(),
        };
        let width = options
            .iter()
            .map(|(label, _, _)| draw.text_width(label) + 16.0)
            .fold(anchor[2], f32::max)
            .min((w - 8.0).max(1.0));
        let height = (options.len() as f32 * ROW) + 4.0;
        let left = anchor[0].clamp(x + 4.0, (x + w - width - 4.0).max(x + 4.0));
        let below = anchor[1] + anchor[3] + 2.0;
        let top = if below + height > y + h - 4.0 {
            anchor[1] - height - 2.0
        } else {
            below
        };
        let top = top.clamp(y + 4.0, (y + h - height - 4.0).max(y + 4.0));
        style::panel(draw, [left, top, width, height], 0xff17172b, 0xff6268a8);
        for (index, (label, selected, target)) in options.into_iter().enumerate() {
            let rect = [left + 2.0, top + 2.0 + index as f32 * ROW, width - 4.0, ROW];
            let hovered = inside(rect, self.mouse);
            if selected || hovered {
                style::rounded(draw, rect, 2.0, if selected { SELECT } else { 0xff292a50 });
            }
            draw.text(
                &style::truncate(draw, label, width - 16.0),
                [left + 8.0, style::text_y(rect[1], ROW)],
                if selected || hovered { TEXT } else { SECONDARY },
                false,
            );
            self.hits.push((rect, target));
        }
    }

    pub(super) fn draw_runs(
        &mut self,
        draw: &mut dyn DrawContext,
        history: &drt::History,
        [x, y, w, h]: Rect,
    ) {
        draw.text("Runs", [x, style::text_y(y, 22.0)], TEXT, true);
        let search_w = (w / 5.0).floor().clamp(92.0, 150.0);
        let search_x = x + w - search_w;
        let search = self.run_search.clone();
        self.input(
            draw,
            [search_x, y + 2.0, search_w, ROW],
            &search,
            "Search runs...",
        );
        self.button(
            draw,
            [search_x - 83.0, y + 2.0, 78.0, ROW],
            RUN_SORTS[self.run_sort],
            false,
            Target::RunSort,
        );

        let mut tx = x;
        let mut ty = y + 23.0;
        for floor in std::iter::once(None).chain(
            drt::FLOORS
                .into_iter()
                .filter(|floor| history.runs.iter().any(|run| run.floor == *floor))
                .map(Some),
        ) {
            let label = floor.unwrap_or("All");
            let width = draw.text_width(label) + 12.0;
            if tx + width > x + w {
                tx = x;
                ty += 20.0;
            }
            self.button(
                draw,
                [tx, ty, width, ROW],
                label,
                self.floor == floor,
                Target::Floor(floor),
            );
            tx += width + 3.0;
        }
        let search = search.to_ascii_lowercase();
        let mut runs: Vec<_> = history
            .runs
            .iter()
            .enumerate()
            .rev()
            .filter(|(i, run)| {
                self.floor.is_none_or(|floor| run.floor == floor)
                    && (search.is_empty()
                        || format!(
                            "{} #{} {} {}",
                            run.floor,
                            i + 1,
                            grade(run),
                            drt::time(run.millis)
                        )
                        .to_ascii_lowercase()
                        .contains(&search))
            })
            .collect();
        match self.run_sort {
            1 => runs.reverse(),
            2 => runs.sort_by_key(|(_, run)| {
                if run.millis == 0 {
                    u64::MAX
                } else {
                    run.millis
                }
            }),
            3 => runs.sort_by_key(|(_, run)| std::cmp::Reverse(run.score)),
            _ => {}
        }
        let y_metrics = ty + 22.0;
        let timed = runs
            .iter()
            .map(|(_, run)| run.millis)
            .filter(|&value| value > 0);
        let avg = timed
            .clone()
            .fold(0u64, u64::saturating_add)
            .checked_div(timed.clone().count() as u64);
        let min = timed.min();
        let graded = runs.iter().filter(|(_, run)| run.score.is_some()).count();
        let s_plus = runs
            .iter()
            .filter(|(_, run)| run.score.is_some_and(|score| score >= 300))
            .count();
        let col_w = ((w - 12.0) / 4.0).floor();
        for (i, (label, value, color)) in [
            ("Recorded", runs.len().to_string(), TEXT),
            ("Average time", optional_time(avg), TEXT),
            (
                "Fastest",
                optional_time(min),
                if min.is_some() { GOOD } else { TEXT },
            ),
            (
                "S+ rate",
                if graded == 0 {
                    "Unknown".to_owned()
                } else {
                    format!("{s_plus} ({:.1}%)", s_plus as f64 * 100.0 / graded as f64)
                },
                ACCENT,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let left = x + i as f32 * (col_w + 4.0);
            metric(
                draw,
                [
                    left,
                    y_metrics,
                    if i == 3 { x + w - left } else { col_w },
                    30.0,
                ],
                label,
                &value,
                color,
            );
        }
        let top = y_metrics + 35.0;
        let height = (y + h - top).max(80.0);
        let list_w = (w * 0.38).floor().clamp(220.0, 330.0).min(w * 0.60);
        let detail = [x + list_w + 7.0, top, w - list_w - 7.0, height];
        style::panel(draw, detail, PANEL, BORDER);
        style::panel(draw, [x, top, list_w, height], PANEL, BORDER);
        draw.text(
            &format!("Runs ({})", runs.len()),
            [x + 8.0, style::text_y(top, 20.0)],
            MUTED,
            false,
        );
        draw.fill([x + 1.0, top + 20.0, list_w - 2.0, 1.0], BORDER);
        let body = [x + 1.0, top + 21.0, list_w - 2.0, height - 22.0];
        if runs.is_empty() {
            let text = if search.is_empty() {
                "No recorded completions"
            } else {
                "No matching runs"
            };
            style::center(draw, [x + 1.0, top + 37.0, list_w - 2.0, 7.0], text, MUTED);
            draw.text(
                "Select a recorded run",
                [detail[0] + 12.0, top + 12.0],
                MUTED,
                false,
            );
            return;
        }
        let picked = runs
            .iter()
            .find(|(_, run)| Some(run.id) == self.selected_run)
            .unwrap_or(&runs[0]);
        let visible = (body[3] / 30.0).floor().max(0.0) as usize;
        self.left = self.left.min(runs.len().saturating_sub(visible));
        let clipping = draw.push_clip(body).is_ok();
        for (row, &(index, run)) in runs.iter().skip(self.left).take(visible).enumerate() {
            let row_y = body[1] + row as f32 * 30.0;
            let rect = [x + 3.0, row_y + 2.0, list_w - 7.0, 26.0];
            if picked.1.id == run.id || inside(rect, self.mouse) {
                style::panel(
                    draw,
                    rect,
                    if picked.1.id == run.id {
                        0xff202542
                    } else {
                        0xff1a1a2d
                    },
                    if picked.1.id == run.id {
                        0xff6268a8
                    } else {
                        0xff51557e
                    },
                );
            }
            let duration = optional_time((run.millis > 0).then_some(run.millis));
            let right = x + list_w - 9.0;
            let grade_x = right - draw.text_width(&duration) - 10.0;
            let label = format!("{} #{}", run.floor, index + 1);
            draw.text(
                &style::truncate(
                    draw,
                    &label,
                    grade_x - draw.text_width(grade(run)) - x - 14.0,
                ),
                [x + 9.0, row_y + 5.0],
                style::floor_color(&run.floor),
                true,
            );
            style::right(draw, grade_x, row_y + 5.0, grade(run), ACCENT);
            style::right(
                draw,
                right,
                row_y + 5.0,
                &duration,
                if run.millis > 0 { 0xff8fb9ff } else { TEXT },
            );
            let score = run
                .score
                .map_or_else(|| "Score: —".to_owned(), |score| format!("Score: {score}"));
            draw.text(&score, [x + 9.0, row_y + 17.0], MUTED, false);
            self.hits.push((rect, Target::Run(run.id)));
        }
        scrollbar(draw, body, self.left, runs.len(), visible);
        if clipping {
            let _ = draw.pop_clip();
        }
        self.run_details(draw, history, picked, detail);
    }

    fn run_details(
        &mut self,
        draw: &mut dyn DrawContext,
        history: &drt::History,
        &(index, run): &(usize, &drt::Run),
        [x, y, w, h]: Rect,
    ) {
        let title = format!(
            "{} #{}   {}    {}",
            run.floor,
            index + 1,
            grade(run),
            run.score
                .map_or_else(String::new, |score| format!("(Score: {score})"))
        );
        draw.text(
            &style::truncate(draw, &title, w - 20.0),
            [x + 10.0, y + 8.0],
            style::floor_color(&run.floor),
            true,
        );
        let duration = optional_time((run.millis > 0).then_some(run.millis));
        draw.text(
            &format!("Time: {duration}"),
            [x + 10.0, y + 25.0],
            SECONDARY,
            false,
        );
        draw.fill([x + 10.0, y + 38.0, w - 20.0, 1.0], BORDER);
        if let Some((index, chest)) = history
            .chests
            .iter()
            .enumerate()
            .find(|(_, chest)| chest.run == Some(run.id))
        {
            let label = format!("Opened: {} Chest", chest.tier);
            draw.text(
                &style::truncate(draw, &label, w - 20.0),
                [x + 10.0, y + 47.0],
                chest_style(&chest.tier).1,
                false,
            );
            self.button(
                draw,
                [x + w - 92.0, y + 57.0, 82.0, ROW],
                "View Loot",
                false,
                Target::RunLoot(index),
            );
        } else {
            draw.text(
                &style::truncate(draw, "No chest linked to this run", w - 20.0),
                [x + 10.0, y + 47.0],
                MUTED,
                false,
            );
        }
        if h >= 110.0 {
            let activity = [x + 10.0, y + 85.0, w - 20.0, h - 95.0];
            section(draw, activity, "Party");
            draw.text(
                "No party data recorded",
                [x + 17.0, y + 107.0],
                MUTED,
                false,
            );
        }
    }

    fn input(&mut self, draw: &mut dyn DrawContext, rect: Rect, text: &str, placeholder: &str) {
        let [x, y, w, h] = rect;
        let border = if self.typing {
            0xff6268a8
        } else if inside(rect, self.mouse) {
            0xff51557e
        } else {
            0xff3f426d
        };
        style::panel(draw, rect, 0xff10101f, border);
        let empty = text.trim().is_empty();
        let shown = style::truncate(draw, if empty { placeholder } else { text }, w - 14.0);
        draw.text(
            &shown,
            [x + 7.0, style::text_y(y, h)],
            if empty { 0xff747e99 } else { 0xffe6e8f2 },
            false,
        );
        if self.typing && economy::now_ms() / 500 % 2 == 0 {
            let caret = x + 7.0 + if empty { 0.0 } else { draw.text_width(&shown) };
            draw.fill([caret, y + 4.0, 1.0, h - 8.0], ACCENT);
        }
        self.hits.push((rect, Target::Search));
    }

    fn loot_tabs(&mut self, draw: &mut dyn DrawContext, window: Window, history: &drt::History) {
        let [x, y, w, _] = window.content;
        let all: Vec<_> = std::iter::once(None)
            .chain(
                drt::FLOORS
                    .into_iter()
                    .filter(|floor| {
                        history
                            .chests
                            .iter()
                            .any(|chest| chest.floor.as_deref() == Some(*floor))
                    })
                    .map(Some),
            )
            .collect();
        let add_w = draw.text_width("+") + 10.0;
        let search_w = (window.rect[2] / 6.0).floor().clamp(86.0, 132.0);
        let search_x = x + w - search_w - add_w - 6.0;
        let right = search_x - 6.0;
        let arrow_w = draw.text_width(">").max(draw.text_width("<")) + 10.0;
        let overflow = all
            .iter()
            .map(|floor| draw.text_width(floor.unwrap_or("All")) + 12.0)
            .sum::<f32>()
            - 2.0
            > right - x;
        self.floor_offset = if overflow {
            self.floor_offset.min(all.len() - 1)
        } else {
            0
        };
        let mut tx = x;
        if self.floor_offset > 0 {
            self.button(
                draw,
                [tx, y, arrow_w, ROW],
                "<",
                false,
                Target::FloorOffset(-1),
            );
            tx += arrow_w + 2.0;
        }
        for (index, &floor) in all.iter().enumerate().skip(self.floor_offset) {
            let label = floor.unwrap_or("All");
            let width = draw.text_width(label) + 10.0;
            let reserve = if overflow && index + 1 < all.len() {
                arrow_w + 2.0
            } else {
                0.0
            };
            if tx + width + reserve > right {
                if overflow {
                    self.button(
                        draw,
                        [right - arrow_w, y, arrow_w, ROW],
                        ">",
                        false,
                        Target::FloorOffset(1),
                    );
                }
                break;
            }
            self.button(
                draw,
                [tx, y, width, ROW],
                label,
                self.floor == floor,
                Target::Floor(floor),
            );
            tx += width + 2.0;
        }
        let search = self.search.clone();
        self.input(
            draw,
            [search_x, y, search_w, ROW],
            &search,
            "Search loot...",
        );
        disabled(draw, [x + w - add_w, y, add_w, ROW], "+");
    }

    pub(super) fn draw_loot(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        market: &economy::Market,
        history: &drt::History,
        window: Window,
    ) {
        self.loot_tabs(draw, window, history);
        let layout = window.loot();
        let search = self.search.to_ascii_lowercase();
        let indices: Vec<_> = history
            .chests
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, chest)| {
                self.floor
                    .is_none_or(|floor| chest.floor.as_deref() == Some(floor))
                    && (search.is_empty()
                        || chest
                            .loot
                            .iter()
                            .any(|item| item.name.to_ascii_lowercase().contains(&search)))
            })
            .collect();
        if self
            .selected
            .is_some_and(|id| !indices.iter().any(|(index, _)| id == *index))
        {
            self.selected = None;
        }
        let mut entries = indices
            .iter()
            .filter(|(index, _)| self.selected.is_none_or(|selected| *index == selected));
        let (cost, value, profit) = entries
            .try_fold((0i64, 0i64, 0i64), |(cost, value, profit), (_, chest)| {
                let total_cost = chest.cost?.saturating_add(chest.fees?);
                let net = chest.profit()?;
                Some((
                    cost.saturating_add(total_cost),
                    value.saturating_add(total_cost.saturating_add(net)),
                    profit.saturating_add(net),
                ))
            })
            .map(|(cost, value, profit)| (Some(cost), Some(value), Some(profit)))
            .unwrap_or((None, None, None));
        let roi = cost.zip(profit).filter(|(cost, _)| *cost > 0).map_or_else(
            || "N/A".into(),
            |(cost, profit)| format!("{:+.1}%", profit as f64 * 100.0 / cost as f64),
        );
        let [hx, hy, hw, hh] = layout.header;
        style::panel(draw, layout.header, ALT, BORDER);
        let col_w = (hw / 4.0).floor();
        for (index, (label, text, color)) in [
            ("Total Cost", value_label(cost), 0xffffcc00),
            ("Total Value", value_label(value), GOOD),
            (
                "Total Profit",
                profit.map_or_else(
                    || "Incomplete".to_owned(),
                    |profit| style::coins(profit, true),
                ),
                profit_color(profit),
            ),
            ("ROI", roi, profit_color(profit)),
        ]
        .into_iter()
        .enumerate()
        {
            let left = hx + index as f32 * col_w;
            if index > 0 {
                draw.fill([left, hy + 6.0, 1.0, hh - 12.0], BORDER);
            }
            style::center(draw, [left, hy + 5.0, col_w, 7.0], label, MUTED);
            style::center(draw, [left, hy + 17.0, col_w, 7.0], &text, color);
        }
        self.loot_list(host, draw, layout.list, &indices);

        let mut items = BTreeMap::<(&str, Option<&str>), (u64, Option<i64>)>::new();
        for &(index, chest) in &indices {
            if self.selected.is_some_and(|id| index != id) {
                continue;
            }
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
        self.loot_table(host, draw, market, layout.table, items);
        self.loot_footer(draw, layout.footer);
    }

    fn loot_list(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        rect: Rect,
        entries: &[(usize, &drt::Chest)],
    ) {
        let [x, y, w, h] = rect;
        let floor = self.floor.unwrap_or("All");
        let heading = if self.search.trim().is_empty() {
            format!("{floor} Runs ({})", entries.len())
        } else {
            format!("Matching Runs ({})", entries.len())
        };
        table_panel(draw, rect, &heading);
        let top = y + ROW + 1.0;
        let viewport = [x + 1.0, top, w - 2.0, h - ROW - 2.0];
        self.left_rect = viewport;
        let visible = (viewport[3] / ROW).max(0.0).floor() as usize;
        let total = entries.len() + 1;
        self.left = self.left.min(total.saturating_sub(visible));
        let clipping = draw.push_clip(viewport).is_ok();
        for row in self.left..total.min(self.left + visible) {
            let row_y = top + (row - self.left) as f32 * ROW;
            let entry = row.checked_sub(1).map(|index| entries[index]);
            let selected = entry.map(|(index, _)| index) == self.selected;
            let row_rect = [x + 1.0, row_y, w - 2.0, ROW];
            list_row(draw, row_rect, selected, inside(row_rect, self.mouse));
            let ty = style::text_y(row_y, ROW);
            if let Some((index, chest)) = entry {
                let mut tx = x + 9.0;
                let (material, chest_color) = chest_style(&chest.tier);
                if let Ok(id) = mod_api::Identifier::parse(material)
                    && let Some(key) = host.item_key(&id)
                    && draw.item(key, [x + 5.0, row_y + 1.0], 16.0)
                {
                    tx = x + 24.0;
                }
                let profit = chest.profit();
                let value = profit_label(profit);
                let right = x + w - 9.0;
                style::right(draw, right, ty, &value, profit_color(profit));
                let label = format!("#{} {} Chest", index + 1, chest.tier);
                self.loot_copy.push((
                    row_rect,
                    label.clone(),
                    format!(
                        "[DRT] {} {} Chest | Open Cost: {} | Profit: {}",
                        chest.floor.as_deref().unwrap_or("?"),
                        chest.tier,
                        value_label(chest.cost),
                        value
                    ),
                ));
                draw.text(
                    &style::truncate(draw, &label, right - draw.text_width(&value) - 5.0 - tx),
                    [tx, ty],
                    if selected { TEXT } else { chest_color },
                    false,
                );
            } else {
                let label = if self.search.is_empty() {
                    "All Chests"
                } else if entries.is_empty() {
                    "No matching chests"
                } else {
                    "All Matches"
                };
                draw.text(
                    label,
                    [x + 9.0, ty],
                    if selected { TEXT } else { SECONDARY },
                    false,
                );
            }
            self.hits
                .push((row_rect, Target::Chest(entry.map(|(id, _)| id))));
        }
        scrollbar(draw, viewport, self.left, total, visible);
        if clipping {
            let _ = draw.pop_clip();
        }
    }

    fn loot_table(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        market: &economy::Market,
        rect: Rect,
        items: BTreeMap<(&str, Option<&str>), (u64, Option<i64>)>,
    ) {
        let [x, y, w, h] = rect;
        let heading = if self.selected.is_some() {
            "Loot".to_owned()
        } else {
            format!("All Loot ({} items)", items.len())
        };
        table_panel(draw, rect, &heading);
        let header_y = y + ROW + 1.0;
        let top = header_y + ROW;
        let viewport = [x + 1.0, top, w - 2.0, h - ROW * 2.0 - 2.0];
        let show_each = w >= 300.0;
        let total_x = x + w - 10.0;
        let each_x = x + w - 86.0;
        let qty_x = x + w - if show_each { 148.0 } else { 80.0 };
        let label_x = x + 8.0;
        let headers = [
            (label_x, (qty_x - label_x - 52.0).max(22.0), "Item"),
            (qty_x, 42.0, "Qty"),
            (each_x, 50.0, "Each"),
            (total_x, 62.0, "Total"),
        ];
        for (index, (hx, hw, label)) in headers.into_iter().enumerate() {
            if index == 2 && !show_each {
                continue;
            }
            let active = self.sort == index;
            let display = if active {
                format!("{label} {}", if self.ascending { "▲" } else { "▼" })
            } else {
                label.to_owned()
            };
            let hit = [if index == 0 { hx } else { hx - hw }, header_y, hw, ROW];
            let color = if active {
                ACCENT
            } else if inside(hit, self.mouse) {
                TEXT
            } else {
                MUTED
            };
            let ty = style::text_y(header_y, ROW);
            if index == 0 {
                draw.text(&display, [hx, ty], color, false);
            } else {
                style::right(draw, hx, ty, &display, color);
            }
            self.hits.push((hit, Target::Sort(index)));
        }
        draw.fill([x + 1.0, top - 1.0, w - 2.0, 1.0], BORDER);
        let mut items: Vec<_> = items.into_iter().collect();
        items.sort_by(|a, b| {
            let order = match self.sort {
                0 => a.0.cmp(&b.0),
                1 => a.1.0.cmp(&b.1.0),
                2 => average(a.1).cmp(&average(b.1)),
                _ => a.1.1.cmp(&b.1.1),
            };
            if self.ascending {
                order
            } else {
                order.reverse()
            }
        });
        if items.is_empty() {
            style::center(
                draw,
                viewport,
                if self.search.is_empty() {
                    "No recorded loot"
                } else {
                    "No loot matches this search"
                },
                MUTED,
            );
            return;
        }
        let visible = (viewport[3] / ROW).max(0.0).floor() as usize;
        self.right = self.right.min(items.len().saturating_sub(visible));
        let clipping = draw.push_clip(viewport).is_ok();
        for (row, &((name, id), (count, value))) in
            items.iter().skip(self.right).take(visible).enumerate()
        {
            let y = top + row as f32 * ROW;
            let row = [x + 1.0, y, w - 2.0, ROW];
            list_row(
                draw,
                row,
                self.loot_focus.as_deref() == Some(name),
                inside(row, self.mouse),
            );
            let ty = style::text_y(y, ROW);
            let mut nx = label_x;
            if let Some(stack) = id.and_then(|id| icon(host, market, id))
                && draw.item_stack(&stack, [label_x, y + 1.0], 16.0)
            {
                nx += 20.0;
            }
            let qty = count.to_string();
            let name_color = loot_color(market, id);
            draw.text(
                &style::truncate(draw, name, qty_x - draw.text_width(&qty) - 8.0 - nx),
                [nx, ty],
                name_color,
                false,
            );
            style::right(draw, qty_x, ty, &qty, SECONDARY);
            if show_each {
                style::right(
                    draw,
                    each_x,
                    ty,
                    &value.map_or_else(|| "?".to_owned(), |_| value_label(average((count, value)))),
                    if value.is_some() { SECONDARY } else { BAD },
                );
            }
            style::right(
                draw,
                total_x,
                ty,
                &value.map_or_else(|| "?".to_owned(), |value| style::coins(value, false)),
                if value.is_none() {
                    0xffffb45c
                } else if value == Some(0) {
                    SECONDARY
                } else {
                    GOOD
                },
            );
            let total = value.map_or_else(|| "?".to_owned(), |value| style::coins(value, false));
            let each = value_label(average((count, value)));
            self.hover(row, format!("{name}: {each} each, {total} total"));
            self.loot_copy.push((
                row,
                name.to_owned(),
                format!("[DRT] {name} dropped: {count} | Total: {total}"),
            ));
        }
        scrollbar(draw, viewport, self.right, items.len(), visible);
        if clipping {
            let _ = draw.pop_clip();
        }
    }

    fn loot_footer(&mut self, draw: &mut dyn DrawContext, rect: Rect) {
        let [x, y, w, h] = rect;
        style::panel(draw, rect, ALT, BORDER);
        let close_w = draw.text_width("Close") + 12.0;
        let close_x = x + w - close_w - 6.0;
        let clear_w = draw.text_width("Confirm?").max(draw.text_width("Clear")) + 12.0;
        let clear = [close_x - clear_w - 6.0, y + 3.0, clear_w, 18.0];
        let armed = self.clear_armed.is_some_and(|until| Instant::now() < until);
        let hover = inside(clear, self.mouse);
        let (bg, border, color) = if armed {
            (0xff3d1818, 0xffff4444, 0xffff8888)
        } else if hover {
            (0xff281818, 0xff8a3a3a, 0xffff6b6b)
        } else {
            (0xff1a1212, 0xff4a2020, 0xffb05050)
        };
        style::panel(draw, clear, bg, border);
        style::center(draw, clear, if armed { "Confirm?" } else { "Clear" }, color);
        self.hits.push((clear, Target::Clear));
        self.button(
            draw,
            [close_x, y + 3.0, close_w, 18.0],
            "Close",
            false,
            Target::Close,
        );
        draw.text(
            &style::truncate(
                draw,
                "Right click rows for bonus actions!",
                clear[0] - x - 16.0,
            ),
            [x + 8.0, style::text_y(y, h)],
            MUTED,
            false,
        );
    }
}

fn table_panel(draw: &mut dyn DrawContext, rect: Rect, label: &str) {
    let [x, y, w, _] = rect;
    style::panel(draw, rect, PANEL, BORDER);
    draw.text(
        &style::truncate(draw, label, w - 16.0),
        [x + 8.0, style::text_y(y, ROW)],
        MUTED,
        false,
    );
    draw.fill([x + 1.0, y + ROW, w - 2.0, 1.0], BORDER);
}

fn metric(draw: &mut dyn DrawContext, rect: Rect, label: &str, value: &str, color: u32) {
    let [x, y, w, _] = rect;
    style::panel(draw, rect, ALT, BORDER);
    draw.text(
        &style::truncate(draw, label, w - 14.0),
        [x + 7.0, y + 5.0],
        MUTED,
        false,
    );
    draw.text(
        &style::truncate(draw, value, w - 14.0),
        [x + 7.0, y + 17.0],
        color,
        true,
    );
}

fn section(draw: &mut dyn DrawContext, rect: Rect, title: &str) {
    let [x, y, w, _] = rect;
    style::panel(draw, rect, PANEL, BORDER);
    draw.text(
        &style::truncate(draw, title, w - 14.0),
        [x + 7.0, y + 6.0],
        ACCENT,
        true,
    );
    draw.fill([x + 6.0, y + 17.0, w - 12.0, 1.0], BORDER);
}

fn activity(
    draw: &mut dyn DrawContext,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: &str,
    color: u32,
) {
    let right = x + w - 6.0;
    draw.text(
        &style::truncate(draw, label, w - 19.0 - draw.text_width(value)),
        [x + 6.0, y],
        SECONDARY,
        false,
    );
    style::right(draw, right, y, value, color);
}

fn optional_time(millis: Option<u64>) -> String {
    millis.map_or_else(|| "Unknown".to_owned(), drt::time)
}

fn grade(run: &drt::Run) -> &'static str {
    if run.floor.starts_with('K') {
        return "100%";
    }
    match run.score {
        Some(300..) => "S+",
        Some(270..) => "S",
        Some(230..) => "A",
        Some(160..) => "B",
        Some(100..) => "C",
        Some(_) => "D",
        None => "?",
    }
}

fn overview_points(
    metric: OverviewMetric,
    runs: &[&drt::Run],
    chests: &[&drt::Chest],
    linked: &BTreeMap<u64, i64>,
    cutoff: u64,
) -> BTreeMap<u64, i64> {
    let mut points = BTreeMap::new();
    match metric {
        OverviewMetric::CumulativeProfit | OverviewMetric::ProfitPerDay => {
            for chest in chests {
                let timestamp = if chest.timestamp > 0 {
                    Some(chest.timestamp)
                } else {
                    chest.run
                };
                let Some(timestamp) = timestamp.filter(|&time| time > 0 && time >= cutoff) else {
                    continue;
                };
                let Some(profit) = chest.profit() else {
                    continue;
                };
                let time = if metric == OverviewMetric::ProfitPerDay {
                    timestamp / 86_400_000 * 86_400_000
                } else {
                    timestamp
                };
                let value = points.entry(time).or_insert(0i64);
                *value = value.saturating_add(profit);
            }
        }
        OverviewMetric::RunsCompleted | OverviewMetric::RunTimes | OverviewMetric::ProfitPerRun => {
            for run in runs.iter().filter(|run| run.id > 0 && run.id >= cutoff) {
                let value = match metric {
                    OverviewMetric::RunsCompleted => Some(1),
                    OverviewMetric::RunTimes => {
                        i64::try_from(run.millis).ok().filter(|&value| value > 0)
                    }
                    OverviewMetric::ProfitPerRun => linked.get(&run.id).copied(),
                    _ => unreachable!("only run metrics are handled here"),
                };
                if let Some(value) = value {
                    points.insert(run.id, value);
                }
            }
        }
    }
    if matches!(
        metric,
        OverviewMetric::CumulativeProfit | OverviewMetric::RunsCompleted
    ) {
        let mut total = 0i64;
        for value in points.values_mut() {
            total = total.saturating_add(*value);
            *value = total;
        }
    }
    points
}

fn chart(
    draw: &mut dyn DrawContext,
    [x, y, w, h]: Rect,
    points: &BTreeMap<u64, i64>,
    metric: OverviewMetric,
) {
    let Some((&first, _)) = points.first_key_value() else {
        return;
    };
    let last = *points.last_key_value().unwrap().0;
    let min = points.values().copied().min().unwrap_or(0).min(0) as f64;
    let max = points.values().copied().max().unwrap_or(0).max(1) as f64;
    let pad = ((max - min) / 12.0).max(1.0);
    let min = if min < 0.0 { min - pad } else { min };
    let max = max + pad;
    let raw = ((max - min) / 4.0).max(1.0);
    let power = 10.0f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .find(|factor| factor * power >= raw)
        .unwrap_or(10.0)
        * power;
    let min = (min / step).floor() * step;
    let max = (max / step).ceil() * step;
    let label = |val: f64| match metric {
        OverviewMetric::RunTimes => drt::time(val as u64),
        OverviewMetric::RunsCompleted => (val as u64).to_string(),
        _ => style::coins(val as i64, false),
    };
    let left = x
        + 15.0
        + draw
            .text_width(&label(min))
            .max(draw.text_width(&label(max)));
    let top = y + 30.0;
    let height = (h - 49.0).max(20.0);
    let width = (x + w - 11.0 - left).max(20.0);
    let coord_y =
        |value: f64| top + height - ((value - min) / (max - min) * f64::from(height)) as f32;
    for i in 0..=((max - min) / step).round() as usize {
        let value = min + i as f64 * step;
        let py = coord_y(value);
        draw.fill(
            [left, py.round(), width, 1.0],
            if value == 0.0 { 0x66444870 } else { 0x24323252 },
        );
        style::right(draw, left - 6.0, py.round() - 3.0, &label(value), MUTED);
    }
    let base = coord_y(0.0);
    let mut previous: Option<[f32; 2]> = None;
    for (index, (&time, &value)) in points.iter().enumerate() {
        let px = if last == first {
            left + width * 0.5
        } else if matches!(
            metric,
            OverviewMetric::RunTimes | OverviewMetric::ProfitPerRun
        ) {
            left + width * index as f32 / (points.len() - 1) as f32
        } else {
            left + width * ((time - first) as f64 / (last - first) as f64) as f32
        };
        let py = coord_y(value as f64);
        if matches!(
            metric,
            OverviewMetric::ProfitPerDay | OverviewMetric::ProfitPerRun
        ) {
            let bar = (width / points.len() as f32 - 3.0).clamp(2.0, 24.0);
            draw.fill(
                [
                    px.clamp(left + bar / 2.0, left + width - bar / 2.0) - bar / 2.0,
                    py.min(base),
                    bar,
                    (base - py).abs().max(1.0),
                ],
                0xff555d91,
            );
        } else if let Some([ax, ay]) = previous {
            let [bx, by] = if metric == OverviewMetric::RunsCompleted {
                [px, ay]
            } else {
                [px, py]
            };
            if (ay - base) * (by - base) < 0.0 {
                let crossing = ax + (bx - ax) * (base - ay) / (by - ay);
                draw.quad(
                    [[ax, ay], [crossing, base], [crossing, base], [ax, base]],
                    0x151e4b88,
                );
                draw.quad(
                    [[crossing, base], [bx, by], [bx, base], [crossing, base]],
                    0x151e4b88,
                );
            } else {
                draw.quad([[ax, ay], [bx, by], [bx, base], [ax, base]], 0x151e4b88);
            }
            line(draw, [ax, ay], [bx, by], 0xff7887d6);
            if metric == OverviewMetric::RunsCompleted {
                line(draw, [bx, by], [px, py], 0xff7887d6);
            }
        } else if points.len() == 1 {
            style::rounded(draw, [px - 2.0, py - 2.0, 4.0, 4.0], 2.0, 0xff7887d6);
        }
        previous = Some([px, py]);
    }
}

fn line(draw: &mut dyn DrawContext, [ax, ay]: [f32; 2], [bx, by]: [f32; 2], color: u32) {
    let dx = bx - ax;
    let dy = by - ay;
    let len = dx.hypot(dy);
    if len == 0.0 {
        return;
    }
    let nx = -dy / (len * 2.0);
    let ny = dx / (len * 2.0);
    draw.quad(
        [
            [ax + nx, ay + ny],
            [bx + nx, by + ny],
            [bx - nx, by - ny],
            [ax - nx, ay - ny],
        ],
        color,
    );
}

fn page_intro(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, title: &str) -> Rect {
    draw.text(title, [x, y + 4.0], TEXT, true);
    draw.text(
        "Hover a setting for details.",
        [x, y + 16.0],
        SECONDARY,
        false,
    );
    [x, y + 31.0, w, h - 31.0]
}

fn setting_description(label: &str) -> &str {
    match label {
        "HUD Overlay" => "Toggle the overlay ON/OFF",
        "Tracking Engine" => "Toggle DRT's tracking",
        "Fancy Menu" => "Toggle DRT's fancy Croesus menu",
        "Croesus Overlay" => "Toggle Croesus chest overlay",
        "Chest Panel" => "Move the profit list and chest breakdown",
        "HUD Display" => "Change where DRT's overlay is displayed",
        "Bazaar Pricing" => "Change whether BZ items use instant or buy order for prices",
        "Include Essence" => "Include essence in profit",
        _ => label,
    }
}

fn disabled(draw: &mut dyn DrawContext, rect: Rect, label: &str) {
    style::panel(draw, rect, 0xff10121e, 0xff252842);
    let label = style::truncate(draw, label, rect[2] - 6.0);
    style::center(draw, rect, &label, 0xff747e99);
}

fn toolbar(groups: [f32; 4], available: f32) -> (usize, [(usize, f32); 4]) {
    let mut row = 0;
    let mut used = 0.0;
    let mut positions = [(0, 0.0); 4];
    for (i, width) in groups.into_iter().enumerate() {
        if used > 0.0 && used + width > available {
            row += 1;
            used = 0.0;
        }
        positions[i] = (
            row,
            if i == 3 {
                (available - width).max(0.0)
            } else {
                used
            },
        );
        used += width + 16.0;
    }
    (row + 1, positions)
}

fn list_row(draw: &mut dyn DrawContext, [x, y, w, h]: Rect, selected: bool, hover: bool) {
    if selected || hover {
        draw.fill(
            [x + 1.0, y, w - 2.0, h],
            if selected { 0xcc202542 } else { 0x991a1a2d },
        );
    }
    if selected {
        draw.fill([x + 1.0, y + 1.0, 3.0, h - 2.0], 0xff6a74c9);
    }
    draw.fill([x + 7.0, y + h - 1.0, w - 14.0, 1.0], 0x242d2d50);
}

fn scrollbar(
    draw: &mut dyn DrawContext,
    [x, y, w, h]: Rect,
    offset: usize,
    total: usize,
    visible: usize,
) {
    if total <= visible || h < 8.0 || visible == 0 {
        return;
    }
    let track_h = h - 4.0;
    let thumb_h = (track_h * visible as f32 / total as f32)
        .round()
        .max(8.0)
        .min(track_h);
    let ty = y + 2.0 + ((track_h - thumb_h) * offset as f32 / (total - visible) as f32).round();
    style::rounded(draw, [x + w - 4.0, y + 2.0, 2.0, track_h], 1.0, 0x3823233c);
    style::rounded(draw, [x + w - 4.0, ty, 2.0, thumb_h], 1.0, 0xff51557e);
}

pub(super) fn chest_style(tier: &str) -> (&'static str, u32) {
    match tier {
        "Wood" => ("minecraft:oak_planks", 0xffaa5500),
        "Gold" => ("minecraft:gold_block", 0xffffaa00),
        "Diamond" => ("minecraft:diamond_block", 0xff55ffff),
        "Emerald" => ("minecraft:emerald_block", 0xff55ff55),
        "Obsidian" => ("minecraft:obsidian", 0xffaa00aa),
        "Bedrock" => ("minecraft:bedrock", 0xffaaaaaa),
        "Paid" => ("minecraft:prismarine_shard", 0xffff55ff),
        "Free" => ("minecraft:nether_star", 0xff55ffff),
        _ => ("minecraft:chest", TEXT),
    }
}

fn loot_color(market: &economy::Market, id: Option<&str>) -> u32 {
    let Some(id) = id else { return TEXT };
    if id.starts_with("ENCHANTMENT_ULTIMATE_") {
        return 0xffff55ff;
    }
    match market
        .item_data
        .get(id)
        .and_then(|item| item["tier"].as_str())
    {
        Some("UNCOMMON") => 0xff55ff55,
        Some("RARE") => 0xff5555ff,
        Some("EPIC") => 0xffaa00aa,
        Some("LEGENDARY") => 0xffffaa00,
        Some("MYTHIC") => 0xffff55ff,
        Some("DIVINE") => 0xff55ffff,
        _ => TEXT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct OverviewDraw {
        labels: Vec<String>,
    }

    impl DrawContext for OverviewDraw {
        fn fill(&mut self, _: Rect, _: u32) {}
        fn quad(&mut self, _: [[f32; 2]; 4], _: u32) {}
        fn text_width(&self, label: &str) -> f32 {
            label.chars().count() as f32 * 6.0
        }
        fn text(&mut self, label: &str, _: [f32; 2], _: u32, _: bool) {
            self.labels.push(label.to_owned());
        }
    }

    fn select(view: &mut View, matches: impl Fn(Target) -> bool) {
        let ([x, y, w, h], _) = view
            .hits
            .iter()
            .find(|(_, target)| matches(*target))
            .expect("visible control");
        view.click([x + w / 2.0, y + h / 2.0], 0);
    }

    #[test]
    fn overview_exposes_all_metric_options_at_normal_and_compact_width() {
        for width in [620.0, 296.0] {
            let mut view = View::new(Page::Overview);
            let mut draw = OverviewDraw::default();
            let graph = [22.0, 160.0, width - 20.0, 100.0];
            let window = [12.0, 12.0, width, 268.0];
            for metric in OverviewMetric::ALL {
                view.hits.clear();
                view.overview_controls(&mut draw, graph, "All floors", None);
                select(&mut view, |target| {
                    matches!(target, Target::OpenOverviewMenu(OverviewMenu::Metric))
                });
                view.hits.clear();
                view.overview_controls(&mut draw, graph, "All floors", None);
                draw.labels.clear();
                view.draw_overview_menu(&mut draw, window);
                assert_eq!(draw.labels, OverviewMetric::ALL.map(OverviewMetric::label));
                select(
                    &mut view,
                    |target| matches!(target, Target::Metric(option) if option == metric),
                );
                assert_eq!(view.metric, metric);
                assert!(view.overview_menu.is_none());
            }
            if width < 300.0 {
                view.hits.clear();
                view.overview_controls(&mut draw, graph, "All floors", None);
                select(&mut view, |target| {
                    matches!(target, Target::OpenOverviewMenu(OverviewMenu::Period))
                });
                view.hits.clear();
                view.overview_controls(&mut draw, graph, "All floors", None);
                draw.labels.clear();
                view.draw_overview_menu(&mut draw, window);
                assert_eq!(draw.labels, SHORT_PERIODS);
                select(&mut view, |target| matches!(target, Target::Period(3)));
                assert_eq!(view.period, 3);
            }
        }
    }

    #[test]
    fn overview_charts_use_the_selected_metric_and_cutoff() {
        const DAY: u64 = 86_400_000;
        let first = 2 * DAY + 100;
        let second = 3 * DAY;
        let runs = [
            drt::Run {
                id: first,
                floor: "M7".into(),
                millis: 168_250,
                score: Some(305),
            },
            drt::Run {
                id: second,
                floor: "M7".into(),
                millis: 0,
                score: None,
            },
            drt::Run {
                id: DAY,
                floor: "M7".into(),
                millis: 123_000,
                score: None,
            },
        ];
        let chest = |timestamp, cost, each, run| drt::Chest {
            timestamp,
            run,
            floor: Some("M7".into()),
            tier: "Bedrock".into(),
            cost: Some(cost),
            fees: Some(0),
            loot: vec![drt::Loot {
                name: "reward".into(),
                id: None,
                count: 1,
                each,
            }],
        };
        let chests = [
            chest(first + 1, 200, Some(500), Some(first)),
            chest(first + 2, 0, Some(50), Some(first)),
            chest(second + 1, 170, Some(20), None),
            chest(second + 2, 170, None, None),
            chest(DAY + 1, 0, Some(1000), Some(DAY)),
        ];
        let runs: Vec<_> = runs.iter().collect();
        let chests: Vec<_> = chests.iter().collect();
        let linked = BTreeMap::from([(first, 350), (DAY, 1000)]);
        for (metric, expected) in [
            (
                OverviewMetric::CumulativeProfit,
                vec![(first + 1, 300), (first + 2, 350), (second + 1, 200)],
            ),
            (
                OverviewMetric::ProfitPerDay,
                vec![(2 * DAY, 350), (second, -150)],
            ),
            (OverviewMetric::RunsCompleted, vec![(first, 1), (second, 2)]),
            (OverviewMetric::RunTimes, vec![(first, 168_250)]),
            (OverviewMetric::ProfitPerRun, vec![(first, 350)]),
        ] {
            let points = overview_points(metric, &runs, &chests, &linked, 2 * DAY);
            assert_eq!(
                points
                    .iter()
                    .map(|(&time, &value)| (time, value))
                    .collect::<Vec<_>>(),
                expected,
                "{metric:?}"
            );
            chart(
                &mut OverviewDraw::default(),
                [0.0, 0.0, 600.0, 120.0],
                &points,
                metric,
            );
        }
    }
}
