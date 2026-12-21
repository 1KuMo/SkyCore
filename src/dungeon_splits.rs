//! Port of Skyblocker 6.12 DungeonSplitsWidget, TableElement and
//! ElementBasedWidget. Passive chat/scoreboard reads; no gameplay actions.
use super::*;
use mod_api::{DrawContext, GuiDraw, client::hud_layout::PoseOp};

const COLORS: [u32; 10] = [
    16603224, 16624472, 16645464, 11271512, 5832024, 5832107, 5811197, 5789949, 11229437, 16603389,
];
const BEST_PATH: &str = "skyblock_core/dungeon_split_bests.json";
static SIDEBAR_FLOOR: Mutex<Option<(mod_api::LevelRef, String)>> = Mutex::new(None);
pub(crate) fn observed_floor(level: mod_api::LevelRef) -> Option<String> {
    SIDEBAR_FLOOR
        .lock()
        .unwrap()
        .as_ref()
        .filter(|(scope, _)| *scope == level)
        .map(|(_, floor)| floor.clone())
}

/// Called by the native scoreboard renderer observer, with its actual formatted
/// sidebar lines (including team prefixes/suffixes, not hidden holder names).
pub fn observe_sidebar(level: mod_api::LevelRef, lines: &[String]) {
    let floor = lines
        .iter()
        .find_map(|line| floor_from_text(&clean_zone_text(line)));
    *SIDEBAR_FLOOR.lock().unwrap() = floor.map(|floor| (level, floor));
}

fn floor_from_text(text: &str) -> Option<String> {
    let rest = text.split_once("The Catacombs (")?.1;
    let floor = rest.split_once(')')?.0;
    (floor == "E" || matches!(floor.as_bytes(), [b'F' | b'M', b'1'..=b'7']))
        .then(|| floor.to_owned())
}

#[derive(Clone, Debug)]
pub(super) struct Style {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub minimal: bool,
    pub border: bool,
    pub title: bool,
    pub rounded: bool,
    pub opacity: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            x: 200.0,
            y: 4.0,
            scale: 1.0,
            minimal: true,
            border: true,
            title: true,
            rounded: true,
            opacity: 0.8,
        }
    }
}

impl Style {
    pub(super) fn load(value: &serde_json::Value) -> Self {
        let mut style = Self::default();
        let Some(o) = value.as_object() else {
            return style;
        };
        let number = |name, default| {
            o.get(name)
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite())
                .map(|value| value as f32)
                .unwrap_or(default)
        };
        style.x = number("x", style.x);
        style.y = number("y", style.y);
        style.scale = number("scale", style.scale).clamp(0.25, 4.0);
        style.opacity = number("background_opacity", style.opacity).clamp(0.0, 1.0);
        style.minimal = bool_field(o, "minimal", true);
        style.border = bool_field(o, "draw_border", true);
        style.title = bool_field(o, "draw_title", true);
        style.rounded = bool_field(o, "rounded_corners", true);
        style
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    BloodOpen,
    BloodClear,
    Entry(u8),
    BonzoSike,
    Bonzo,
    ScarfMinions,
    Scarf,
    Guardians,
    Professor,
    TransformedProfessor,
    Thorn,
    Livid,
    Terracottas,
    SadanGiants,
    Sadan,
    Maxor,
    Storm,
    Terminals,
    Goldor,
    Necron,
    WitherKing,
}

impl Step {
    fn key(self) -> &'static str {
        match self {
            Self::BloodOpen => "bloodOpen",
            Self::BloodClear => "bloodClear",
            Self::Entry(_) => "portalEntry",
            Self::BonzoSike => "bonzoSike",
            Self::Bonzo => "bonzo",
            Self::ScarfMinions => "scarfMinions",
            Self::Scarf => "scarf",
            Self::Guardians => "guardians",
            Self::Professor => "professor",
            Self::TransformedProfessor => "transformedProfessor",
            Self::Thorn => "thorn",
            Self::Livid => "livid",
            Self::Terracottas => "terracottas",
            Self::SadanGiants => "sadanGiants",
            Self::Sadan => "sadan",
            Self::Maxor => "maxor",
            Self::Storm => "storm",
            Self::Terminals => "terminals",
            Self::Goldor => "goldor",
            Self::Necron => "necron",
            Self::WitherKing => "witherKing",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::BloodOpen => "Blood Open",
            Self::BloodClear => "Blood Clear",
            Self::Entry(_) => "Portal Entry",
            Self::BonzoSike => "Bonzo's Sike",
            Self::Bonzo => "Bonzo",
            Self::ScarfMinions => "Scarf's Minions",
            Self::Scarf => "Scarf",
            Self::Guardians => "Guardians",
            Self::Professor => "The Professor",
            Self::TransformedProfessor => "Transformed Professor",
            Self::Thorn => "Thorn",
            Self::Livid => "Livid",
            Self::Terracottas => "Terracottas",
            Self::SadanGiants => "Sadan's Giants",
            Self::Sadan => "Sadan",
            Self::Maxor => "Maxor",
            Self::Storm => "Storm",
            Self::Terminals => "Terminals",
            Self::Goldor => "Goldor",
            Self::Necron => "Necron",
            Self::WitherKing => "Wither King",
        }
    }

    fn matches(self, line: &str, master_seven: bool) -> bool {
        let exact = match self {
            Self::BloodOpen => {
                return line == "The BLOOD DOOR has been opened!"
                    || line
                        .strip_prefix("[BOSS] The Watcher: ")
                        .is_some_and(|text| {
                            [
                                "Congratulations, you made it through the Entrance.",
                                "Ah, you've finally arrived.",
                                "Ah, we meet again...",
                                "So you made it this far... interesting.",
                                "You've managed to scratch and claw your way here, eh?",
                                "I'm starting to get tired of seeing you around here..",
                                "Oh.. hello?",
                                "Things feel a little more roomy now, eh?",
                            ]
                            .contains(&text)
                        });
            }
            Self::BloodClear => "[BOSS] The Watcher: You have proven yourself. You may pass.",
            Self::Entry(1) => {
                "[BOSS] Bonzo: Gratz for making it this far, but I'm basically unbeatable."
            }
            Self::Entry(2) => "[BOSS] Scarf: This is where the journey ends for you, Adventurers.",
            Self::Entry(3) => "[BOSS] The Professor: I was burdened with terrible news recently...",
            Self::Entry(4) => {
                "[BOSS] Thorn: Welcome Adventurers! I am Thorn, the Spirit! And host of the Vegan Trials!"
            }
            Self::Entry(5) => {
                "[BOSS] Livid: Welcome, you've arrived right on time. I am Livid, the Master of Shadows."
            }
            Self::Entry(6) => {
                "[BOSS] Sadan: So you made it all the way here... Now you wish to defy me? Sadan?!"
            }
            Self::Entry(7) => "[BOSS] Maxor: WELL! WELL! WELL! LOOK WHO'S HERE!",
            Self::Entry(_) => return false,
            Self::BonzoSike => "[BOSS] Bonzo: Oh I'm dead!",
            Self::ScarfMinions => {
                "[BOSS] Scarf: Did you forget? I was taught by the best! Let's dance."
            }
            Self::Guardians => "[BOSS] The Professor: Oh? You found my Guardians' one weakness?",
            Self::Professor => {
                "[BOSS] The Professor: I see. You have forced me to use my ultimate technique."
            }
            Self::Terracottas => "[BOSS] Sadan: ENOUGH!",
            Self::SadanGiants => {
                "[BOSS] Sadan: You did it. I understand now, you have earned my respect."
            }
            Self::Maxor => "[BOSS] Storm: Pathetic Maxor, just like expected.",
            Self::Storm => "[BOSS] Goldor: Who dares trespass into my domain?",
            Self::Terminals => "The Core entrance is opening!",
            Self::Goldor => {
                "[BOSS] Necron: You went further than any human before, congratulations."
            }
            Self::Necron if master_seven => "[BOSS] Necron: All this, for nothing...",
            _ => return defeated(line),
        };
        line == exact
    }
}

fn defeated(line: &str) -> bool {
    let Some((boss, time)) = line
        .trim()
        .strip_prefix("☠ Defeated ")
        .and_then(|line| line.split_once(" in "))
    else {
        return false;
    };
    let time = time.strip_suffix("(NEW RECORD!)").unwrap_or(time).trim();
    !boss.is_empty()
        && !time.is_empty()
        && time.bytes().any(|byte| byte.is_ascii_digit())
        && time
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'h' | b'm' | b's' | b' '))
}

fn run_start(line: &str) -> bool {
    matches!(
        line,
        "[NPC] Mort: Here, I found this map when I first entered the dungeon."
            | "[NPC] Mort: Right-click the Orb for spells, and Left-click (or Drop) to use your Ultimate!"
    )
}

fn boss_phase_signal(line: &str, now: Instant) -> Option<boss_hud::Phase> {
    use boss_hud::Phase;
    if run_start(line) {
        Some(Phase::Waiting)
    } else if Step::Entry(4).matches(line, false) {
        Some(Phase::Thorn)
    } else if Step::Entry(6).matches(line, false) {
        Some(Phase::Terracottas(Some(now)))
    } else if Step::Terracottas.matches(line, false)
        || Step::SadanGiants.matches(line, false)
        || line == "[BOSS] Sadan: My giants! Unleashed!"
        || defeated(line)
        || line.trim().trim_matches(['>', '<', ' ']) == "EXTRA STATS"
    {
        Some(Phase::Ended)
    } else {
        None
    }
}

fn steps(floor: &str) -> Vec<Step> {
    use Step::*;
    let number = floor
        .as_bytes()
        .get(1)
        .copied()
        .unwrap_or(b'0')
        .saturating_sub(b'0');
    let boss = match number {
        1 => vec![BonzoSike, Bonzo],
        2 => vec![ScarfMinions, Scarf],
        3 => vec![Guardians, Professor, TransformedProfessor],
        4 => vec![Thorn],
        5 => vec![Livid],
        6 => vec![Terracottas, SadanGiants, Sadan],
        7 if floor == "M7" => vec![Maxor, Storm, Terminals, Goldor, Necron, WitherKing],
        7 => vec![Maxor, Storm, Terminals, Goldor, Necron],
        _ => return Vec::new(), // Skyblocker's table has no Entrance splits.
    };
    [vec![BloodOpen, BloodClear, Entry(number)], boss].concat()
}

fn time_text(ms: u64) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        ms / 60_000,
        ms / 1000 % 60,
        ms / 10 % 100
    )
}

#[derive(Clone)]
struct Split {
    step: Step,
    best: u64,
    completed: Option<u64>,
}

type Bests = HashMap<String, HashMap<String, u64>>;

#[derive(Default)]
pub(super) struct Splits {
    floor: String,
    splits: Vec<Split>,
    started: Option<Instant>,
    elapsed: u64,
    running: bool,
    success: bool,
    active_level: Option<mod_api::LevelRef>,
    bests: Bests,
    loaded: bool,
    dirty: bool,
    retry_after: Option<Instant>,
    boss_hud: boss_hud::Tracker,
}

impl Splits {
    pub(super) fn debug(&self, now: Instant) -> String {
        let rows = self.rows(now);
        format!(
            "dungeon_splits: floor={:?} running={} success={} elapsed_ms={} rows={:?}\n",
            self.floor,
            self.running,
            self.success,
            self.elapsed_at(now),
            rows.iter()
                .map(|row| (&row.cells, row.border))
                .collect::<Vec<_>>()
        )
    }

    fn set_floor(&mut self, floor: &str) {
        if self.floor == floor {
            return;
        }
        if !self.floor.is_empty() {
            self.boss_hud.observe(boss_hud::Phase::Waiting);
        }
        self.floor = floor.to_owned();
        self.splits = steps(floor)
            .into_iter()
            .map(|step| {
                let key = format!("skyblocker.dungeons.splits.{}", step.key());
                Split {
                    step,
                    best: self
                        .bests
                        .get(floor)
                        .and_then(|floor| floor.get(&key))
                        .copied()
                        .unwrap_or(0),
                    completed: None,
                }
            })
            .collect();
    }

    fn reset_run(&mut self) {
        self.started = None;
        self.elapsed = 0;
        self.running = false;
        self.success = false;
        self.floor.clear();
        self.splits.clear();
        self.boss_hud.observe(boss_hud::Phase::Waiting);
    }

    pub(super) fn started_in(&self, level: mod_api::LevelRef) -> bool {
        self.active_level == Some(level) && self.started.is_some() && self.running
    }

    pub(super) fn floor_number(&self) -> u8 {
        self.floor
            .chars()
            .last()
            .and_then(|c| c.to_digit(10))
            .unwrap_or(0) as u8
    }

    pub(super) fn in_boss(&self) -> bool {
        self.splits
            .iter()
            .any(|split| matches!(split.step, Step::Entry(_)) && split.completed.is_some())
    }

    pub(super) fn tick(
        &mut self,
        host: &dyn ClientHost,
        in_dungeon: bool,
        tab: &str,
        now: Instant,
        boss_settings: &boss_hud::Settings,
    ) {
        if !self.loaded {
            self.loaded = true;
            if let Ok(path) = mod_api::ConfigPath::new(BEST_PATH)
                && let Ok(bytes) = host.data_files().read(&path)
                && bytes.len() <= 32 * 1024
                && let Ok(bests) = serde_json::from_slice::<Bests>(&bytes)
            {
                self.bests = bests;
            }
        }
        let level = in_dungeon.then(|| dungeon_map_level(host)).flatten();
        if self.active_level != level {
            self.reset_run();
            self.active_level = level;
        }
        if in_dungeon {
            let floor = SIDEBAR_FLOOR
                .lock()
                .unwrap()
                .as_ref()
                .filter(|(observed_level, _)| Some(*observed_level) == level)
                .map(|(_, floor)| floor.clone())
                .or_else(|| floor_from_text(tab));
            if let Some(floor) = floor {
                self.set_floor(&floor);
            }
        }
        self.boss_hud
            .tick(host, level, &self.floor, boss_settings, now);
        // A small local save only after a milestone, bounded and rate limited.
        // No diagnostics/world scan dumps here, and no server interaction.
        if self.dirty && self.retry_after.is_none_or(|retry| now >= retry) {
            self.retry_after = Some(now + Duration::from_secs(5));
            if let Ok(bytes) = serde_json::to_vec_pretty(&self.bests)
                && bytes.len() <= 32 * 1024
                && let Ok(path) = mod_api::ConfigPath::new(BEST_PATH)
                && host.data_files().write(&path, &bytes).is_ok()
            {
                self.dirty = false;
            }
        }
    }

    fn elapsed_at(&self, now: Instant) -> u64 {
        if self.running {
            self.started
                .map(|start| {
                    now.saturating_duration_since(start)
                        .as_millis()
                        .min(u128::from(u64::MAX)) as u64
                })
                .unwrap_or(0)
        } else {
            self.elapsed
        }
    }

    pub(super) fn draw_boss_hud(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        self.boss_hud.draw(host, self.active_level, draw);
    }

    pub(super) fn observe_chat(
        &mut self,
        line: &str,
        system: bool,
        overlay: bool,
        in_dungeon: bool,
        now: Instant,
    ) {
        if system
            && !overlay
            && in_dungeon
            && self.active_level.is_some()
            && let Some(phase) = boss_phase_signal(line, now)
        {
            self.boss_hud.observe(phase);
        }
        self.chat(line, overlay, in_dungeon, now);
    }

    fn chat(&mut self, line: &str, overlay: bool, in_dungeon: bool, now: Instant) {
        if overlay || !in_dungeon {
            return;
        }
        if !self.running && run_start(line) {
            self.started = Some(now);
            self.elapsed = 0;
            self.running = true;
            self.success = false;
            for split in &mut self.splits {
                split.completed = None;
            }
            return;
        }
        if !self.running {
            return;
        }
        if let Some(index) = self.splits.iter().position(|split| {
            split.completed.is_none() && split.step.matches(line, self.floor == "M7")
        }) {
            let elapsed = self.elapsed_at(now);
            let previous = index
                .checked_sub(1)
                .and_then(|index| self.splits[index].completed)
                .unwrap_or(0);
            self.splits[index].completed = Some(elapsed);
            let segment = elapsed.saturating_sub(previous);
            let key = format!(
                "skyblocker.dungeons.splits.{}",
                self.splits[index].step.key()
            );
            let best = self
                .bests
                .entry(self.floor.clone())
                .or_default()
                .entry(key)
                .or_default();
            if *best == 0 || segment < *best {
                *best = segment;
                self.dirty = true;
            }
            if index + 1 == self.splits.len() {
                self.elapsed = elapsed;
                self.running = false;
                self.success = true;
            }
        } else if line.contains("EXTRA STATS")
            && self.splits.iter().any(|split| split.completed.is_none())
        {
            self.elapsed = self.elapsed_at(now);
            self.running = false;
            self.success = false;
        }
    }

    fn rows(&self, now: Instant) -> Vec<Row> {
        let now = self.elapsed_at(now);
        let mut previous = 0;
        let mut showing_current = false;
        self.splits
            .iter()
            .enumerate()
            .map(|(index, split)| {
                let color = 0xff000000 | COLORS[index % COLORS.len()];
                let (middle, middle_color, right, right_color, border) =
                    if let Some(completed) = split.completed {
                        let segment = completed.saturating_sub(previous);
                        let difference = i128::from(segment) - i128::from(split.best);
                        previous = completed;
                        (
                            format!("{:+.2}s", difference as f64 / 1000.0),
                            if difference <= 0 {
                                0xff55ff55
                            } else {
                                0xffff5555
                            },
                            time_text(completed),
                            0xffffff55,
                            false,
                        )
                    } else if !showing_current && self.started.is_some() {
                        showing_current = true;
                        (
                            time_text(now.saturating_sub(previous)),
                            0xffffffff,
                            time_text(split.best),
                            0xffffffff,
                            true,
                        )
                    } else {
                        (
                            "--".to_owned(),
                            0xffffffff,
                            time_text(split.best),
                            0xffffffff,
                            false,
                        )
                    };
                Row {
                    cells: [split.step.label().to_owned(), middle, right],
                    colors: [color, middle_color, right_color],
                    border,
                }
            })
            .collect()
    }

    pub(super) fn draw(
        &self,
        draw: &mut dyn mod_api::DrawContext,
        style: &Style,
        now: Instant,
    ) -> f32 {
        let rows = self.rows(now);
        let timer_color = if self.started.is_none() || self.running {
            0xffffff55
        } else if self.success {
            0xff55ff55
        } else {
            0xffff5555
        };
        let draws = layout(
            &rows,
            if self.floor.is_empty() {
                "?"
            } else {
                &self.floor
            },
            &time_text(self.elapsed_at(now)),
            timer_color,
            style,
            |text| draw.text_width(text).ceil() as i32,
        );
        let _ = draw.gui_paint(&draws);
        style.y + widget_height(&rows, style) as f32 * style.scale
    }
}

struct Row {
    cells: [String; 3],
    colors: [u32; 3],
    border: bool,
}

fn fill(draws: &mut Vec<GuiDraw>, x: i32, y: i32, w: i32, h: i32, color: u32) {
    if w > 0 && h > 0 {
        draws.push(GuiDraw::Fill {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
            color,
        });
    }
}

fn text(draws: &mut Vec<GuiDraw>, value: &str, x: i32, y: i32, color: u32) {
    draws.push(GuiDraw::Text {
        text: Text::literal(value),
        x,
        y,
        color,
        shadow: false,
    });
}

fn border(draws: &mut Vec<GuiDraw>, x: i32, y: i32, w: i32, h: i32, color: u32) {
    for (x, y, w, h) in [
        (x, y, w, 1),
        (x, y + h - 1, w, 1),
        (x, y + 1, 1, h - 2),
        (x + w - 1, y + 1, 1, h - 2),
    ] {
        fill(draws, x, y, w, h, color);
    }
}

fn widget_height(rows: &[Row], style: &Style) -> i32 {
    let table_height = rows
        .iter()
        .map(|row| if row.border { 13 } else { 11 })
        .sum::<i32>()
        - 1;
    22 + table_height
        + 2
        + if style.title { 11 } else { 2 }
        + 2
        + if style.border { -1 } else { -4 }
}

fn layout(
    rows: &[Row],
    floor: &str,
    timer: &str,
    timer_color: u32,
    style: &Style,
    width: impl Fn(&str) -> i32,
) -> Vec<GuiDraw> {
    // PlainTextElement is text width+2 by 9; TableElement adds 4px
    // padding to column 0 and 2px to other columns, 11/13px row height.
    let floor = format!("Floor: {floor}");
    let title = "§6§lSplits";
    let title_width = width(title);
    let columns: [i32; 3] = std::array::from_fn(|column| {
        rows.iter()
            .map(|row| width(&row.cells[column]) + 2 + if column == 0 { 4 } else { 2 })
            .max()
            .unwrap_or(0)
    });
    let table_width = columns.iter().sum::<i32>();
    let table_height = rows
        .iter()
        .map(|row| if row.border { 13 } else { 11 })
        .sum::<i32>()
        - 1;
    let north = if style.title { 11 } else { 2 };
    let w = (table_width.max(width(&floor) + 2).max(width(timer) + 2)
        + 10
        + if style.border { 0 } else { -6 })
    .max(17 + title_width + if style.border { 0 } else { -6 });
    let h = widget_height(rows, style);
    let mut draws = vec![GuiDraw::Push(vec![
        PoseOp::Translate(style.x, style.y),
        PoseOp::Scale(style.scale, style.scale),
    ])];
    let opacity = if style.minimal {
        style.opacity / 2.0
    } else {
        style.opacity
    };
    let bg = ((opacity * 255.0) as u32) << 24;
    if style.rounded {
        fill(&mut draws, 1, 0, w - 2, h, bg);
        fill(&mut draws, 0, 1, 1, h - 2, bg);
        fill(&mut draws, w - 1, 1, 1, h - 2, bg);
    } else {
        fill(&mut draws, 0, 0, w, h, bg);
    }
    if style.title {
        text(
            &mut draws,
            title,
            if style.border {
                8
            } else {
                (w - title_width) / 2
            },
            2,
            0xffff9000,
        );
    }
    if !style.minimal && style.border {
        let half = if style.title { 4 } else { 0 };
        if style.title {
            let area = title_width + 4;
            fill(&mut draws, 2, 1 + half, 4, 1, 0xffff9000);
            fill(&mut draws, 6 + area, 1 + half, w - 8 - area, 1, 0xffff9000);
        } else {
            fill(&mut draws, 2, 1, w - 4, 1, 0xffff9000);
        }
        fill(&mut draws, 2, h - 2, w - 4, 1, 0xffff9000);
        let y = 2 + half + if style.rounded { 0 } else { -1 };
        let height = h - 4 - half + if style.rounded { 0 } else { 2 };
        fill(&mut draws, 1, y, 1, height, 0xffff9000);
        fill(&mut draws, w - 2, y, 1, height, 0xffff9000);
    }
    let x = if style.border { 4 } else { 1 };
    text(&mut draws, &floor, x + 2, north, 0xffffffff);
    let table_y = north + 11;
    let mut y = table_y;
    for row in rows {
        let row_height = if row.border { 13 } else { 11 };
        if row.border {
            border(&mut draws, x, y, table_width + 2, row_height, row.colors[0]);
        }
        let mut xx = x;
        for column in 0..3 {
            text(
                &mut draws,
                &row.cells[column],
                xx + 2 + if column == 0 && row.border { 1 } else { 0 },
                y + row_height / 2 - 9 / 2 + 1,
                row.colors[column],
            );
            xx += columns[column];
        }
        y += row_height;
    }
    text(
        &mut draws,
        timer,
        x + 2,
        table_y + table_height + 2,
        timer_color,
    );
    draws.push(GuiDraw::Pop);
    draws
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boss_hud_uses_the_same_entry_and_transition_messages_as_splits() {
        let now = Instant::now();
        let sadan =
            "[BOSS] Sadan: So you made it all the way here... Now you wish to defy me? Sadan?!";
        assert_eq!(
            boss_phase_signal(sadan, now),
            Some(boss_hud::Phase::Terracottas(Some(now)))
        );
        assert_eq!(
            boss_phase_signal("[BOSS] Sadan: ENOUGH!", now),
            Some(boss_hud::Phase::Ended)
        );
        assert_eq!(
            boss_phase_signal(
                "[BOSS] Thorn: Welcome Adventurers! I am Thorn, the Spirit! And host of the Vegan Trials!",
                now
            ),
            Some(boss_hud::Phase::Thorn)
        );
        assert_eq!(
            boss_phase_signal("☠ Defeated Thorn in 2m 10s", now),
            Some(boss_hud::Phase::Ended)
        );
        assert_eq!(
            boss_phase_signal(
                "[NPC] Mort: Here, I found this map when I first entered the dungeon.",
                now
            ),
            Some(boss_hud::Phase::Waiting)
        );
        assert_eq!(
            boss_phase_signal("Party > Test: [BOSS] Sadan: ENOUGH!", now),
            None
        );
        assert_eq!(boss_phase_signal("Party > Test: EXTRA STATS", now), None);
        assert_eq!(
            boss_phase_signal("  > EXTRA STATS <  ", now),
            Some(boss_hud::Phase::Ended)
        );
    }

    #[test]
    fn f7_splits_use_exact_messages_and_segment_and_cumulative_times() {
        let start = Instant::now();
        let mut splits = Splits::default();
        splits.set_floor("F7");
        splits.chat(
            "[NPC] Mort: Here, I found this map when I first entered the dungeon.",
            false,
            true,
            start,
        );
        splits.chat(
            "Party > Test: The BLOOD DOOR has been opened!",
            false,
            true,
            start + Duration::from_secs(5),
        );
        assert!(splits.splits[0].completed.is_none());
        for (seconds, line) in [
            (10, "The BLOOD DOOR has been opened!"),
            (
                40,
                "[BOSS] The Watcher: You have proven yourself. You may pass.",
            ),
            (50, "[BOSS] Maxor: WELL! WELL! WELL! LOOK WHO'S HERE!"),
            (80, "[BOSS] Storm: Pathetic Maxor, just like expected."),
            (120, "[BOSS] Goldor: Who dares trespass into my domain?"),
            (160, "The Core entrance is opening!"),
            (
                170,
                "[BOSS] Necron: You went further than any human before, congratulations.",
            ),
            (210, "   ☠ Defeated Necron in 3m 30s (NEW RECORD!)"),
        ] {
            splits.chat(line, false, true, start + Duration::from_secs(seconds));
        }
        assert!(!splits.running);
        assert!(splits.success);
        assert_eq!(splits.elapsed_at(start + Duration::from_secs(900)), 210_000);
        assert_eq!(
            splits.bests["F7"]["skyblocker.dungeons.splits.bloodClear"],
            30_000
        );
        let rows = splits.rows(start);
        assert_eq!(rows[1].cells, ["Blood Clear", "+30.00s", "00:40.00"]);
        assert_eq!(rows[7].cells[2], "03:30.00");
    }

    #[test]
    fn master_seven_necron_does_not_finish_until_wither_king_defeat() {
        let start = Instant::now();
        let mut splits = Splits::default();
        splits.set_floor("M7");
        splits.chat("[NPC] Mort: Right-click the Orb for spells, and Left-click (or Drop) to use your Ultimate!",false,true,start);
        splits.chat(
            "[BOSS] Necron: All this, for nothing...",
            false,
            true,
            start + Duration::from_secs(200),
        );
        assert!(splits.running);
        assert_eq!(splits.splits[7].completed, Some(200_000));
        splits.chat(
            "☠ Defeated Wither King in 4m 20s",
            false,
            true,
            start + Duration::from_secs(260),
        );
        assert!(splits.success);
        assert_eq!(
            splits.bests["M7"]["skyblocker.dungeons.splits.witherKing"],
            60_000
        );
    }

    #[test]
    fn ignores_actionbar_and_lobby_and_freezes_failed_run_and_resets() {
        let start = Instant::now();
        let mut splits = Splits::default();
        splits.set_floor("F2");
        let line = "[NPC] Mort: Here, I found this map when I first entered the dungeon.";
        splits.chat(line, true, true, start);
        splits.chat(line, false, false, start);
        assert!(splits.started.is_none());
        splits.chat(line, false, true, start);
        splits.chat(line, false, true, start + Duration::from_secs(2));
        assert_eq!(splits.started, Some(start));
        splits.chat("EXTRA STATS", false, true, start + Duration::from_secs(6));
        assert_eq!(splits.elapsed_at(start + Duration::from_secs(100)), 6000);
        assert!(!splits.success);
        splits.reset_run();
        assert!(splits.floor.is_empty() && splits.started.is_none());
    }

    #[test]
    fn floor_definitions_formatting_and_minimal_layout_match_reference() {
        assert_eq!(
            floor_from_text("Area: The Catacombs (M7)"),
            Some("M7".to_owned())
        );
        assert!(floor_from_text("The Catacombs (F70)").is_none());
        assert_eq!(steps("F1").len(), 5);
        assert_eq!(steps("F6").len(), 6);
        assert_eq!(steps("F7").len(), 8);
        assert_eq!(steps("M7").len(), 9);
        assert!(steps("E").is_empty());
        assert_eq!(time_text(123_459), "02:03.45");
        let style = Style::default();
        let draws = layout(&[], "F7", "00:00.00", 0xffffff55, &style, |text| {
            text.len() as i32 * 6
        });
        assert_eq!(
            draws[0],
            GuiDraw::Push(vec![PoseOp::Translate(200.0, 4.0), PoseOp::Scale(1.0, 1.0)])
        );
        assert!(draws.iter().any(|draw| matches!(
            draw,
            GuiDraw::Fill {
                color: 0x66000000,
                ..
            }
        )));
        assert!(!draws.iter().any(|draw| matches!(
            draw,
            GuiDraw::Fill {
                color: 0xffff9000,
                ..
            }
        )));
    }

    #[test]
    fn personal_best_is_segment_based_and_baseline_is_kept_for_current_run() {
        let now = Instant::now();
        let mut splits = Splits::default();
        splits.bests.insert(
            "F7".to_owned(),
            HashMap::from([
                ("skyblocker.dungeons.splits.bloodOpen".to_owned(), 12_000),
                ("skyblocker.dungeons.splits.bloodClear".to_owned(), 30_000),
            ]),
        );
        splits.set_floor("F7");
        splits.chat(
            "[NPC] Mort: Here, I found this map when I first entered the dungeon.",
            false,
            true,
            now,
        );
        splits.chat(
            "The BLOOD DOOR has been opened!",
            false,
            true,
            now + Duration::from_secs(10),
        );
        splits.chat(
            "The BLOOD DOOR has been opened!",
            false,
            true,
            now + Duration::from_secs(11),
        );
        splits.chat(
            "[BOSS] The Watcher: You have proven yourself. You may pass.",
            false,
            true,
            now + Duration::from_secs(42),
        );
        let rows = splits.rows(now + Duration::from_secs(46));
        assert_eq!(rows[0].cells, ["Blood Open", "-2.00s", "00:10.00"]);
        assert_eq!(rows[0].colors[1], 0xff55ff55);
        assert_eq!(rows[1].cells, ["Blood Clear", "+2.00s", "00:42.00"]);
        assert_eq!(rows[1].colors[1], 0xffff5555);
        assert_eq!(rows[2].cells[1], "00:04.00");
        assert!(rows[2].border);
        assert_eq!(
            splits.bests["F7"]["skyblocker.dungeons.splits.bloodOpen"],
            10_000
        );
        assert_eq!(
            splits.bests["F7"]["skyblocker.dungeons.splits.bloodClear"],
            30_000
        );
    }

    #[test]
    fn every_supported_floor_has_its_reference_boss_entry_and_final_trigger() {
        for (number, entry) in [
            (
                1,
                "[BOSS] Bonzo: Gratz for making it this far, but I'm basically unbeatable.",
            ),
            (
                2,
                "[BOSS] Scarf: This is where the journey ends for you, Adventurers.",
            ),
            (
                3,
                "[BOSS] The Professor: I was burdened with terrible news recently...",
            ),
            (
                4,
                "[BOSS] Thorn: Welcome Adventurers! I am Thorn, the Spirit! And host of the Vegan Trials!",
            ),
            (
                5,
                "[BOSS] Livid: Welcome, you've arrived right on time. I am Livid, the Master of Shadows.",
            ),
            (
                6,
                "[BOSS] Sadan: So you made it all the way here... Now you wish to defy me? Sadan?!",
            ),
            (7, "[BOSS] Maxor: WELL! WELL! WELL! LOOK WHO'S HERE!"),
        ] {
            for prefix in ['F', 'M'] {
                let floor = format!("{prefix}{number}");
                let steps = steps(&floor);
                assert!(steps[2].matches(entry, floor == "M7"));
                assert!(!steps[2].matches(&format!("Party > {entry}"), floor == "M7"));
                assert!(
                    steps
                        .last()
                        .unwrap()
                        .matches("☠ Defeated Boss in 1m 23s", floor == "M7")
                );
            }
        }
        assert!(!defeated("☠ Defeated Boss in tomorrow"));
        assert!(
            !Step::BloodClear.matches("[BOSS] The Watcher: That will be enough for now.", false)
        );
    }
}
