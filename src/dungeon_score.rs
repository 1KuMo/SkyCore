// SPDX-License-Identifier: LGPL-3.0-or-later
//! Skyblocker 6.12.0-beta.2 DungeonScore / DungeonScoreHUD adaptation.
//! Passive inputs only; no score announcements or party commands.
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
        }
    }
}
impl Settings {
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
        }
    }
}
#[derive(Clone, Copy)]
struct Requirement {
    secrets: f64,
    seconds: u64,
    entrance: bool,
    mimic: bool,
}
fn requirement(floor: &str) -> Option<Requirement> {
    let (secrets, seconds) = match floor {
        "E" => (30., 1200),
        "F1" => (30., 600),
        "F2" => (40., 600),
        "F3" => (50., 600),
        "F4" => (60., 720),
        "F5" => (70., 600),
        "F6" => (85., 720),
        "F7" => (100., 840),
        "M1" | "M2" | "M3" | "M4" | "M5" => (100., 480),
        "M6" => (100., 600),
        "M7" => (100., 840),
        _ => return None,
    };
    Some(Requirement {
        secrets,
        seconds,
        entrance: floor == "E",
        mimic: matches!(floor, "F6" | "F7" | "M6" | "M7"),
    })
}
fn time_score(seconds: u64, limit: u64) -> i32 {
    if seconds < limit {
        return 100;
    }
    let past = (seconds - limit) as f64 / limit as f64 * 100.;
    let penalty = if past < 20. {
        (past as i32 / 2) as f64
    } else if past < 40. {
        10. + (past - 20.) / 4.
    } else if past < 50. {
        15. + (past - 40.) / 5.
    } else if past < 60. {
        17. + (past - 50.) / 6.
    } else {
        18.666666666666668 + (past - 60.) / 7.
    };
    (100 - penalty as i32).clamp(0, 100)
}
#[derive(Clone, Copy, Debug, Default)]
struct Inputs {
    completed: Option<u32>,
    clear: Option<f64>,
    secrets: Option<f64>,
    crypts: Option<u32>,
    puzzle_penalty: u32,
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
            r"(?m)(?:^|[\s│|])(?:Completed Rooms:\s*(?P<rooms>\d+)|Secrets Found:\s*(?P<secrets>\d+(?:\.\d+)?)%|Crypts:\s*(?P<crypts>\d+)|Deaths:\s*\(?(?P<deaths>\d+)|Cleared:\s*(?P<clear>\d+(?:\.\d+)?)%)"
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
        for line in all.lines() {
            let line = line.trim();
            if let Some((_, state)) = line.split_once(": [") {
                if state.starts_with("✖]") || state.starts_with("✦]") {
                    input.puzzle_penalty += 10;
                }
            }
        }
        static TIME: OnceLock<regex::Regex> = OnceLock::new();
        input.elapsed = TIME
            .get_or_init(|| {
                regex::Regex::new(
                    r"(?m)(?:^|\s)Time Elapsed:\s*((?:\d+\s*[hms]\s*){1,3}|\d{1,3}:\d{2})",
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
    watcher: Option<Instant>,
    deaths: u32,
    first_death: Option<String>,
    spirit: bool,
    paul: bool,
    mimic: bool,
    prince: bool,
    bat: bool,
    mayor_requested: bool,
    spirit_requested: bool,
    final_score: Option<u32>,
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
            self.deaths = input.deaths.unwrap_or(0);
        }
    }
    fn chat(&mut self, line: &str, local: &str, now: Instant) {
        if self.started.is_none()
            && line == "[NPC] Mort: You should find it useful if you get lost."
        {
            self.started = Some(now);
        }
        if self.started.is_none() || self.finished.is_some() {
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
            self.watcher = Some(now + Duration::from_millis(5500));
        }
        if let Some(rest) = line.strip_prefix(" ☠ ") {
            if let Some((name, _)) = rest.split_once(' ') {
                self.deaths = self.deaths.saturating_add(1);
                if self.deaths == 1 {
                    self.first_death = Some(if name == "You" {
                        local.to_owned()
                    } else {
                        name.to_owned()
                    });
                }
            }
        }
        if [
            "Mimic dead!",
            "Mimic dead",
            "Mimic Killed!",
            "$SKYTILS-DUNGEON-SCORE-MIMIC$",
        ]
        .iter()
        .any(|s| line.ends_with(s))
        {
            self.mimic = true;
        }
        if line == "A Prince falls. +1 Bonus Score"
            || line.ends_with("Prince dead!")
            || line.ends_with("Prince dead")
            || line.ends_with("Prince Killed!")
        {
            self.prince = true;
        }
        if line == "A Bat has been slain. +1 Bonus Score"
            || line.ends_with("Bat dead!")
            || line.ends_with("Bat dead")
            || line.ends_with("Bat Killed!")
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
    ) -> Option<u32> {
        if self.final_score.is_some() {
            return self.final_score;
        }
        let start = self.started?;
        let rooms = input.completed?;
        let clear = input.clear?;
        let secrets = input.secrets?;
        // Skyblocker infers total room count from clear%; no map prediction.
        // At 0/0 the Java code yields a zero room contribution.
        let total = if clear > 0.0 {
            (rooms as f64 / (clear / 100.)).round() as u32
        } else {
            0
        };
        let blood = self.watcher.is_some_and(|at| now >= at);
        let extra = if !blood {
            if floor.entrance { 1 } else { 2 }
        } else if !boss && !floor.entrance {
            1
        } else {
            0
        };
        let ratio = if total > 0 {
            (rooms + extra) as f64 / total as f64
        } else {
            0.
        };
        let deaths = self.deaths.max(input.deaths.unwrap_or(0));
        let penalty = deaths
            .saturating_mul(2)
            .saturating_sub(u32::from(self.spirit));
        let skill = 20
            + ((80. * ratio) as i32)
                .clamp(0, 80)
                .saturating_sub(input.puzzle_penalty as i32)
                .saturating_sub(penalty as i32)
                .clamp(0, 80);
        let explore = ((60. * ratio) as i32).clamp(0, 60)
            + ((40. * secrets.min(floor.secrets) / floor.secrets) as i32).clamp(0, 40);
        let elapsed = self
            .finished
            .unwrap_or(now)
            .saturating_duration_since(start)
            .as_secs();
        let speed = time_score(elapsed, floor.seconds);
        let bonus = if self.paul { 10 } else { 0 }
            + input.crypts?.min(5) as i32
            + if self.mimic || (secrets >= 100. && floor.mimic) {
                2
            } else {
                0
            }
            + i32::from(self.prince)
            + i32::from(self.bat);
        Some(
            [skill, explore, speed, bonus]
                .into_iter()
                .map(|n| {
                    if floor.entrance {
                        (n as f32 * 0.7).round() as u32
                    } else {
                        n as u32
                    }
                })
                .sum(),
        )
    }
}
enum Query {
    Mayor(u64),
    Spirit(u64, String),
}
enum Reply {
    Mayor(u64, bool),
    Spirit(u64, bool),
}
struct Worker {
    tx: mpsc::SyncSender<Query>,
    rx: mpsc::Receiver<Reply>,
}
fn spirit(name: &str) -> Option<bool> {
    if name.is_empty()
        || name.len() > 16
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return None;
    }
    let identity = crate::party_finder::get_json(
        &format!("https://api.minecraftservices.com/minecraft/profile/lookup/name/{name}"),
        16 * 1024,
    )
    .ok()?;
    let id = identity["id"]
        .as_str()
        .filter(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let data = crate::party_finder::get_json(
        &format!("https://api.odtheking.com/hypixel/get/{id}"),
        8 * 1024 * 1024,
    )
    .ok()?;
    let profiles = data["profiles"].as_array()?;
    let selected = profiles
        .iter()
        .filter(|p| p["selected"].as_bool() == Some(true))
        .collect::<Vec<_>>();
    if selected.len() != 1 {
        return None;
    }
    let pets = selected[0]["members"][id]["pets_data"]["pets"].as_array()?;
    Some(
        pets.iter()
            .any(|p| p["type"] == "SPIRIT" && p["tier"] == "LEGENDARY"),
    )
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
    let (tx, requests) = mpsc::sync_channel::<Query>(4);
    let (replies, rx) = mpsc::sync_channel(4);
    std::thread::Builder::new()
        .name("skycore-score-bonus".into())
        .spawn(move || {
            let mut cached_mayor: Option<(Instant, bool)> = None;
            while let Ok(query) = requests.recv() {
                let reply = match query {
                    Query::Mayor(epoch) => {
                        let value = cached_mayor
                            .filter(|(at, _)| at.elapsed() < Duration::from_secs(300))
                            .map(|(_, value)| value)
                            .or_else(mayor);
                        if let Some(value) = value {
                            cached_mayor = Some((Instant::now(), value));
                        }
                        Reply::Mayor(epoch, value.unwrap_or(false))
                    }
                    Query::Spirit(epoch, name) => {
                        Reply::Spirit(epoch, spirit(&name).unwrap_or(false))
                    }
                };
                if replies.send(reply).is_err() {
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
pub fn chat(line: &str, local: &str) {
    let mut t = state().lock().unwrap();
    if t.level.is_some() {
        t.run.chat(line, local, Instant::now());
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
pub fn tick(level: Option<LevelRef>, tab: &str, boss: bool, settings: &Settings) {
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
    }
    let replies = t
        .worker
        .as_ref()
        .map(|w| w.rx.try_iter().collect::<Vec<_>>())
        .unwrap_or_default();
    for reply in replies {
        match reply {
            Reply::Mayor(epoch, value) if epoch == t.epoch => t.run.paul = value,
            Reply::Spirit(epoch, value) if epoch == t.epoch => t.run.spirit = value,
            _ => {}
        }
    }
    let Some(level) = level else {
        return;
    };
    let Some((_, _, lines)) = t
        .sidebar
        .as_ref()
        .filter(|(scope, at, _)| *scope == level && at.elapsed() < Duration::from_secs(2))
    else {
        t.score = None;
        t.crypts = None;
        return;
    };
    let input = if let Some(input) = t.cached_input.filter(|_| t.cached_tab == tab) {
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
    t.crypts = input.crypts;
    t.floor = crate::dungeon_splits::observed_floor(level);
    t.score = t
        .floor
        .as_deref()
        .and_then(requirement)
        .and_then(|floor| t.run.calculate(&input, floor, boss, now));
    t.latest = Some(input);
    if !settings.enabled || !settings.score || t.run.started.is_none() {
        return;
    }
    if t.worker.is_none() && !t.worker_failed {
        t.worker = worker();
        t.worker_failed = t.worker.is_none();
    }
    if let Some(worker) = &t.worker {
        let epoch = t.epoch;
        let mayor_sent = !t.run.mayor_requested && worker.tx.try_send(Query::Mayor(epoch)).is_ok();
        let spirit_sent = if !t.run.spirit_requested {
            t.run.first_death.as_ref().is_some_and(|name| {
                worker
                    .tx
                    .try_send(Query::Spirit(epoch, name.clone()))
                    .is_ok()
            })
        } else {
            false
        };
        t.run.mayor_requested |= mayor_sent;
        t.run.spirit_requested |= spirit_sent;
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
            run.calculate(&before, requirement("F7").unwrap(), false, now),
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
                now + Duration::from_secs(1)
            ),
            Some(307)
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
    fn score_start_is_skyblockers_later_mort_event_and_final_server_score_wins() {
        let now = Instant::now();
        let mut run = Run::default();
        run.chat(
            "[NPC] Mort: Here, I found this map when I first entered the dungeon.",
            "Tester",
            now,
        );
        assert!(run.started.is_none());
        run.chat(
            "[NPC] Mort: You should find it useful if you get lost.",
            "Tester",
            now + Duration::from_secs(2),
        );
        assert_eq!(run.started, Some(now + Duration::from_secs(2)));
        run.chat(
            " ☠ You were killed by a trap.",
            "Tester",
            now + Duration::from_secs(3),
        );
        assert_eq!(run.first_death.as_deref(), Some("Tester"));
        run.chat(
            "     Team Score: 301 (S+)",
            "Tester",
            now + Duration::from_secs(100),
        );
        assert_eq!(
            run.calculate(
                &Inputs::default(),
                requirement("F7").unwrap(),
                true,
                now + Duration::from_secs(500)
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
            run.calculate(&input, requirement("F7").unwrap(), false, now),
            Some(267)
        );
        input.completed = Some(25);
        input.clear = Some(100.);
        input.secrets = Some(100.);
        assert_eq!(
            run.calculate(&input, requirement("F7").unwrap(), false, now),
            Some(307)
        );
        run.deaths = 5;
        assert_eq!(
            run.calculate(&input, requirement("F7").unwrap(), false, now),
            Some(297)
        );
        assert_eq!(score_text(Some(297)).plain(), "Score : 297 (S)");
        run.spirit = true;
        assert_eq!(
            run.calculate(&input, requirement("F7").unwrap(), false, now),
            Some(298)
        );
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
        assert_eq!(input.deaths, Some(2));
        assert_eq!(Inputs::read("", &[]).crypts, None);
        assert_eq!(score_text(None).plain(), "Score : —");
    }
    #[test]
    fn entrance_rounds_each_component_and_speed_uses_skyblocker_breakpoints() {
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
            run.calculate(&input, requirement("E").unwrap(), false, now),
            Some(214)
        );
        assert_eq!(time_score(840, 840), 100);
        assert_eq!(time_score(1008, 840), 90);
        assert_eq!(time_score(1176, 840), 85);
        assert_eq!(time_score(1260, 840), 83);
        assert_eq!(time_score(1344, 840), 82);
        assert_eq!(time_score(100_000, 840), 0);
    }
}
