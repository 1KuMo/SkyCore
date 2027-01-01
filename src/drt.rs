//! Native Dungeon Run Tracker, based on the behavior of DRT 1.2.2 (MIT).
use crate::{chest_profit, clean_zone_text, economy};
use mod_api::{ClientHost, ConfigFileError, ConfigPath, DrawContext, LevelRef, MenuSlotKind};
use serde::{Deserialize, Serialize};
use std::{
    sync::{LazyLock, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[path = "drt_overlay_layout.rs"]
mod overlay_layout;

const HISTORY: &str = "skyblock_core/drt_history.json";
const LOOT_DELAY: Duration = Duration::from_secs(3);
const RESULT_WINDOW: Duration = Duration::from_secs(8);
const OFFER_TTL: Duration = Duration::from_secs(30);
pub(super) const HUD_SCALE: [f32; 2] = [0.2, 2.0];
pub(super) const DEFAULT_HUD_SCALE: f32 = 0.75;
pub(super) const FLOORS: [&str; 19] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "M1", "M2", "M3", "M4", "M5", "M6", "M7", "K1", "K2",
    "K3", "K4", "K5",
];
const TIERS: [&str; 8] = [
    "Wood", "Gold", "Diamond", "Emerald", "Obsidian", "Bedrock", "Free", "Paid",
];

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    pub tracking: bool,
    pub hud: bool,
    pub hud_always: bool,
    pub croesus: bool,
    pub fancy: bool,
    pub essence: bool,
    pub bazaar_order: bool,
    pub pos: [f32; 3],
    pub preset: Preset,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Preset {
    Legacy,
    Modern,
    Session,
    Detailed,
    Classic,
    Custom,
}

impl Preset {
    pub const ALL: [Self; 6] = [
        Self::Legacy,
        Self::Modern,
        Self::Session,
        Self::Detailed,
        Self::Classic,
        Self::Custom,
    ];

    pub const fn display(self) -> (&'static str, &'static str) {
        match self {
            Self::Legacy => ("Legacy", "Original DRT layout."),
            Self::Modern => ("Modern", "Clean layout focused on the current session."),
            Self::Session => ("Session", "Only displays current-session statistics."),
            Self::Detailed => (
                "Detailed",
                "Shows lifetime and session statistics side by side.",
            ),
            Self::Classic => ("Classic", "Compact old-school text layout."),
            Self::Custom => ("Custom", "Custom text layout."),
        }
    }

    pub fn from_value(value: &serde_json::Value) -> Self {
        Self::ALL
            .into_iter()
            .find(|preset| value.as_str() == Some(preset.display().0))
            .unwrap_or(Self::Modern)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::load(&serde_json::Value::Null)
    }
}

impl Settings {
    pub fn load(value: &serde_json::Value) -> Self {
        let flag = |key: &str, fallback| value[key].as_bool().unwrap_or(fallback);
        let number = |key: &str, fallback: f32, min: f32, max: f32| {
            (value[key].as_f64().unwrap_or(f64::from(fallback)) as f32).clamp(min, max)
        };
        Self {
            enabled: flag("enabled", true),
            tracking: flag("tracking", true),
            hud: flag("hud", true),
            hud_always: flag("hud_always", false),
            croesus: flag("croesus", true),
            fancy: flag("fancy", false),
            essence: flag("essence", true),
            bazaar_order: flag("bazaar_order", false),
            preset: Preset::from_value(&value["preset"]),
            pos: [
                number("x", 10.0, -8192.0, 8192.0),
                number("y", 10.0, -8192.0, 8192.0),
                number("scale", DEFAULT_HUD_SCALE, HUD_SCALE[0], HUD_SCALE[1]),
            ],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct History {
    #[serde(default)]
    pub runs: Vec<Run>,
    #[serde(default)]
    pub chests: Vec<Chest>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Run {
    pub id: u64,
    pub floor: String,
    pub millis: u64,
    pub score: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Chest {
    #[serde(default)]
    pub timestamp: u64,
    pub run: Option<u64>,
    pub floor: Option<String>,
    pub tier: String,
    pub cost: Option<i64>,
    pub fees: Option<i64>,
    pub loot: Vec<Loot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Loot {
    pub name: String,
    pub id: Option<String>,
    pub count: u32,
    pub each: Option<i64>,
}

impl Chest {
    pub fn profit(&self) -> Option<i64> {
        let expense = self.cost?.saturating_add(self.fees?);
        self.loot
            .iter()
            .try_fold(expense.saturating_neg(), |profit, item| {
                Some(profit.saturating_add(item.each?.saturating_mul(i64::from(item.count))))
            })
    }
}

#[derive(Clone)]
struct Offer {
    at: Instant,
    tier: &'static str,
    floor: Option<String>,
    run: Option<u64>,
    cost: Option<i64>,
    kismet: bool,
    key: bool,
    loot: Vec<Loot>,
}

struct Pending {
    at: Instant,
    tier: &'static str,
    captured: Option<Offer>,
    lines: Vec<Loot>,
    block: bool,
    run: Option<u64>,
    floor: Option<String>,
}

#[derive(Default)]
struct Tracker {
    level: Option<LevelRef>,
    floor: Option<String>,
    started: Option<Instant>,
    finished: Option<u64>,
    result: Option<Instant>,
    score: Option<(Instant, u16)>,
    official_time: Option<(Instant, u64)>,
    clicked: Option<Offer>,
    pending: Vec<Pending>,
    reward_floor: Option<String>,
    browsing: bool,
    croesus: Croesus,
    next_croesus_scan: Option<Instant>,
    last_save: Option<Instant>,
    loaded: bool,
    dirty: bool,
    error: Option<String>,
    history: History,
    session_runs: usize,
    session_chests: usize,
    hud_focus: Option<usize>,
    hud_hidden: bool,
    hud_bounds: Vec<([f32; 4], HudAction)>,
}

static TRACKER: LazyLock<Mutex<Tracker>> = LazyLock::new(|| Mutex::new(Tracker::default()));

#[derive(Clone, Debug, Default)]
pub(super) struct Croesus {
    pub page: String,
    pub runs: Vec<String>,
    pub floor: Option<String>,
    pub offers: Vec<(Chest, bool)>,
}

pub(super) fn croesus_snapshot() -> Croesus {
    TRACKER.lock().unwrap().croesus.clone()
}

pub(super) fn browsing() -> bool {
    TRACKER.lock().unwrap().browsing
}

pub(super) fn croesus_page(title: &str) -> bool {
    let title = title.trim();
    crate::croesus_runs::title(title)
        || title == "Vesuvius"
        || title
            .strip_prefix('(')
            .is_some_and(|s| s.ends_with(") Vesuvius"))
}

pub(super) fn offer_menu(title: &str) -> bool {
    let title = title.trim();
    chest_profit::croesus_title(title)
        || floor_title(title).is_some()
            && (title.contains("Catacombs - Floor ") || title.starts_with("Kuudra - "))
}

fn lore_offer(lines: &[String]) -> (Vec<Loot>, bool) {
    let mut loot = vec![];
    let mut contents = false;
    let mut opened = false;
    for line in lines {
        let line = line.trim();
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("ALREADY OPENED") || upper.starts_with("CHEST OPENED") {
            opened = true;
            contents = false;
        } else if matches!(upper.trim_end_matches(':'), "CONTENTS" | "CHEST CONTENTS") {
            contents = true;
        } else if line.is_empty()
            || [
                "COST",
                "CHEST COST",
                "CLICK TO",
                "REQUIRES",
                "OPEN REWARD",
                "PROFIT",
                "VALUE",
            ]
            .iter()
            .any(|prefix| upper.starts_with(prefix))
        {
            contents = false;
        } else if contents && let Some(item) = loot_line(line) {
            fold_loot(&mut loot, item);
        }
    }
    (loot, opened)
}

fn tier(title: &str) -> Option<&'static str> {
    let title = title.trim();
    let short = title
        .strip_suffix(" Chest")
        .or_else(|| title.strip_suffix(" CHEST"))
        .unwrap_or(title);
    TIERS
        .into_iter()
        .find(|tier| tier.eq_ignore_ascii_case(short))
}

fn floor_title(title: &str) -> Option<String> {
    let normalized = title.to_ascii_uppercase();
    if normalized.contains("KUUDRA") {
        return ["BASIC", "HOT", "BURNING", "FIERY", "INFERNAL"]
            .into_iter()
            .position(|tier| {
                normalized
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .any(|word| word == tier)
            })
            .map(|index| format!("K{}", index + 1));
    }
    if !normalized.contains("CATACOMBS") {
        return None;
    }
    if let Some(short) = normalized
        .split_once('(')
        .and_then(|(_, tail)| tail.split_once(')'))
        .map(|(value, _)| value)
        && FLOORS.contains(&short)
    {
        return Some(short.to_owned());
    }
    let token = normalized
        .split_once("FLOOR")?
        .1
        .trim()
        .split_whitespace()
        .next()?;
    let number = ["I", "II", "III", "IV", "V", "VI", "VII"]
        .iter()
        .position(|&roman| roman == token)
        .map(|i| i + 1)
        .or_else(|| token.parse::<usize>().ok())?;
    (1..=7).contains(&number).then(|| {
        format!(
            "{}{number}",
            if normalized.contains("MASTER") {
                'M'
            } else {
                'F'
            }
        )
    })
}

fn compact_amount(value: &str) -> Option<i64> {
    let value = value.trim().replace(',', "");
    let (value, factor) = match value.as_bytes().last()?.to_ascii_lowercase() {
        b'k' => (&value[..value.len() - 1], 1_000.0),
        b'm' => (&value[..value.len() - 1], 1_000_000.0),
        b'b' => (&value[..value.len() - 1], 1_000_000_000.0),
        _ => (value.as_str(), 1.0),
    };
    let amount = value.parse::<f64>().ok()? * factor;
    (amount.is_finite() && amount >= 0.0 && amount <= 1e15).then_some(amount.round() as i64)
}

fn coin_cost(lines: &[String]) -> Option<i64> {
    let mut next = false;
    for line in lines {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if lower == "free" || lower == "free!" || lower == "cost: free" {
            return Some(0);
        }
        let value = lower
            .strip_prefix("cost:")
            .or_else(|| lower.strip_prefix("chest cost:"))
            .or_else(|| next.then_some(lower.as_str()));
        if let Some(value) = value
            && let Some(coins) = value.trim().strip_suffix(" coins")
            && let Some(coins) = compact_amount(coins)
        {
            return Some(coins);
        }
        next = matches!(lower.as_str(), "cost" | "cost:");
    }
    None
}

fn loot_line(value: &str) -> Option<Loot> {
    let value = value.trim();
    if value.is_empty() || value.len() > 160 || value.contains(": ") || value.contains(" > ") {
        return None;
    }
    let (name, count) = value
        .rsplit_once(" x")
        .and_then(|(name, count)| Some((name, count.replace(',', "").parse::<u32>().ok()?)))
        .unwrap_or((value, 1));
    (count > 0 && !name.is_empty()).then(|| Loot {
        name: name.to_owned(),
        id: None,
        count,
        each: None,
    })
}

fn fold_loot(items: &mut Vec<Loot>, incoming: Loot) {
    if let Some(existing) = items
        .iter_mut()
        .find(|item| item.name.eq_ignore_ascii_case(&incoming.name))
    {
        existing.count = existing.count.max(incoming.count);
        if existing.id.is_none() {
            existing.id = incoming.id;
        }
    } else {
        items.push(incoming);
    }
}

fn boss_time(line: &str) -> Option<u64> {
    let (_, defeated) = line.split_once("DEFEATED ")?;
    let (_, duration) = defeated.rsplit_once(" IN ")?;
    let mut parts = duration.split_whitespace();
    let minutes = parts.next()?.strip_suffix('M')?.parse::<u64>().ok()?;
    let seconds = parts
        .next()?
        .trim_end_matches(['!', '.'])
        .strip_suffix('S')?
        .parse::<u64>()
        .ok()?;
    (seconds < 60).then(|| {
        minutes
            .saturating_mul(60)
            .saturating_add(seconds)
            .saturating_mul(1000)
    })
}

fn price(market: &economy::Market, id: &str, order: bool) -> Option<i64> {
    if chest_profit::worthless(id) {
        return Some(0);
    }
    if market.stale(id) {
        return None;
    }
    let value = if order {
        market
            .bazaar
            .get(id)
            .and_then(|quote| quote.buy)
            .or_else(|| market.sell(id))
    } else {
        market.sell(id)
    }?;
    (value.is_finite() && value >= 0.0 && value <= 1e15).then_some(value.round() as i64)
}

impl Tracker {
    fn load(&mut self, host: &dyn ClientHost) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let path = ConfigPath::new(HISTORY).expect("static DRT history path");
        match host.data_files().read(&path) {
            Ok(bytes) => match serde_json::from_slice::<History>(&bytes) {
                Ok(history) => {
                    self.session_runs = history.runs.len();
                    self.session_chests = history.chests.len();
                    self.history = history;
                }
                Err(error) => {
                    self.error = Some(format!("DRT history could not be loaded: {error}"))
                }
            },
            Err(ConfigFileError::NotFound) => {}
            Err(error) => self.error = Some(format!("DRT history could not be loaded: {error}")),
        }
    }

    fn save(&mut self, host: &dyn ClientHost, now: Instant) {
        if !self.dirty
            || self.error.is_some()
            || self
                .last_save
                .is_some_and(|then| now.duration_since(then) < Duration::from_secs(1))
        {
            return;
        }
        self.last_save = Some(now);
        let path = ConfigPath::new(HISTORY).expect("static DRT history path");
        if let Ok(bytes) = serde_json::to_vec(&self.history)
            && host.data_files().write(&path, &bytes).is_ok()
        {
            self.dirty = false;
        }
    }

    fn set_level(&mut self, level: Option<LevelRef>) {
        if self.level != level {
            self.level = level;
            self.floor = None;
            self.finished = None;
            self.started = None;
            self.result = None;
            self.score = None;
            self.official_time = None;
            self.clicked = None;
            self.reward_floor = None;
            self.browsing = false;
        }
    }

    fn chat(&mut self, raw: &str, in_dungeon: bool, now: Instant) {
        let line = raw.trim();
        let normalized = line.to_ascii_uppercase();
        let fresh_click = self
            .clicked
            .as_ref()
            .filter(|offer| now.duration_since(offer.at) <= OFFER_TTL);
        let reward = normalized
            .strip_suffix(" CHEST REWARDS")
            .and_then(tier)
            .or_else(|| {
                if normalized == "CHEST REWARDS" {
                    fresh_click.map(|offer| offer.tier)
                } else {
                    None
                }
            });
        if let Some(reward) = reward {
            let captured = fresh_click
                .is_some_and(|offer| offer.tier == reward)
                .then(|| self.clicked.take())
                .flatten();
            if captured.is_none()
                && let Some(previous) = self.pending.last_mut()
                && previous.tier == reward
                && now.duration_since(previous.at) < LOOT_DELAY
            {
                previous.block = true;
                previous.at = now;
                return;
            }
            for block in &mut self.pending {
                block.block = false;
            }
            let floor = captured.as_ref().and_then(|offer| offer.floor.clone());
            let run = captured.as_ref().and_then(|offer| offer.run);
            self.pending.push(Pending {
                at: now,
                tier: reward,
                captured,
                lines: vec![],
                block: true,
                run,
                floor,
            });
            return;
        }
        if let Some(pending) = self.pending.last_mut()
            && pending.block
        {
            if raw.chars().take_while(|c| c.is_whitespace()).count() >= 2
                && let Some(item) = loot_line(raw)
            {
                fold_loot(&mut pending.lines, item);
                pending.at = now;
                return;
            }
            pending.block = false;
        }
        let kuudra_entry = !line.contains(':')
            && (normalized.contains("ENTERED KUUDRA'S HOLLOW")
                || normalized.contains("ENTERED KUUDRA HOLLOW"));
        let dungeon_entry = (!normalized.contains(':')
            && (normalized.contains(" ENTERED THE CATACOMBS")
                || normalized.contains(" ENTERED MASTER MODE CATACOMBS")))
            || in_dungeon
                && (normalized
                    .strip_prefix("STARTING IN ")
                    .is_some_and(|seconds| {
                        seconds.split_once(' ').is_some_and(|(amount, unit)| {
                            amount.parse::<u8>().is_ok() && unit.starts_with("SECOND")
                        })
                    })
                    || line
                        == "[NPC] Mort: Here, I found this map when I first entered the dungeon.");
        if kuudra_entry || dungeon_entry {
            if self.started.is_none() {
                self.started = Some(now);
                self.finished = None;
                self.result = None;
                self.score = None;
                self.official_time = None;
                self.clicked = None;
                self.reward_floor = None;
                self.browsing = false;
            }
            self.floor = floor_title(line).or_else(|| self.floor.clone());
            return;
        }
        let score = normalized
            .strip_prefix("TEAM SCORE:")
            .or_else(|| normalized.strip_prefix("SCORE:"))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|score| score.parse::<u16>().ok());
        let kuudra = self
            .floor
            .as_ref()
            .is_some_and(|floor| floor.starts_with('K'));
        let kuudra_done = kuudra
            && [
                "KUUDRA DOWN",
                "KUUDRA DEFEATED",
                "DEFEATED KUUDRA",
                "KUUDRA RUN ENDED: COMPLETED",
            ]
            .into_iter()
            .any(|marker| normalized.contains(marker));
        if in_dungeon && !kuudra {
            if let Some(score) = score {
                self.score = Some((now, score));
                if let Some(run) = self
                    .history
                    .runs
                    .last_mut()
                    .filter(|run| Some(run.id) == self.finished && run.score.is_none())
                {
                    run.score = Some(score);
                    self.dirty = true;
                }
            }
            if normalized.contains("EXTRA STATS") || normalized.contains("DUNGEON CLEARED") {
                self.result = Some(now);
            }
            if let Some(millis) = boss_time(&normalized) {
                self.official_time = Some((now, millis));
                if let Some(run) = self
                    .history
                    .runs
                    .last_mut()
                    .filter(|run| Some(run.id) == self.finished)
                {
                    run.millis = millis;
                    self.dirty = true;
                }
            }
        }
        let score = self
            .score
            .filter(|(at, _)| now.duration_since(*at) <= RESULT_WINDOW)
            .map(|(_, score)| score);
        let official_time = self
            .official_time
            .filter(|(at, _)| now.duration_since(*at) <= RESULT_WINDOW)
            .map(|(_, millis)| millis);
        let completed = in_dungeon
            && !kuudra
            && (official_time.is_some()
                || score.is_some()
                    && self
                        .result
                        .is_some_and(|at| now.duration_since(at) <= RESULT_WINDOW));
        if self.finished.is_none()
            && (completed || kuudra_done)
            && let Some(floor) = self.floor.clone()
        {
            let epoch = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            let id = self
                .history
                .runs
                .last()
                .map_or(epoch, |last| epoch.max(last.id.saturating_add(1)));
            let elapsed = self
                .started
                .take()
                .map_or(0, |then| now.duration_since(then).as_millis() as u64);
            self.history.runs.push(Run {
                id,
                floor,
                millis: official_time.unwrap_or(elapsed),
                score,
            });
            self.finished = Some(id);
            self.dirty = true;
        }
    }

    fn flush(&mut self, market: &economy::Market, settings: &Settings, now: Instant) {
        self.pending.retain(|pending| {
            if now.duration_since(pending.at) < LOOT_DELAY {
                return true;
            }
            let preview = pending
                .captured
                .as_ref()
                .map(|offer| offer.loot.as_slice())
                .unwrap_or_default();
            let mut loot = if pending.lines.is_empty() {
                preview.to_vec()
            } else {
                pending.lines.clone()
            };
            if loot.is_empty() {
                return false;
            }
            for item in &mut loot {
                item.id = item
                    .id
                    .take()
                    .or_else(|| {
                        preview
                            .iter()
                            .find(|old| old.name.eq_ignore_ascii_case(&item.name))
                            .and_then(|old| old.id.clone())
                    })
                    .or_else(|| chest_profit::resolve_name(market, &item.name));
                item.each = if !settings.essence && item.name.ends_with(" Essence") {
                    Some(0)
                } else {
                    item.id
                        .as_deref()
                        .and_then(|id| price(market, id, settings.bazaar_order))
                };
            }
            let mut fees = Some(0i64);
            if let Some(offer) = &pending.captured {
                for (used, id) in [
                    (offer.kismet, "KISMET_FEATHER"),
                    (offer.key, "DUNGEON_CHEST_KEY"),
                ] {
                    if used {
                        fees = fees
                            .zip(price(market, id, false))
                            .map(|(fee, extra)| fee.saturating_add(extra));
                    }
                }
            }
            self.history.chests.push(Chest {
                timestamp: economy::now_ms(),
                run: pending.run,
                floor: pending.floor.clone(),
                tier: pending.tier.to_owned(),
                cost: pending
                    .captured
                    .as_ref()
                    .and_then(|offer| offer.cost)
                    .or_else(|| (pending.tier == "Free").then_some(0)),
                loot,
                fees,
            });
            self.dirty = true;
            false
        });
    }

    fn scan_croesus(
        &mut self,
        host: &dyn ClientHost,
        market: &economy::Market,
        settings: &Settings,
    ) {
        let Some(title) = host.screen_title().map(|title| clean_zone_text(&title)) else {
            return;
        };
        let browser = croesus_page(&title);
        if browser {
            self.browsing = true;
            self.reward_floor = None;
        } else if offer_menu(&title) {
            self.reward_floor = floor_title(&title);
        } else {
            return;
        }
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let Some(kinds) = menu.slot_kinds(host) else {
            return;
        };
        let mut runs = vec![];
        let mut offers = vec![];
        for (index, kind) in kinds.into_iter().enumerate() {
            if kind != MenuSlotKind::Storage || (browser && !crate::croesus_runs::run_slot(index)) {
                continue;
            }
            let Some(stack) = menu.slot(host, index).flatten() else {
                continue;
            };
            let Some(name) = stack
                .display_name_plain(host)
                .map(|name| clean_zone_text(&name))
            else {
                continue;
            };
            let lore: Vec<_> = stack
                .lore(host)
                .iter()
                .map(|line| clean_zone_text(&line.plain()))
                .collect();
            if browser {
                let state = crate::croesus_runs::opened(lore.iter().map(String::as_str));
                let floor =
                    floor_title(&name).or_else(|| lore.iter().find_map(|line| floor_title(line)));
                if state.is_some()
                    || floor.is_some()
                    || name.contains("Catacombs")
                    || name.contains("Kuudra")
                {
                    let state = match state {
                        Some(crate::croesus_runs::Opened::None) => " • unopened",
                        Some(crate::croesus_runs::Opened::One) => " • opened",
                        Some(crate::croesus_runs::Opened::Two) => " • complete",
                        None => "",
                    };
                    let detail: Vec<_> = lore
                        .iter()
                        .map(|line| line.trim())
                        .filter(|line| {
                            ["Time:", "Score:", "Completed:"]
                                .iter()
                                .any(|prefix| line.starts_with(prefix))
                        })
                        .collect();
                    runs.push(format!("{}{state} {}", name.trim(), detail.join("  ")));
                }
            } else if let Some(tier) = tier(&name) {
                let (mut loot, opened) = lore_offer(&lore);
                let cost = coin_cost(&lore);
                if loot.is_empty() && cost.is_none() && !opened {
                    continue;
                }
                for item in &mut loot {
                    item.id = chest_profit::resolve_name(market, &item.name);
                    item.each = unit_value(market, item, settings);
                }
                offers.push((
                    Chest {
                        timestamp: 0,
                        run: None,
                        floor: self.reward_floor.clone(),
                        tier: tier.to_owned(),
                        cost,
                        fees: Some(0),
                        loot,
                    },
                    opened,
                ));
            }
        }
        if browser {
            if self.croesus.page != title || !runs.is_empty() {
                self.croesus.page = title;
                self.croesus.runs = runs;
            }
        } else if !offers.is_empty() {
            self.croesus.floor = self.reward_floor.clone();
            self.croesus.offers = offers;
        }
    }

    fn click(&mut self, host: &dyn ClientHost, slot: usize, now: Instant) {
        let Some(title) = host.screen_title().map(|title| clean_zone_text(&title)) else {
            return;
        };
        let Some((chest, open, cost, kismet, key, loot)) = preview(host, &title) else {
            return;
        };
        if slot != open {
            return;
        }
        self.clicked = Some(Offer {
            at: now,
            tier: chest,
            floor: if self.browsing {
                self.reward_floor.clone()
            } else {
                self.floor.clone()
            },
            run: self.finished.filter(|_| !self.browsing),
            cost,
            kismet,
            key,
            loot,
        });
    }
}

pub(super) fn preview(
    host: &dyn ClientHost,
    title: &str,
) -> Option<(&'static str, usize, Option<i64>, bool, bool, Vec<Loot>)> {
    let chest = tier(title)?;
    let menu = host.screen_menu()?;
    let kinds = menu.slot_kinds(host)?;
    let mut open = None;
    let mut cost = None;
    let mut key = false;
    let mut kismet = false;
    let mut loot = vec![];
    for (index, _) in kinds
        .into_iter()
        .enumerate()
        .filter(|(_, kind)| *kind == MenuSlotKind::Storage)
    {
        let Some(stack) = menu.slot(host, index).flatten() else {
            continue;
        };
        let Some(label) = stack
            .display_name_plain(host)
            .map(|name| clean_zone_text(&name))
        else {
            continue;
        };
        let name = label.trim();
        if matches!(
            name,
            "Open Reward Chest" | "Open Reward Chest!" | "Click to Open Reward Chest!"
        ) {
            open = Some(index);
            let lore: Vec<_> = stack
                .lore(host)
                .iter()
                .map(|line| clean_zone_text(&line.plain()))
                .collect();
            cost = coin_cost(&lore);
            key = lore
                .iter()
                .any(|line| line.trim().starts_with("Requires a Dungeon Chest Key"));
        } else if name == "Reroll Chest" {
            kismet = stack
                .lore(host)
                .iter()
                .any(|line| line.plain().contains("You already rerolled a chest!"));
        } else if let Some(mut item) = loot_line(name) {
            item.id = economy::api_id(&stack);
            if item.id.is_some() || item.name.ends_with(" Essence") {
                item.count = item.count.max(stack.count());
                fold_loot(&mut loot, item);
            }
        }
    }
    Some((chest, open?, cost, kismet, key, loot))
}

pub(super) fn unit_value(
    market: &economy::Market,
    item: &Loot,
    settings: &Settings,
) -> Option<i64> {
    if !settings.essence && item.name.ends_with(" Essence") {
        return Some(0);
    }
    let id = item
        .id
        .clone()
        .or_else(|| chest_profit::resolve_name(market, &item.name))?;
    price(market, &id, settings.bazaar_order)
}

pub(super) fn tick(
    host: &dyn ClientHost,
    market: &economy::Market,
    settings: &Settings,
    skyblock: bool,
    hypixel: bool,
    tab: &str,
) {
    let mut tracker = TRACKER.lock().unwrap();
    let now = Instant::now();
    tracker.load(host);
    tracker.flush(market, settings, now);
    tracker.save(host, now);
    let level = host.local_player().and_then(|player| player.level(host));
    tracker.set_level(level);
    if !settings.enabled || !(skyblock || hypixel) {
        return;
    }
    if settings.croesus && tracker.next_croesus_scan.is_none_or(|next| now >= next) {
        tracker.next_croesus_scan = Some(now + Duration::from_millis(200));
        tracker.scan_croesus(host, market, settings);
    }
    if !settings.tracking {
        return;
    }
    if let Some(floor) = level
        .and_then(crate::dungeon_splits::observed_floor)
        .or_else(|| tab.lines().find_map(floor_title))
        .filter(|floor| FLOORS.contains(&floor.as_str()))
    {
        tracker.floor = Some(floor);
    }
}

pub(super) fn click(
    host: &dyn ClientHost,
    click: &mod_api::ContainerClickSnapshot,
    settings: &Settings,
) {
    if settings.enabled
        && settings.tracking
        && click.input == 0
        && click.container != 0
        && let Ok(slot) = usize::try_from(click.slot)
    {
        TRACKER.lock().unwrap().click(host, slot, Instant::now());
    }
}

pub(super) fn chat(host: &dyn ClientHost, line: &str, settings: &Settings, in_dungeon: bool) {
    if settings.enabled && settings.tracking {
        let now = Instant::now();
        let mut tracker = TRACKER.lock().unwrap();
        tracker.load(host);
        tracker.set_level(host.local_player().and_then(|player| player.level(host)));
        if in_dungeon
            && let Some(floor) = tracker
                .level
                .and_then(crate::dungeon_splits::observed_floor)
            && FLOORS.contains(&floor.as_str())
        {
            tracker.floor = Some(floor);
        }
        for line in line.lines() {
            tracker.chat(line, in_dungeon, now);
        }
    }
}

pub(super) fn snapshot() -> (History, Option<String>) {
    let tracker = TRACKER.lock().unwrap();
    (tracker.history.clone(), tracker.error.clone())
}

pub(super) fn clear(host: &dyn ClientHost, floor: Option<&str>) -> Result<(), String> {
    let mut tracker = TRACKER.lock().unwrap();
    tracker.load(host);
    if let Some(error) = &tracker.error {
        return Err(error.clone());
    }
    if tracker.history.runs.is_empty() && tracker.history.chests.is_empty() {
        return Ok(());
    }
    let files = host.data_files();
    let backup = ConfigPath::new(&format!(
        "skyblock_core/drt_backup_{}.json",
        economy::now_ms()
    ))
    .map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec(&tracker.history).map_err(|error| error.to_string())?;
    files
        .write(&backup, &bytes)
        .map_err(|error| error.to_string())?;
    let mut history = tracker.history.clone();
    let keep_run = |run: &Run| floor.is_some_and(|floor| run.floor != floor);
    let keep_chest =
        |chest: &Chest| floor.is_some_and(|floor| chest.floor.as_deref() != Some(floor));
    let session_runs = history
        .runs
        .iter()
        .take(tracker.session_runs)
        .filter(|run| keep_run(run))
        .count();
    let session_chests = history
        .chests
        .iter()
        .take(tracker.session_chests)
        .filter(|chest| keep_chest(chest))
        .count();
    history.runs.retain(keep_run);
    history.chests.retain(keep_chest);
    let bytes = serde_json::to_vec(&history).map_err(|error| error.to_string())?;
    files
        .write(
            &ConfigPath::new(HISTORY).expect("static DRT history path"),
            &bytes,
        )
        .map_err(|error| error.to_string())?;
    tracker.history = history;
    tracker.session_runs = session_runs;
    tracker.session_chests = session_chests;
    tracker
        .pending
        .retain(|pending| floor.is_some_and(|floor| pending.floor.as_deref() != Some(floor)));
    if tracker
        .finished
        .is_some_and(|id| !tracker.history.runs.iter().any(|run| run.id == id))
    {
        tracker.finished = None;
    }
    tracker.dirty = false;
    Ok(())
}
pub(super) fn money(value: i64, signed: bool) -> String {
    let amount = value.unsigned_abs();
    let value_sign = if value < 0 {
        "-"
    } else if signed && value > 0 {
        "+"
    } else {
        ""
    };
    for (unit, suffix) in [(1_000_000_000, "B"), (1_000_000, "M"), (1_000, "k")] {
        if amount >= unit {
            return format!("{value_sign}{:.1}{suffix}", amount as f64 / unit as f64);
        }
    }
    format!("{value_sign}{amount}")
}

pub(super) fn time(millis: u64) -> String {
    format!("{}:{:02}", millis / 60_000, millis / 1000 % 60)
}

#[derive(Clone, Copy)]
enum HudAction {
    Floor,
    Loot,
    Reset,
    Hide,
}

impl Tracker {
    fn hud_stats(&self) -> overlay_layout::Stats<'_> {
        let filter = self.hud_focus.and_then(|index| FLOORS.get(index)).copied();
        let mut runs = 0u64;
        let mut session_runs = 0u64;
        let mut elapsed = 0u64;
        for (index, run) in self.history.runs.iter().enumerate() {
            if filter.is_none_or(|floor| floor == run.floor) {
                runs += 1;
                if index >= self.session_runs {
                    session_runs += 1;
                    elapsed = elapsed.saturating_add(run.millis);
                }
            }
        }
        let mut profit = Some(0i64);
        let mut session = Some(0i64);
        for (index, chest) in self.history.chests.iter().enumerate() {
            if filter.is_none_or(|floor| chest.floor.as_deref() == Some(floor)) {
                let value = chest.profit();
                profit = profit
                    .zip(value)
                    .map(|(total, value)| total.saturating_add(value));
                if index >= self.session_chests {
                    session = session
                        .zip(value)
                        .map(|(total, value)| total.saturating_add(value));
                }
            }
        }
        let rate = if elapsed > 0 {
            session_runs as f64 * 3_600_000.0 / elapsed as f64
        } else {
            0.0
        };
        overlay_layout::Stats {
            floor: filter.unwrap_or("All"),
            runs,
            session_runs,
            avg: elapsed.checked_div(session_runs).unwrap_or(0),
            rate,
            profit,
            session,
            per_run: session.map(|value| value.checked_div(session_runs as i64).unwrap_or(0)),
            lifetime_per_run: profit.map(|value| value.checked_div(runs as i64).unwrap_or(0)),
            per_hour: session.map(|value| {
                if elapsed > 0 {
                    (value as f64 * 3_600_000.0 / elapsed as f64) as i64
                } else {
                    0
                }
            }),
        }
    }
}

pub(super) fn hud(
    draw: &mut dyn DrawContext,
    settings: &Settings,
    skyblock: bool,
    in_dungeon: bool,
    controls: bool,
) {
    let mut tracker = TRACKER.lock().unwrap();
    tracker.hud_bounds.clear();
    if !settings.hud {
        tracker.hud_hidden = false;
    }
    if !settings.enabled
        || !settings.hud
        || tracker.hud_hidden
        || !skyblock
        || !(in_dungeon
            || settings.hud_always
            || tracker
                .floor
                .as_ref()
                .is_some_and(|floor| floor.starts_with('K')))
    {
        return;
    }
    let layout = overlay_layout::Layout::new(draw, settings.preset, &tracker.hud_stats(), controls);
    let position = position_layout(draw.size(), settings.pos, &layout);
    tracker.hud_bounds = layout.paint(draw, position);
}

fn position_layout(
    [w, h]: [f32; 2],
    [x, y, scale]: [f32; 3],
    layout: &overlay_layout::Layout,
) -> [f32; 3] {
    let scale = scale.min((w * 0.5 / layout.width.max(1.0)).max(HUD_SCALE[0]));
    let x = x.clamp(0.0, (w - layout.width * scale).max(0.0));
    let y = y.clamp(0.0, (h - layout.height * scale).max(0.0));
    [x, y, scale]
}

pub(super) fn draw_move(draw: &mut dyn DrawContext, settings: &Settings) -> [f32; 4] {
    let tracker = TRACKER.lock().unwrap();
    let [width, height] = draw.size();
    let layout = overlay_layout::Layout::new(draw, settings.preset, &tracker.hud_stats(), false);
    let [x, y, scale] = position_layout([width, height], settings.pos, &layout);
    let w = (layout.width * scale).ceil();
    let h = (layout.height * scale).ceil();
    let area = [x - 4.0, y - 4.0, w + 8.0, h + 8.0];
    draw.fill([0.0, 0.0, width, height], 0xe0000000);
    draw.fill(area, 0x22ffffff);
    for edge in [
        [area[0], area[1], area[2], 1.0],
        [area[0], area[1] + area[3] - 1.0, area[2], 1.0],
        [area[0], area[1], 1.0, area[3]],
        [area[0] + area[2] - 1.0, area[1], 1.0, area[3]],
    ] {
        draw.fill(edge, 0x66ffffff);
    }
    layout.paint(draw, [x, y, scale]);
    let instructions = format!(
        "Scroll or press +/- to resize ({:.0}%). Press 0 for 100%.",
        settings.pos[2] * 100.0
    );
    for (index, (label, color)) in [
        ("Drag the DRT tracker to position it.", 0xffffffff),
        (instructions.as_str(), 0xffb6c2df),
        ("Press Enter or Esc to save and exit.", 0xffb6c2df),
    ]
    .into_iter()
    .enumerate()
    {
        let left = ((width - draw.text_width(label)) / 2.0).floor();
        draw.text(label, [left, 24.0 + index as f32 * 14.0], color, true);
    }
    [x, y, w, h]
}

pub(super) fn preview_hud(
    draw: &mut dyn DrawContext,
    [x, y, w, h]: [f32; 4],
    preset: Preset,
    scale: f32,
) {
    let stats = overlay_layout::Stats {
        floor: "M6",
        runs: 26,
        session_runs: 4,
        avg: 169_000,
        rate: 17.6,
        profit: Some(43_700_000),
        session: Some(6_200_000),
        per_run: Some(1_550_000),
        lifetime_per_run: Some(43_700_000 / 26),
        per_hour: Some(36_500_000),
    };
    let layout = overlay_layout::Layout::new(draw, preset, &stats, false);
    let scale = scale
        .min((w - 8.0) / (layout.width + 1.0))
        .min((h - 8.0) / (layout.height + 1.0));
    if scale > 0.0 {
        let dw = ((layout.width + 1.0) * scale).round();
        let dh = ((layout.height + 1.0) * scale).round();
        layout.paint(
            draw,
            [
                x + ((w - dw) / 2.0).floor(),
                y + ((h - dh) / 2.0).floor(),
                scale,
            ],
        );
    }
}
pub(super) fn hud_position([width, height]: [f32; 2], [x, y, scale]: [f32; 3]) -> [f32; 3] {
    let scale = scale.min((width * 0.5 / 120.0).max(HUD_SCALE[0]));
    [
        x.clamp(0.0, (width - 120.0 * scale).max(0.0)),
        y.clamp(0.0, (height - 44.0 * scale).max(0.0)),
        scale,
    ]
}

pub(super) fn click_hud(mouse: [f32; 2]) -> Option<bool> {
    let mut tracker = TRACKER.lock().unwrap();
    let action = tracker
        .hud_bounds
        .iter()
        .find_map(|&([x, y, w, h], action)| {
            (mouse[0] >= x && mouse[0] < x + w && mouse[1] >= y && mouse[1] < y + h)
                .then_some(action)
        })?;
    match action {
        HudAction::Floor => {
            tracker.hud_focus = match tracker.hud_focus {
                None => Some(0),
                Some(index) if index + 1 < FLOORS.len() => Some(index + 1),
                _ => None,
            };
            Some(false)
        }
        HudAction::Reset => {
            tracker.session_runs = tracker.history.runs.len();
            tracker.session_chests = tracker.history.chests.len();
            Some(false)
        }
        HudAction::Hide => {
            tracker.hud_hidden = true;
            Some(false)
        }
        HudAction::Loot => Some(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn croesus_lore_keeps_opened_state_separate_from_advertised_contents() {
        assert!(croesus_page("(2/5) Croesus"));
        assert!(!croesus_page("Catacombs - Floor VII"));
        assert!(offer_menu("Master Catacombs - Floor VII"));
        let lines = [
            "Chest Contents:",
            "Wither Essence x14",
            "Chimera I",
            "Cost:",
            "2.5m Coins",
            "Already Opened!",
            "Click to view chest!",
        ]
        .map(str::to_owned);
        let (loot, opened) = lore_offer(&lines);
        assert!(opened);
        assert_eq!(coin_cost(&lines), Some(2_500_000));
        assert_eq!(
            loot,
            vec![
                loot_line("Wither Essence x14").unwrap(),
                loot_line("Chimera I").unwrap()
            ]
        );
        let (_, opened) = lore_offer(&lines[..5]);
        assert!(!opened);
    }

    #[test]
    fn hud_can_shrink_and_old_positions_are_brought_onto_the_screen() {
        assert_eq!(
            Settings::load(&serde_json::json!({"scale": 0.2})).pos[2],
            0.2
        );
        assert_eq!(
            hud_position([240.0, 130.0], [300.0, 250.0, 2.0]),
            [120.0, 86.0, 1.0]
        );
    }

    #[test]
    fn catacombs_requires_a_completion_and_records_the_official_time_once() {
        let now = Instant::now();
        let mut tracker = Tracker {
            floor: floor_title("Master Catacombs - Floor VII"),
            ..Tracker::default()
        };
        tracker.chat("STARTING IN 5 SECONDS", true, now);
        tracker.chat("Team Score: 305 (S+)", true, now + Duration::from_secs(180));
        assert!(tracker.history.runs.is_empty());
        for line in [
            "☠ Defeated The Wither King in 2m 53s",
            "  > EXTRA STATS <",
            "Team Score: 305 (S+)",
        ] {
            tracker.chat(line, true, now + Duration::from_secs(181));
        }
        assert_eq!(tracker.history.runs.len(), 1);
        assert_eq!(tracker.history.runs[0].floor, "M7");
        assert_eq!(tracker.history.runs[0].millis, 173_000);
        assert_eq!(tracker.history.runs[0].score, Some(305));
    }

    #[test]
    fn kuudra_keeps_the_entry_tier_and_defeating_it_commits_one_run() {
        let now = Instant::now();
        let mut tracker = Tracker::default();
        for line in [
            "A player entered Kuudra's Hollow, Infernal Tier!",
            "You gained 50 reputation for killing this tier of Kuudra!",
            "KUUDRA DOWN!",
            "KUUDRA DEFEATED!",
        ] {
            tracker.chat(line, false, now);
        }
        assert_eq!(tracker.history.runs.len(), 1);
        assert_eq!(tracker.history.runs[0].floor, "K5");
    }

    #[test]
    fn chest_click_alone_is_not_loot_and_confirmation_preserves_history() {
        let now = Instant::now();
        let mut tracker = Tracker {
            clicked: Some(Offer {
                at: now,
                tier: "Bedrock",
                floor: Some("M7".into()),
                run: None,
                cost: Some(1_000_000),
                kismet: false,
                key: false,
                loot: vec![loot_line("Wither Essence x2").unwrap()],
            }),
            ..Tracker::default()
        };
        let market = economy::Market::default();
        let settings = Settings {
            essence: false,
            ..Default::default()
        };
        tracker.flush(&market, &settings, now + Duration::from_secs(1));
        assert!(tracker.history.chests.is_empty());
        for line in [
            "  BEDROCK CHEST REWARDS",
            "    Wither Essence x7",
            "  BEDROCK CHEST REWARDS",
            "    Wither Essence x7",
            "An unrelated message",
            "    Not part of the reward",
        ] {
            tracker.chat(line, false, now + Duration::from_secs(2));
        }
        tracker.flush(&market, &settings, now + Duration::from_secs(6));
        let [chest] = tracker.history.chests.as_slice() else {
            panic!("expected one confirmed chest")
        };
        assert_eq!(chest.floor.as_deref(), Some("M7"));
        assert_eq!(chest.run, None);
        assert_eq!(chest.loot.len(), 1);
        assert_eq!(chest.loot[0].count, 7);
        assert_eq!(chest.profit(), Some(-1_000_000));
        let bytes = serde_json::to_vec(&tracker.history).unwrap();
        assert_eq!(
            serde_json::from_slice::<History>(&bytes).unwrap(),
            tracker.history
        );
    }
}
