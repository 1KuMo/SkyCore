//! Native adaptation of Noamm 1.3.7-legit's AutoRequeue and reinvite/DT tracking.
//! Explicitly requested exception to passive dungeon observers: only social
//! invites and the configured queue command may be emitted. Never disband/kick.
use mod_api::{ClientHost, LevelRef, Text};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub commands: bool,
    pub reinvite: bool,
    pub downtime: bool,
    pub leader_only: bool,
    pub auto_requeue: bool,
    pub check_party: bool,
    pub minimum: usize,
    pub delay: u64,
    pub feedback: bool,
    pub instance_requeue: bool,
}
impl Settings {
    pub fn load(v: &Value) -> Self {
        let b = |k: &str, d| v[k].as_bool().unwrap_or(d);
        Self {
            enabled: b("enabled", true),
            commands: b("party_commands", true),
            reinvite: b("reinvite", true),
            downtime: b("downtime", true),
            leader_only: b("leader_only", false),
            auto_requeue: b("auto_requeue", true),
            check_party: b("check_party", true),
            minimum: v["minimum_party_size"]
                .as_f64()
                .filter(|n| n.is_finite())
                .unwrap_or(5.0)
                .clamp(1.0, 5.0) as usize,
            delay: v["delay_seconds"]
                .as_f64()
                .filter(|n| n.is_finite())
                .unwrap_or(1.0)
                .clamp(1.0, 10.0) as u64,
            feedback: b("feedback", true),
            instance_requeue: b("instance_requeue", false),
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}
struct Listing {
    at: Instant,
    count: usize,
    members: BTreeSet<String>,
    leader: Option<String>,
    moderators: BTreeSet<String>,
}
#[derive(Clone)]
struct Queue {
    at: Instant,
    level: LevelRef,
    floor: u8,
    master: bool,
}
#[derive(Default)]
struct Tracker {
    level: Option<LevelRef>,
    local: String,
    members: BTreeSet<String>,
    leader: Option<String>,
    moderators: BTreeSet<String>,
    known: bool,
    listing: Option<Listing>,
    former: BTreeSet<String>,
    reinvites: BTreeMap<String, Instant>,
    downtime: BTreeMap<String, String>,
    queue: Option<Queue>,
    run_ended: bool,
    roster_requested: bool,
    outgoing: VecDeque<(Instant, String)>,
    feedback: VecDeque<(Instant, String)>,
}
fn state() -> &'static Mutex<Tracker> {
    static STATE: OnceLock<Mutex<Tracker>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Tracker::default()))
}
fn captures(pattern: &str, text: &str) -> Option<Vec<String>> {
    // Few fixed patterns; compiled once per unique pattern.
    static REGEX: OnceLock<Mutex<BTreeMap<String, regex::Regex>>> = OnceLock::new();
    let mut patterns = REGEX
        .get_or_init(|| Mutex::new(BTreeMap::new()))
        .lock()
        .unwrap();
    if !patterns.contains_key(pattern) {
        patterns.insert(pattern.into(), regex::Regex::new(pattern).ok()?);
    }
    let captures = patterns[pattern].captures(text)?;
    Some(
        captures
            .iter()
            .skip(1)
            .map(|m| m.map_or("", |m| m.as_str()).to_owned())
            .collect(),
    )
}
fn names(text: &str) -> BTreeSet<String> {
    text.split_whitespace()
        .filter(|s| !s.starts_with('['))
        .filter_map(|s| {
            let s = s.trim_end_matches(['●', '○']);
            (!s.is_empty()
                && s.len() <= 16
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
            .then(|| s.to_ascii_lowercase())
        })
        .collect()
}
fn end_floor(line: &str) -> Option<(u8, bool)> {
    let c = captures(
        r"^\s*(Master Mode)? ?(?:The)? Catacombs - (?:Floor (I|II|III|IV|V|VI|VII)|Entrance)$",
        line,
    )?;
    let floor = match c[1].as_str() {
        "" => 0,
        "I" => 1,
        "II" => 2,
        "III" => 3,
        "IV" => 4,
        "V" => 5,
        "VI" => 6,
        "VII" => 7,
        _ => return None,
    };
    Some((floor, !c[0].is_empty()))
}
fn queue_command(floor: u8, master: bool, instance: bool) -> Option<String> {
    if instance {
        return Some("/instancerequeue".into());
    }
    let name = *[
        "ENTRANCE", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN",
    ]
    .get(floor as usize)?;
    Some(format!(
        "/joininstance {}CATACOMBS{}_{}",
        if master { "MASTER_" } else { "" },
        if floor > 0 { "_FLOOR" } else { "" },
        name
    ))
}
impl Tracker {
    fn is_leader(&self) -> bool {
        !self.local.is_empty() && self.known && self.leader.as_deref() == Some(self.local.as_str())
    }
    fn can_invite(&self) -> bool {
        self.is_leader() || self.known && self.moderators.contains(&self.local)
    }
    fn feedback(&mut self, settings: &Settings, message: impl Into<String>, now: Instant) {
        if settings.feedback && self.feedback.len() < 16 {
            self.feedback
                .push_back((now + Duration::from_secs(1), message.into()));
        }
    }
    fn clear_party(&mut self) {
        self.former.extend(self.members.iter().cloned());
        self.members.clear();
        self.leader = None;
        self.moderators.clear();
        self.known = false;
        self.listing = None;
        self.queue = None;
        self.reinvites.clear();
        self.downtime.clear();
        self.outgoing.clear();
    }
    fn observe(&mut self, line: &str, settings: &Settings, now: Instant) {
        if self
            .listing
            .as_ref()
            .is_some_and(|l| now.duration_since(l.at) > Duration::from_secs(3))
        {
            self.listing = None;
        }
        if captures(
            r"^You have joined (?:\[[^]]+] )?[A-Za-z0-9_]{1,16}'?s? party!$",
            line,
        )
        .is_some()
        {
            self.clear_party();
            return;
        }
        if line == "You are not currently in a party."
            || line == "You are not in a party right now."
            || line == "You left the party."
            || line == "You have left the party."
            || line.starts_with("The party was disbanded because ")
            || captures(
                r"^(?:\[[^]]+] )?[A-Za-z0-9_]{1,16} has disbanded the party!$",
                line,
            )
            .is_some()
            || captures(
                r"^You have been kicked from the party by (?:\[[^]]+] )?[A-Za-z0-9_]{1,16}$",
                line,
            )
            .is_some()
        {
            self.clear_party();
            return;
        }
        if let Some(c) = captures(r"^Party Members \(([0-9]+)\)$", line) {
            let count = c[0].parse().unwrap_or(0);
            self.known = false;
            self.listing = (1..=100).contains(&count).then(|| Listing {
                at: now,
                count,
                members: BTreeSet::new(),
                leader: None,
                moderators: BTreeSet::new(),
            });
            return;
        }
        if let Some(c) = captures(r"^Party (Leader|Moderators|Members): (.+)$", line) {
            if let Some(l) = &mut self.listing {
                let parsed = names(&c[1]);
                if c[0] == "Leader" && parsed.len() == 1 {
                    l.leader = parsed.first().cloned();
                }
                if c[0] == "Moderators" {
                    l.moderators.extend(parsed.iter().cloned());
                }
                l.members.extend(parsed);
                if l.members.len() == l.count
                    && l.leader.as_ref().is_some_and(|n| l.members.contains(n))
                    && l.members.contains(&self.local)
                {
                    self.members = l.members.clone();
                    self.leader = l.leader.clone();
                    self.moderators = l.moderators.clone();
                    self.known = true;
                    self.listing = None;
                }
            }
            return;
        }
        if let Some(c)=captures(r"^(?:\[[^]]+] )?([A-Za-z0-9_]{1,16}) joined the party\.$",line)
            .or_else(||captures(r"^Party Finder > (?:\[[^]]+] )?([A-Za-z0-9_]{1,16}) joined the (?:dungeon )?group! \(.+\)$",line)){
            self.members.insert(c[0].to_ascii_lowercase());return;
        }
        if let Some(c) = captures(
            r"^(?:\[[^]]+] )?([A-Za-z0-9_]{1,16}) (has left the party|has been removed from the party|was removed from (?:the|your) party because they disconnected)\.$",
            line,
        ) {
            let name = c[0].to_ascii_lowercase();
            self.members.remove(&name);
            self.moderators.remove(&name);
            self.downtime.remove(&name);
            if self.leader.as_deref() == Some(&name) {
                self.known = false;
                self.queue = None;
            }
            if c[1] == "has left the party" {
                self.former.insert(name.clone());
                if self.reinvites.remove(&name).is_some()
                    && self.can_invite()
                    && settings.enabled
                    && settings.commands
                    && settings.reinvite
                    && (!settings.leader_only || self.is_leader())
                {
                    self.outgoing.push_back((now, format!("/p invite {name}")));
                }
            } else {
                self.reinvites.remove(&name);
            }
            return;
        }
        if let Some(c) = captures(
            r"^The party was transferred to (?:\[[^]]+] )?([A-Za-z0-9_]{1,16}) (?:by|because) (?:\[[^]]+] )?([A-Za-z0-9_]{1,16})(?: left)?$",
            line,
        ) {
            let leader = c[0].to_ascii_lowercase();
            if line.ends_with(" left") {
                self.members.remove(&c[1].to_ascii_lowercase());
            }
            if self.members.contains(&leader) {
                self.moderators.remove(&leader);
                self.leader = Some(leader);
            } else {
                self.known = false;
            }
            self.queue = None;
            return;
        }
        if let Some(c) = captures(
            r"^(?:\[[^]]+] )?([A-Za-z0-9_]{1,16}) has (promoted|demoted) (?:\[[^]]+] )?([A-Za-z0-9_]{1,16}) to Party (Leader|Moderator|Member)$",
            line,
        ) {
            let name = c[2].to_ascii_lowercase();
            if !self.members.contains(&name) {
                self.known = false;
            }
            if c[3] == "Leader" {
                self.leader = Some(name.clone());
                self.queue = None;
            }
            if c[3] == "Moderator" {
                self.moderators.insert(name);
            } else {
                self.moderators.remove(&name);
            }
            return;
        }
        if !settings.enabled || !settings.commands {
            return;
        }
        if let Some(c) = captures(
            r"^Party > (?:\[[^]]+] )?([A-Za-z0-9_]{1,16}): [!?.\-@#`/]([A-Za-z]+)(?: (.*))?$",
            line,
        ) {
            let sender = c[0].to_ascii_lowercase();
            if !self.known || !self.members.contains(&sender) {
                return;
            }
            match c[1].to_ascii_lowercase().as_str() {
                "reinv" | "reinvite"
                    if settings.reinvite
                        && sender != self.local
                        && self.can_invite()
                        && (!settings.leader_only || self.is_leader()) =>
                {
                    self.reinvites.insert(sender, now);
                }
                "dt" | "downtime" if settings.downtime => {
                    self.downtime.insert(
                        sender,
                        if c[2].trim().is_empty() {
                            "No reason".into()
                        } else {
                            c[2].chars().take(120).collect()
                        },
                    );
                    self.queue = None;
                }
                "undt" | "undowntime" if settings.downtime => {
                    self.downtime.remove(&sender);
                }
                _ => {}
            }
        } else if let Some(c) = captures(
            r"(?i)^From (?:\[[^]]+] )?([A-Za-z0-9_]{1,16}): [!?.\-@#`/]reinv(?:ite)?$",
            line,
        ) {
            let sender = c[0].to_ascii_lowercase();
            if settings.reinvite
                && self.former.contains(&sender)
                && !self.members.contains(&sender)
                && self.can_invite()
                && (!settings.leader_only || self.is_leader())
            {
                self.outgoing
                    .push_back((now, format!("/p invite {sender}")));
            }
        }
    }
    fn ended(&mut self, floor: u8, master: bool, settings: &Settings, now: Instant) {
        if self.run_ended {
            return;
        }
        self.run_ended = true;
        if settings.auto_requeue {
            let reason = if settings.check_party {
                if !self.known {
                    Some("Party roster unknown; use /p list before the run.".to_owned())
                } else if self.members.is_empty() {
                    Some("Not in a party!".into())
                } else if !self.is_leader() {
                    Some("You are not leader.".into())
                } else if self.members.len() < settings.minimum {
                    Some(format!(
                        "Not enough players in party! ({}/{})",
                        self.members.len(),
                        settings.minimum
                    ))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(reason) = reason {
                self.feedback(settings, reason, now);
            } else if !self.downtime.is_empty() {
                self.feedback(settings, "There are players in downtime!", now);
            } else if let Some(level) = self.level {
                self.queue = Some(Queue {
                    at: now + Duration::from_secs(settings.delay),
                    level,
                    floor,
                    master,
                });
            }
        }
        if settings.enabled && settings.downtime && !self.downtime.is_empty() {
            let names = self.downtime.keys().cloned().collect::<Vec<_>>().join(", ");
            self.feedback(
                settings,
                format!("Downtime! Players needing DT: {names}"),
                now,
            );
            self.downtime.clear();
        }
    }
}
pub fn scope(level: Option<LevelRef>, local: String) {
    let mut t = state().lock().unwrap();
    let local = local.to_ascii_lowercase();
    if level.is_none() || (!t.local.is_empty() && t.local != local) {
        *t = Tracker::default();
    }
    if t.level != level {
        t.queue = None;
        t.run_ended = false;
        t.outgoing.clear();
        t.listing = None;
        t.feedback.clear();
        // Refresh once: never authorize actions using a stale world's roster.
        t.known = false;
        t.roster_requested = false;
    }
    t.level = level;
    t.local = local;
}
pub fn chat(line: &str, in_dungeon: bool, settings: &Settings) {
    let mut t = state().lock().unwrap();
    let now = Instant::now();
    if t.level.is_none() {
        return;
    }
    t.observe(line, settings, now);
    if in_dungeon && let Some((floor, master)) = end_floor(line) {
        t.ended(floor, master, settings, now);
    }
}
pub fn tick(host: &mut dyn ClientHost, settings: &Settings) {
    let now = Instant::now();
    let (commands, feedback) = {
        let mut t = state().lock().unwrap();
        t.reinvites
            .retain(|_, at| now.duration_since(*at) < Duration::from_secs(300));
        if !settings.enabled || !settings.commands {
            t.outgoing.clear();
            t.reinvites.clear();
            t.downtime.clear();
        }
        if !settings.reinvite {
            t.outgoing.clear();
            t.reinvites.clear();
        }
        if !settings.downtime {
            t.downtime.clear();
        }
        if t.level.is_some()
            && !t.local.is_empty()
            && !t.roster_requested
            && ((settings.auto_requeue && settings.check_party)
                || (settings.enabled && settings.commands))
        {
            t.roster_requested = true;
            t.outgoing.push_back((now, "/p list".into()));
        }
        if !settings.auto_requeue {
            t.queue = None;
        }
        if let Some(queue) = t.queue.clone().filter(|q| now >= q.at) {
            t.queue = None;
            if t.level == Some(queue.level)
                && now.duration_since(queue.at) < Duration::from_secs(2)
                && (!settings.check_party || (t.is_leader() && t.members.len() >= settings.minimum))
                && t.downtime.is_empty()
            {
                if let Some(command) =
                    queue_command(queue.floor, queue.master, settings.instance_requeue)
                {
                    t.outgoing.push_back((now, command));
                }
            } else {
                t.feedback(settings, "Queue cancelled: party or world changed.", now);
            }
        }
        let commands = t
            .outgoing
            .drain(..)
            .filter(|(at, _)| now.duration_since(*at) < Duration::from_secs(2))
            .map(|(_, c)| c)
            .collect::<Vec<_>>();
        let mut feedback = Vec::new();
        while t.feedback.front().is_some_and(|(at, _)| *at <= now) {
            feedback.push(t.feedback.pop_front().unwrap().1);
        }
        (commands, feedback)
    };
    for command in commands {
        if host.local_player().and_then(|p| p.level(host)).is_some() {
            let _ = host.send_chat(&command);
        }
    }
    for message in feedback {
        let mut root = Text::literal("AutoRequeue > ");
        root.style.color = Some("aqua".into());
        let mut rest = Text::literal(message);
        rest.style.color = Some("white".into());
        root.children.push(rest);
        let _ = host.chat_line(root);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_commands_and_completion_header_are_not_confused_with_party_chat() {
        assert_eq!(
            queue_command(7, true, false),
            Some("/joininstance MASTER_CATACOMBS_FLOOR_SEVEN".into())
        );
        assert_eq!(
            queue_command(0, false, false),
            Some("/joininstance CATACOMBS_ENTRANCE".into())
        );
        assert_eq!(
            end_floor("      Master Mode The Catacombs - Floor VII"),
            Some((7, true))
        );
        assert_eq!(end_floor("Party > Tester: The Catacombs - Floor VII"), None);
    }
    #[test]
    fn partial_rosters_never_authorize_actions_and_downtime_blocks_requeue() {
        let settings = Settings::default();
        let now = Instant::now();
        let mut t = Tracker {
            local: "tester".into(),
            ..Tracker::default()
        };
        t.observe("Party Members (5)", &settings, now);
        t.observe("Party Leader: Tester ●", &settings, now);
        assert!(!t.is_leader());
        t.observe("Party Members: One ● Two ● Three ● Four ●", &settings, now);
        assert!(t.is_leader());
        assert_eq!(t.members.len(), 5);
        t.observe("Party > One: !dt swapping armor", &settings, now);
        assert_eq!(
            t.downtime.get("one").map(String::as_str),
            Some("swapping armor")
        );
        t.ended(7, true, &settings, now);
        assert!(t.queue.is_none());
        assert!(
            t.feedback
                .iter()
                .any(|(_, s)| s == "There are players in downtime!")
        );
        assert!(t.downtime.is_empty());
        assert!(t.outgoing.is_empty());
    }
    #[test]
    fn new_party_and_departed_leader_invalidate_old_permissions() {
        let settings = Settings::default();
        let now = Instant::now();
        let mut t = Tracker {
            local: "tester".into(),
            ..Tracker::default()
        };
        t.observe("Party Members (2)", &settings, now);
        t.observe("Party Leader: Tester ●", &settings, now);
        t.observe("Party Members: Other ●", &settings, now);
        assert!(t.is_leader());
        t.observe("You have joined Other's party!", &settings, now);
        assert!(!t.can_invite());
        assert!(t.members.is_empty());
        t.observe("Party Members (2)", &settings, now);
        t.observe("Party Leader: Other ●", &settings, now);
        t.observe("Party Members: Tester ●", &settings, now);
        t.observe(
            "The party was transferred to Tester because Other left",
            &settings,
            now,
        );
        assert!(t.is_leader());
        assert_eq!(t.members.len(), 1);
    }
    #[test]
    fn ui_decimal_settings_are_loaded_and_helpers_are_independent() {
        let settings = Settings::load(&serde_json::json!({
            "minimum_party_size":4.0,"delay_seconds":2.0,"enabled":false,"auto_requeue":true
        }));
        assert_eq!(settings.minimum, 4);
        assert_eq!(settings.delay, 2);
        assert!(!settings.enabled);
        assert!(settings.auto_requeue);
    }
}
