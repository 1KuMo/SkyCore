// SPDX-License-Identifier: LGPL-3.0-or-later
//! Local score HUD with NoammAddons 1.3.8 and Stella 1.0.8 calculation modes.
use mod_api::{ClientHost, DrawContext, LevelRef, Text};
use serde_json::Value;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub score: bool,
    pub crypts: bool,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    formula: Formula,
    alert_270: bool,
    alert_300: bool,
    alert_sound: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Formula {
    #[default]
    Noamm,
    Stella,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            score: true,
            crypts: true,
            x: 190.0,
            y: 8.0,
            scale: 1.0,
            formula: Formula::Noamm,
            alert_270: true,
            alert_300: true,
            alert_sound: true,
        }
    }
}
impl Settings {
    pub fn needs_map(&self) -> bool {
        self.enabled && self.formula == Formula::Stella
    }

    pub fn load(root: &Value) -> Self {
        let value = if root["dungeon_score"].is_object() {
            &root["dungeon_score"]
        } else {
            &root["dungeon_hud"]
        };
        let default = Self::default();
        let number = |key: &str, fallback: f32| {
            value[key]
                .as_f64()
                .filter(|n| n.is_finite())
                .map_or(fallback, |n| n as f32)
        };
        Self {
            enabled: value["enabled"].as_bool().unwrap_or(true),
            score: value["score"].as_bool().unwrap_or(true),
            crypts: value["crypts"].as_bool().unwrap_or(true),
            x: number("x", default.x),
            y: number("y", default.y),
            scale: number("scale", 1.0).clamp(0.5, 4.0),
            formula: if value["stella_formula"].as_bool().unwrap_or(false) {
                Formula::Stella
            } else {
                Formula::Noamm
            },
            alert_270: value["alert_270"].as_bool().unwrap_or(true),
            alert_300: value["alert_300"].as_bool().unwrap_or(true),
            alert_sound: value["alert_sound"].as_bool().unwrap_or(true),
        }
    }
}
#[derive(Clone, Copy)]
struct Requirement {
    secrets: f64,
    noamm_limit: u64,
    stella_offset: u64,
    entrance: bool,
    mimic: bool,
}
fn requirement(floor: &str) -> Option<Requirement> {
    let (secrets, noamm_limit, stella_offset) = match floor {
        "E" | "F1" => (0.30, 600, 0),
        "F2" => (0.40, 600, 0),
        "F3" => (0.50, 600, 120),
        "F4" => (0.60, 720, 240),
        "F5" => (0.70, 600, 120),
        "F6" => (0.85, 720, 240),
        "F7" => (1., 840, 360),
        "M1" | "M2" | "M3" | "M4" | "M5" => (1., 480, 0),
        "M6" => (1., 600, 120),
        "M7" => (1., 840, 360),
        _ => return None,
    };
    Some(Requirement {
        secrets,
        noamm_limit,
        stella_offset,
        entrance: floor == "E",
        mimic: matches!(floor, "F6" | "F7" | "M6" | "M7"),
    })
}
fn time_score(seconds: u64, floor: Requirement, formula: Formula) -> u32 {
    match formula {
        Formula::Noamm => {
            let mut over =
                seconds.saturating_sub(floor.noamm_limit) as f32 * 100.0 / floor.noamm_limit as f32;
            let mut deduction = 0.0;
            for (cap, divisor) in [(20.0, 2.0), (20.0, 3.5), (10.0, 4.0), (10.0, 5.0)] {
                deduction += over.min(cap) / divisor;
                over = (over - cap).max(0.0);
            }
            deduction += over / 6.0;
            (100.0 - deduction).max(0.0) as u32
        }
        Formula::Stella => {
            let elapsed = seconds.saturating_sub(floor.stella_offset);
            let time = elapsed as f64;
            let score = match elapsed {
                0..492 => 100.0,
                492..600 => 140.0 - time / 12.0,
                600..840 => 115.0 - time / 24.0,
                840..1140 => 108.0 - time / 30.0,
                1140..3570 => 98.5 - time / 40.0,
                _ => 0.0,
            };
            (score * if floor.entrance { 0.7 } else { 1.0 }) as u32
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct Inputs {
    completed: Option<u32>,
    clear: Option<f64>,
    secrets: Option<f64>,
    crypts: Option<u32>,
    puzzle_penalty: u32,
    unlisted_puzzle_penalty: u32,
    deaths: Option<u32>,
    elapsed: Option<Duration>,
}
fn integer(text: &str) -> Option<u32> {
    let word = text
        .trim()
        .trim_start_matches('(')
        .split(|c: char| !c.is_ascii_digit())
        .next()?;
    word.parse::<u32>().ok().filter(|n| *n <= 100_000)
}
impl Inputs {
    fn read(tab: &str, sidebar: &[String]) -> Self {
        let mut input = Self::default();
        let all = crate::clean_zone_text(&format!("{tab}\n{}", sidebar.join("\n")));
        static LABELS: OnceLock<regex::Regex> = OnceLock::new();
        let labels=LABELS.get_or_init(||regex::Regex::new(
            r"(?m)(?:^|[\s│|])(?:Completed Rooms:\s*(?P<rooms>\d+)|Secrets Found:\s*(?P<secrets>\d+(?:\.\d+)?)%|Crypts:\s*(?P<crypts>\d+)|(?:Team )?Deaths:\s*\(?(?P<deaths>\d+)|Cleared:\s*(?P<clear>\d+(?:\.\d+)?)%)"
        ).unwrap());
        for found in labels.captures_iter(&all) {
            if let Some(value) = found.name("rooms") {
                input.completed = integer(value.as_str());
            }
            if let Some(value) = found.name("crypts") {
                input.crypts = integer(value.as_str());
            }
            if let Some(value) = found.name("deaths") {
                input.deaths = integer(value.as_str());
            }
            let percentage = |value: &str| {
                value
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))
            };
            if let Some(value) = found.name("secrets") {
                input.secrets = percentage(value.as_str());
            }
            if let Some(value) = found.name("clear") {
                input.clear = percentage(value.as_str());
            }
        }
        let mut puzzle_count = 0;
        let mut puzzle_states = std::collections::BTreeMap::new();
        for line in all.lines() {
            let line = line.trim();
            if let Some(total) = line.strip_prefix("Puzzles: (").and_then(integer) {
                puzzle_count = total;
            }
            if let Some((name, state)) = line.split_once(": [")
                && let Some(symbol @ ('✖' | '✦' | '✔')) = state.chars().next()
            {
                puzzle_states.insert(name, symbol);
            }
        }
        let listed = puzzle_states.len() as u32;
        input.puzzle_penalty = 10 * puzzle_states.values().filter(|&&s| s != '✔').count() as u32;
        input.unlisted_puzzle_penalty = 10 * puzzle_count.saturating_sub(listed);
        static TIME: OnceLock<regex::Regex> = OnceLock::new();
        input.elapsed = TIME
            .get_or_init(|| {
                regex::Regex::new(
                    r"(?m)(?:^|\s)Time(?: Elapsed)?:\s*((?:\d+\s*[hms]\s*){1,3}|\d{1,3}:\d{2})",
                )
                .unwrap()
            })
            .captures(&all)
            .and_then(|found| parse_elapsed(found.get(1)?.as_str()));
        input
    }
}
fn parse_elapsed(text: &str) -> Option<Duration> {
    if let Some((minutes, seconds)) = text.trim().split_once(':') {
        let minutes = minutes.parse::<u64>().ok()?;
        let seconds = seconds.parse::<u64>().ok()?;
        return (minutes < 1440 && seconds < 60)
            .then(|| Duration::from_secs(minutes * 60 + seconds));
    }
    let mut rest = text.trim();
    let mut total = 0u64;
    let mut previous = 3601;
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let count = rest[..digits].parse::<u64>().ok()?;
        rest = rest[digits..].trim_start();
        let unit = match rest.as_bytes().first()? {
            b'h' => 3600,
            b'm' => 60,
            b's' => 1,
            _ => return None,
        };
        if unit >= previous {
            return None;
        }
        previous = unit;
        total = total.checked_add(count.checked_mul(unit)?)?;
        if total > 86400 {
            return None;
        }
        rest = rest[1..].trim_start();
    }
    Some(Duration::from_secs(total))
}
#[derive(Default)]
struct Run {
    started: Option<Instant>,
    finished: Option<Instant>,
    watcher_cleared: bool,
    blood_counted: bool,
    deaths: u32,
    paul: bool,
    mimic: bool,
    prince: bool,
    bat: bool,
    mayor_requested: bool,
    final_score: Option<u32>,
    highest: u32,
}
impl Run {
    fn recover_clock(&mut self, input: &Inputs, now: Instant) {
        if self.started.is_none()
            && input.completed.is_some()
            && input.clear.is_some()
            && input.secrets.is_some()
            && let Some(elapsed) = input.elapsed
        {
            // A received run clock is evidence, unlike inventing a start at
            // mod load. Covers a missed Mort line / joining an ongoing clear.
            self.started = now.checked_sub(elapsed);
            self.deaths = self.deaths.max(input.deaths.unwrap_or(0));
        }
    }
    fn chat(&mut self, line: &str, now: Instant) {
        if self.started.is_none()
            && line == "[NPC] Mort: You should find it useful if you get lost."
        {
            self.started = Some(now);
        }
        if self.finished.is_some() {
            return;
        }
        if let Some(value) = line
            .trim_start()
            .strip_prefix("Team Score: ")
            .and_then(|rest| rest.split_once(" ("))
            .filter(|(_, rank)| rank.ends_with(')'))
        {
            if let Ok(score) = value.0.parse::<u32>() {
                if score <= 319 {
                    self.final_score = Some(score);
                    self.finished = Some(now);
                    return;
                }
            }
        }
        if line == "[BOSS] The Watcher: You have proven yourself. You may pass." {
            self.watcher_cleared = true;
        }
        if line.trim_start().starts_with("☠ ") && line.ends_with('.') {
            self.deaths = self.deaths.saturating_add(1);
        }
        let lower = line.to_ascii_lowercase();
        let party = lower
            .strip_prefix("party > ")
            .and_then(|line| line.split_once(": "))
            .map(|(_, message)| message);
        if lower == "charm you charmed a mimic and captured its shard."
            || lower
                .strip_prefix("charm you charmed a mimic and captured ")
                .and_then(|text| text.strip_suffix(" shards from it."))
                .is_some_and(|count| count.parse::<u32>().is_ok())
            || party.is_some_and(|msg| {
                [
                    "mimic dead",
                    "mimic killed",
                    "$skytils-dungeon-score-mimic$",
                    "child destroyed",
                    "mimic obliterated",
                    "mimic exorcised",
                    "mimic destroyed",
                    "mimic annhilated",
                    "breefing killed",
                    "breefing dead",
                ]
                .contains(&msg.trim().trim_end_matches(['!', '.']))
            })
        {
            self.mimic = true;
        }
        if lower == "a prince falls. +1 bonus score"
            || party.is_some_and(|msg| {
                [
                    "prince dead",
                    "prince killed",
                    "prince slain",
                    "$skytils-dungeon-score-prince$",
                ]
                .iter()
                .any(|needle| msg.contains(needle))
            })
        {
            self.prince = true;
        }
        if lower == "a bat has been slain. +1 bonus score"
            || party.is_some_and(|msg| {
                [
                    "bat dead",
                    "bat killed",
                    "bat slain",
                    "$skytils-dungeon-score-bat$",
                ]
                .iter()
                .any(|needle| msg.contains(needle))
            })
        {
            self.bat = true;
        }
    }
    fn calculate(
        &self,
        input: &Inputs,
        floor: Requirement,
        boss: bool,
        now: Instant,
        formula: Formula,
        blood_counted: bool,
    ) -> Option<u32> {
        if self.final_score.is_some() {
            return self.final_score;
        }
        let start = self.started?;
        let rooms = input.completed?;
        let clear = input.clear?;
        let secrets = input.secrets?;
        let total = if clear > 0.0 {
            (rooms as f64 / (clear / 100.) + 0.4).floor() as u32
        } else if formula == Formula::Stella {
            36
        } else {
            return None;
        };
        let extra = u32::from(!blood_counted) + u32::from(!boss);
        let ratio = (rooms + extra).min(total) as f64 / total.max(1) as f64;
        let deaths = match formula {
            Formula::Noamm => self.deaths.max(input.deaths.unwrap_or(0)),
            Formula::Stella => input.deaths.unwrap_or(self.deaths),
        };
        // Noamm subtracts one unconditionally; Stella 1.0.8 keeps its
        // hasSpiritPet default enabled throughout the run.
        let penalty = deaths.saturating_mul(2).saturating_sub(1);
        let elapsed = input
            .elapsed
            .unwrap_or_else(|| now.saturating_duration_since(start));
        let speed = time_score(elapsed.as_secs(), floor, formula);
        let bonus = input.crypts?.min(5)
            + 2 * u32::from(self.mimic && (formula == Formula::Stella || floor.mimic))
            + u32::from(self.prince)
            + u32::from(self.bat)
            + 10 * u32::from(self.paul);
        let (skill, explore) = match formula {
            Formula::Noamm => {
                let skill_rooms = (ratio * 80.0).floor();
                let puzzles = input.puzzle_penalty + input.unlisted_puzzle_penalty;
                let skill = (20.0 + skill_rooms - f64::from(puzzles + penalty)).clamp(20.0, 100.0);
                let explore = (ratio * 60.0).floor()
                    + ((secrets / floor.secrets) / 100.0 * 40.0)
                        .floor()
                        .clamp(0.0, 40.0);
                (skill, explore)
            }
            Formula::Stella => {
                let required = if floor.entrance { 1.0 } else { floor.secrets };
                let skill = (20.0 + ratio * 80.0 - f64::from(input.puzzle_penalty + penalty))
                    .clamp(20.0, 100.0);
                let secrets = (40.0 * ((secrets / 100.0) / required)).clamp(0.0, 40.0);
                (skill, (ratio * 60.0 + secrets).clamp(0.0, 100.0))
            }
        };
        Some((skill + explore + f64::from(speed + bonus)) as u32)
    }
}
struct Worker {
    tx: mpsc::SyncSender<u64>,
    rx: mpsc::Receiver<(u64, bool)>,
}
fn mayor() -> Option<bool> {
    let data = crate::party_finder::get_json(
        "https://api.hypixel.net/v2/resources/skyblock/election",
        256 * 1024,
    )
    .ok()?;
    if data["success"] != true {
        return None;
    }
    Some(
        data["mayor"]["perks"]
            .as_array()?
            .iter()
            .any(|p| p["name"] == "EZPZ")
            || data["mayor"]["minister"]["perk"]["name"] == "EZPZ",
    )
}
fn worker() -> Option<Worker> {
    let (tx, requests) = mpsc::sync_channel(4);
    let (replies, rx) = mpsc::sync_channel(4);
    std::thread::Builder::new()
        .name("skycore-score-bonus".into())
        .spawn(move || {
            let mut cached_mayor: Option<(Instant, bool)> = None;
            while let Ok(epoch) = requests.recv() {
                let value = cached_mayor
                    .filter(|(at, _)| at.elapsed() < Duration::from_secs(300))
                    .map(|(_, value)| value)
                    .or_else(mayor);
                if let Some(value) = value {
                    cached_mayor = Some((Instant::now(), value));
                }
                if replies.send((epoch, value.unwrap_or(false))).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(Worker { tx, rx })
}
#[derive(Default)]
struct State {
    level: Option<LevelRef>,
    epoch: u64,
    run: Run,
    sidebar: Option<(LevelRef, Instant, Vec<String>)>,
    cached_tab: String,
    cached_input: Option<Inputs>,
    #[cfg(test)]
    input_reads: usize,
    score: Option<u32>,
    crypts: Option<u32>,
    worker: Option<Worker>,
    worker_failed: bool,
    latest: Option<Inputs>,
    floor: Option<String>,
    alert: Option<(u32, Instant)>,
    map_marks: Option<(bool, u32)>,
}
fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}
pub fn sidebar(level: LevelRef, lines: &[String]) {
    let mut t = state().lock().unwrap();
    let now = Instant::now();
    if let Some((scope, at, previous)) = &mut t.sidebar
        && *scope == level
        && previous == lines
    {
        *at = now;
    } else {
        t.sidebar = Some((level, now, lines.to_vec()));
        t.cached_input = None;
    }
}
pub fn map_marks(level: LevelRef, (blood, unfinished): (bool, u32)) {
    let mut t = state().lock().unwrap();
    if t.level == Some(level) {
        let blood = blood || t.map_marks.is_some_and(|(previous, _)| previous);
        t.map_marks = Some((blood, unfinished * 10));
    }
}

pub fn chat(line: &str) {
    let mut t = state().lock().unwrap();
    if t.level.is_some() {
        t.run.chat(line, Instant::now());
    }
}
pub fn entity_death(host: &dyn ClientHost, entity: mod_api::EntityRef) {
    let Some(level) = entity.level(host) else {
        return;
    };
    let Some(floor) = crate::dungeon_splits::observed_floor(level)
        .as_deref()
        .and_then(requirement)
    else {
        return;
    };
    if !floor.mimic
        || entity
            .kind(host)
            .is_none_or(|kind| kind.id(host) != "minecraft:zombie")
    {
        return;
    }
    let Some(living) = host.living(entity) else {
        return;
    };
    if living.baby(host) != Some(true) {
        return;
    }
    if [
        mod_api::EquipmentSlot::Head,
        mod_api::EquipmentSlot::Chest,
        mod_api::EquipmentSlot::Legs,
        mod_api::EquipmentSlot::Feet,
    ]
    .iter()
    .any(|slot| living.equipment(host, *slot).is_some())
    {
        return;
    }
    let mut t = state().lock().unwrap();
    if t.level == Some(level) && t.run.started.is_some() && t.run.finished.is_none() {
        t.run.mimic = true;
    }
}
fn milestone(previous: u32, current: u32, settings: &Settings) -> Option<u32> {
    [(300, settings.alert_300), (270, settings.alert_270)]
        .into_iter()
        .find_map(|(threshold, enabled)| {
            (enabled && previous < threshold && current >= threshold).then_some(threshold)
        })
}

impl State {
    fn update_alert(&mut self, now: Instant, settings: &Settings) -> bool {
        let Some(score) = self.score else {
            return false;
        };
        let threshold = milestone(self.run.highest, score, settings);
        self.run.highest = self.run.highest.max(score);
        if settings.enabled
            && let Some(threshold) = threshold
        {
            self.alert = Some((threshold, now));
            return settings.alert_sound;
        }
        false
    }
}

pub fn tick(level: Option<LevelRef>, tab: &str, boss: bool, settings: &Settings) -> bool {
    let now = Instant::now();
    let mut t = state().lock().unwrap();
    if t.level != level {
        t.level = level;
        t.epoch = t.epoch.wrapping_add(1);
        t.run = Run::default();
        t.score = None;
        t.crypts = None;
        t.latest = None;
        t.cached_input = None;
        t.floor = None;
        t.alert = None;
        t.map_marks = None;
    }
    let replies = t
        .worker
        .as_ref()
        .map(|w| w.rx.try_iter().collect::<Vec<_>>())
        .unwrap_or_default();
    for (epoch, has_paul) in replies {
        if epoch == t.epoch {
            t.run.paul = has_paul;
        }
    }
    let Some(level) = level else {
        return false;
    };
    let Some((_, _, lines)) = t
        .sidebar
        .as_ref()
        .filter(|(scope, at, _)| *scope == level && at.elapsed() < Duration::from_secs(2))
    else {
        t.score = t.run.final_score;
        t.crypts = None;
        return t.update_alert(now, settings);
    };
    let mut input = if let Some(input) = t.cached_input.filter(|_| t.cached_tab == tab) {
        input
    } else {
        let input = Inputs::read(tab, lines);
        #[cfg(test)]
        {
            t.input_reads += 1;
        }
        t.cached_tab.clear();
        t.cached_tab.push_str(tab);
        t.cached_input = Some(input);
        input
    };
    t.run.recover_clock(&input, now);
    let clear_changed = t.latest.is_some_and(|last| {
        last.clear
            .zip(input.clear)
            .is_some_and(|(previous, current)| current != previous)
    });
    t.run.blood_counted |= t.run.watcher_cleared && clear_changed;
    let mut blood_counted = t.run.blood_counted;
    if settings.formula == Formula::Stella
        && let Some((blood, penalty)) = t.map_marks
    {
        blood_counted = blood;
        input.puzzle_penalty = penalty;
    }
    t.crypts = input.crypts;
    t.floor = crate::dungeon_splits::observed_floor(level);
    t.score = t.run.final_score.or_else(|| {
        t.floor.as_deref().and_then(requirement).and_then(|floor| {
            t.run
                .calculate(&input, floor, boss, now, settings.formula, blood_counted)
        })
    });
    t.latest = Some(input);
    let play_alert = t.update_alert(now, settings);
    if !settings.enabled || t.run.started.is_none() {
        return play_alert;
    }
    if t.worker.is_none() && !t.worker_failed {
        t.worker = worker();
        t.worker_failed = t.worker.is_none();
    }
    if !t.run.mayor_requested
        && let Some(worker) = &t.worker
    {
        t.run.mayor_requested = worker.tx.try_send(t.epoch).is_ok();
    }
    play_alert
}

pub fn play_alert(host: &mut dyn ClientHost, settings: &Settings) {
    let (sound, repeats) = match settings.formula {
        Formula::Noamm => (
            mod_api::SoundPlay::ui("minecraft:entity.experience_orb.pickup")
                .with_volume(0.25)
                .with_pitch(0.5),
            2,
        ),
        Formula::Stella => (
            mod_api::SoundPlay::ui("minecraft:block.note_block.pling"),
            1,
        ),
    };
    for delay in 0..repeats {
        let _ = host.play_local_sound(&sound, delay * 2);
    }
}
pub fn debug() -> String {
    let t = state().lock().unwrap();
    format!(
        "live_dungeon_score: floor={:?} started={} final={:?} score={:?} inputs={:?}\n",
        t.floor,
        t.run.started.is_some(),
        t.run.final_score,
        t.score,
        t.latest
    )
}
fn rank(score: u32) -> (&'static str, u32) {
    match score {
        0..100 => ("D", 14424602),
        100..160 => ("C", 0x4141ff),
        160..230 => ("B", 8375321),
        230..270 => ("A", 8339378),
        270..300 => ("S", 15852114),
        _ => ("S+", 15852114),
    }
}
fn score_text(score: Option<u32>) -> Text {
    let mut text = Text::literal("Score : ");
    if let Some(score) = score {
        let (rank, color) = rank(score);
        let mut value = Text::literal(format!("{score:03}"));
        value.style.color = Some(format!("#{color:06x}"));
        if score >= 300 {
            value.style.bold = Some(true);
        }
        let mut grade = Text::literal(format!(" ({rank})"));
        grade.style.color = Some("gray".into());
        text.children.extend([value, grade]);
    } else {
        text.children.push(Text::literal("—"));
    }
    text
}
pub fn render(draw: &mut dyn DrawContext, settings: &Settings) {
    if !settings.enabled {
        return;
    }
    let t = state().lock().unwrap();
    if t.level.is_none() {
        return;
    }
    if let Some((score, at)) = t.alert
        && at.elapsed() < Duration::from_secs(2)
        && (if score == 300 {
            settings.alert_300
        } else {
            settings.alert_270
        })
    {
        let title = format!("{score} Score!");
        let [w, h] = draw.size();
        let scale = 2.5;
        let x = (w - draw.text_width(&title) * scale) * 0.5;
        let _ = draw.gui_paint(&[
            mod_api::GuiDraw::Push(vec![
                mod_api::client::hud_layout::PoseOp::Translate(x.max(0.0), h * 0.35),
                mod_api::client::hud_layout::PoseOp::Scale(scale, scale),
            ]),
            mod_api::GuiDraw::Text {
                text: Text::literal(title),
                x: 0,
                y: 0,
                color: if score == 300 { 0xffff5555 } else { 0xffffff55 },
                shadow: true,
            },
            mod_api::GuiDraw::Pop,
        ]);
    }
    let mut commands = Vec::new();
    let mut row = 0;
    if settings.score {
        commands.push(mod_api::GuiDraw::Text {
            text: score_text(t.score),
            x: settings.x.round() as i32,
            y: settings.y.round() as i32,
            color: 0xffffffff,
            shadow: true,
        });
        row += 12;
    }
    if settings.crypts {
        commands.push(mod_api::GuiDraw::Text {
            text: Text::literal(format!(
                "Crypts : {}",
                t.crypts.map_or("—".into(), |n| n.to_string())
            )),
            x: settings.x.round() as i32,
            y: settings.y.round() as i32 + row,
            color: 0xffffffff,
            shadow: true,
        });
    }
    // Each gui_paint is self-contained; keep pose and texts in one call.
    let x = settings.x;
    let y = settings.y;
    for command in &mut commands {
        if let mod_api::GuiDraw::Text { x: xx, y: yy, .. } = command {
            *xx -= x.round() as i32;
            *yy -= y.round() as i32;
        }
    }
    let mut paints = vec![mod_api::GuiDraw::Push(vec![
        mod_api::client::hud_layout::PoseOp::Translate(x, y),
        mod_api::client::hud_layout::PoseOp::Scale(settings.scale, settings.scale),
    ])];
    paints.extend(commands);
    paints.push(mod_api::GuiDraw::Pop);
    let _ = draw.gui_paint(&paints);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_reuses_parsed_inputs_until_tab_sidebar_or_world_changes() {
        let level = |epoch| {
            LevelRef::new(
                mod_api::WorldEpoch::new(epoch),
                mod_api::DimensionKey::OVERWORLD,
            )
        };
        let settings = Settings {
            enabled: false,
            ..Settings::default()
        };
        let lines =
            ["The Catacombs (F7)", "Cleared: 80%", "Time Elapsed: 1m 23s"].map(str::to_owned);
        let tab = "Completed Rooms: 20  Secrets Found: 50.0%  Crypts: 4";
        let updated_tab = "Completed Rooms: 20  Secrets Found: 50.0%  Crypts: 5";
        let check = |level, tab, reads, crypts| {
            tick(Some(level), tab, false, &settings);
            let t = state().lock().unwrap();
            assert_eq!(t.input_reads, reads);
            assert_eq!(t.crypts, crypts);
            assert_eq!(t.score.is_some(), crypts.is_some());
            t.score
        };

        *state().lock().unwrap() = State::default();
        crate::dungeon_splits::observe_sidebar(level(1), &lines);
        sidebar(level(1), &lines);
        let initial_score = check(level(1), tab, 1, Some(4));
        state().lock().unwrap().sidebar.as_mut().unwrap().1 -= Duration::from_secs(3);
        check(level(1), tab, 1, None);
        sidebar(level(1), &lines);
        assert_eq!(check(level(1), tab, 1, Some(4)), initial_score);
        assert!(check(level(1), updated_tab, 2, Some(5)) > initial_score);

        let mut changed_lines = lines.clone();
        changed_lines[1] = "Cleared: 90%".into();
        sidebar(level(1), &changed_lines);
        check(level(1), updated_tab, 3, Some(5));
        check(level(2), updated_tab, 3, None);
        crate::dungeon_splits::observe_sidebar(level(2), &changed_lines);
        sidebar(level(2), &changed_lines);
        check(level(2), updated_tab, 4, Some(5));

        *state().lock().unwrap() = State::default();
        crate::dungeon_splits::observe_sidebar(level(2), &[]);
    }
    #[test]
    fn colored_flattened_live_updates_change_the_score_without_receiving_morts_message() {
        let now = Instant::now();
        let before = Inputs::read(
            "Stats  Completed Rooms: 20  Secrets Found: 50.0%  Crypts: 4",
            &[
                "§aCleared: §f80% §7(B)".into(),
                "Time Elapsed: 1m 23s".into(),
            ],
        );
        let mut run = Run::default();
        run.recover_clock(&before, now);
        assert!(run.started.is_some());
        assert_eq!(
            run.calculate(
                &before,
                requirement("F7").unwrap(),
                false,
                now,
                Formula::Noamm,
                false,
            ),
            Some(266)
        );
        let after = Inputs::read(
            "Completed Rooms: 25\nSecrets Found: 100.0% (all)\nCrypts: 5",
            &["§aCleared: §f100%".into(), "Time Elapsed: 1m 24s".into()],
        );
        run.recover_clock(&after, now + Duration::from_secs(1));
        assert_eq!(
            run.calculate(
                &after,
                requirement("F7").unwrap(),
                false,
                now + Duration::from_secs(1),
                Formula::Noamm,
                false,
            ),
            Some(305)
        );
        assert_eq!(after.crypts, Some(5));
    }
    #[test]
    fn elapsed_clock_recovers_only_from_real_progress_and_valid_durations() {
        assert_eq!(parse_elapsed("1h 2m 3s"), Some(Duration::from_secs(3723)));
        assert_eq!(parse_elapsed("02:03"), Some(Duration::from_secs(123)));
        assert_eq!(parse_elapsed("1m23s"), Some(Duration::from_secs(83)));
        assert_eq!(parse_elapsed("1m 1m"), None);
        assert_eq!(parse_elapsed("02:80"), None);
        let mut run = Run::default();
        run.recover_clock(
            &Inputs {
                elapsed: Some(Duration::from_secs(12)),
                ..Inputs::default()
            },
            Instant::now(),
        );
        assert!(run.started.is_none());
    }
    #[test]
    fn score_clock_accepts_morts_start_and_final_server_score_wins() {
        let now = Instant::now();
        let mut run = Run::default();
        run.chat(
            "[NPC] Mort: Here, I found this map when I first entered the dungeon.",
            now,
        );
        assert!(run.started.is_none());
        run.chat(
            "[NPC] Mort: You should find it useful if you get lost.",
            now + Duration::from_secs(2),
        );
        assert_eq!(run.started, Some(now + Duration::from_secs(2)));
        run.chat(
            " ☠ You were killed by a trap.",
            now + Duration::from_secs(3),
        );
        assert_eq!(run.deaths, 1);
        run.chat("     Team Score: 301 (S+)", now + Duration::from_secs(100));
        assert_eq!(
            run.calculate(
                &Inputs::default(),
                requirement("F7").unwrap(),
                true,
                now + Duration::from_secs(500),
                Formula::Noamm,
                true,
            ),
            Some(301)
        );
    }
    #[test]
    fn score_progresses_and_current_rank_can_fall_after_deaths() {
        let now = Instant::now();
        let mut run = Run {
            started: Some(now),
            ..Run::default()
        };
        let mut input = Inputs {
            completed: Some(20),
            clear: Some(80.),
            secrets: Some(50.),
            crypts: Some(5),
            ..Inputs::default()
        };
        // 22/25 projected rooms: skill 90, explore 52+20, time 100, crypts 5.
        assert_eq!(
            run.calculate(
                &input,
                requirement("F7").unwrap(),
                false,
                now,
                Formula::Noamm,
                false,
            ),
            Some(267)
        );
        assert_eq!(
            run.calculate(
                &input,
                requirement("F7").unwrap(),
                false,
                now,
                Formula::Stella,
                false,
            ),
            Some(268)
        );
        input.completed = Some(25);
        input.clear = Some(100.);
        input.secrets = Some(100.);
        assert_eq!(
            run.calculate(
                &input,
                requirement("F7").unwrap(),
                false,
                now,
                Formula::Noamm,
                false,
            ),
            Some(305)
        );
        run.deaths = 5;
        assert_eq!(
            run.calculate(
                &input,
                requirement("F7").unwrap(),
                false,
                now,
                Formula::Noamm,
                false,
            ),
            Some(296)
        );
        assert_eq!(
            run.calculate(
                &input,
                requirement("F7").unwrap(),
                false,
                now,
                Formula::Stella,
                false,
            ),
            Some(296)
        );
        assert_eq!(score_text(Some(296)).plain(), "Score : 296 (S)");
    }
    #[test]
    fn tab_updates_crypts_puzzles_and_decimal_secrets_without_inventing_missing_data() {
        let input = Inputs::read(
            "Completed Rooms: 20\nSecrets Found: 55.5%\nCrypts: 4\nPuzzles: (2)\nBlaze: [✖]\nWater Board: [✔]\nDeaths: (2)",
            &["Cleared: 80% (B)".into()],
        );
        assert_eq!(input.crypts, Some(4));
        assert_eq!(input.secrets, Some(55.5));
        assert_eq!(input.puzzle_penalty, 10);
        assert_eq!(input.unlisted_puzzle_penalty, 0);
        assert_eq!(input.deaths, Some(2));
        let incomplete = Inputs::read("Puzzles: (3)\nBlaze: [✔]\nBlaze: [✔]", &[]);
        assert_eq!(incomplete.puzzle_penalty, 0);
        assert_eq!(incomplete.unlisted_puzzle_penalty, 20);
        assert_eq!(Inputs::read("", &[]).crypts, None);
        assert_eq!(score_text(None).plain(), "Score : —");
    }
    #[test]
    fn noamm_and_stella_use_different_entrance_and_speed_rules() {
        let now = Instant::now();
        let run = Run {
            started: Some(now),
            ..Run::default()
        };
        let input = Inputs {
            completed: Some(10),
            clear: Some(100.),
            secrets: Some(30.),
            crypts: Some(5),
            ..Inputs::default()
        };
        assert_eq!(
            run.calculate(
                &input,
                requirement("E").unwrap(),
                false,
                now,
                Formula::Noamm,
                false,
            ),
            Some(305)
        );
        assert_eq!(
            run.calculate(
                &input,
                requirement("E").unwrap(),
                false,
                now,
                Formula::Stella,
                false,
            ),
            Some(247)
        );
        let f7 = requirement("F7").unwrap();
        for (elapsed, noamm, stella) in [
            (840, 100, 100),
            (852, 99, 99),
            (1008, 90, 88),
            (1176, 84, 81),
            (1260, 81, 78),
            (1344, 79, 75),
            (100_000, 0, 0),
        ] {
            assert_eq!(time_score(elapsed, f7, Formula::Noamm), noamm);
            assert_eq!(time_score(elapsed, f7, Formula::Stella), stella);
        }
    }

    #[test]
    fn alert_uses_highest_new_threshold_and_respects_toggles() {
        let mut settings = Settings::default();
        assert_eq!(milestone(269, 270, &settings), Some(270));
        assert_eq!(milestone(269, 306, &settings), Some(300));
        assert_eq!(milestone(306, 302, &settings), None);
        settings.alert_300 = false;
        assert_eq!(milestone(269, 306, &settings), Some(270));
    }

    #[test]
    fn a_mimic_question_is_not_a_kill_report() {
        let now = Instant::now();
        let mut run = Run::default();
        run.chat("Party > [MVP+] Alex: Mimic dead?", now);
        assert!(!run.mimic);
        run.chat("Party > [MVP+] Alex: Mimic dead!", now);
        assert!(run.mimic);
    }
}
