// SPDX-License-Identifier: LGPL-3.0-only
//! SkySoft ChatTabs, message router and command/party response trackers.
use crate::ChatLineId;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, OnceLock},
    time::Instant,
};

const SEPARATOR: &str = "-----------------------------------------------------";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    All,
    Guild,
    Dm,
    Party,
}

impl Channel {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "ALL" => Self::All,
            "GUILD" => Self::Guild,
            "DM" => Self::Dm,
            "PARTY" => Self::Party,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Guild => "Guild",
            Self::Dm => "DM",
            Self::Party => "Party",
        }
    }
    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Position {
    Above,
    Below,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Config {
    enabled: bool,
    channels: Vec<Channel>,
    position: Position,
}
impl Config {
    fn read(value: &Value) -> Self {
        let c = &value["chat"]["tabs"];
        let mut channels = Vec::new();
        if let Some(values) = c["settings"]["channels"].as_array() {
            for name in values.iter().filter_map(Value::as_str) {
                if let Some(channel) = Channel::parse(name)
                    && !channels.contains(&channel)
                {
                    channels.push(channel);
                }
            }
        }
        Self {
            enabled: c["enabled"].as_bool().unwrap_or(false),
            channels,
            position: match c["settings"]["position"].as_str() {
                Some("UNDER") => Position::Below,
                Some("RIGHT") => Position::Right,
                _ => Position::Above,
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Pending {
    channel: Channel,
    origin: Channel,
    phase: u8,
    expires: u64,
    lines: usize,
}

struct Tabs {
    config: Config,
    selected: Channel,
    seen: HashMap<ChatLineId, u8>,
    pending: Option<Pending>,
    party_feedback: u8,
    revision: u64,
    applied: u64,
    geometry: Option<[i32; 3]>,
    buttons: Vec<(Channel, [i32; 4])>,
    keyboard_ready: bool,
    focus: Option<usize>,
    suppress_space: bool,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            config: Config::read(&Value::Null),
            selected: Channel::All,
            seen: HashMap::new(),
            pending: None,
            party_feedback: 0,
            revision: 1,
            applied: 0,
            geometry: None,
            buttons: Vec::new(),
            keyboard_ready: false,
            focus: None,
            suppress_space: false,
        }
    }
}

impl Tabs {
    fn select(&mut self, channel: Channel) {
        self.focus = None;
        self.selected = channel;
        if channel != Channel::Party {
            self.party_feedback = 0;
        }
        self.revision = self.revision.wrapping_add(1);
    }
    fn configure(&mut self, config: Config) {
        if self.config == config {
            return;
        }
        self.config = config;
        if !self.config.channels.contains(&self.selected) {
            self.selected = self
                .config
                .channels
                .first()
                .copied()
                .unwrap_or(Channel::All);
        }
        self.pending = None;
        self.party_feedback = 0;
        self.buttons.clear();
        self.focus = None;
        self.revision = self.revision.wrapping_add(1);
    }
    fn command(&mut self, command: &str, now: u64) {
        self.pending = None;
        let words: Vec<_> = command
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        if words.get(1).map(String::as_str) != Some("list") {
            return;
        }
        let channel = match words.first().map(String::as_str) {
            Some("f" | "friend" | "friends") => Channel::Dm,
            Some("p" | "party") => Channel::Party,
            Some("g" | "guild") => Channel::Guild,
            _ => return,
        };
        self.pending = Some(Pending {
            channel,
            origin: self.selected,
            phase: 0,
            expires: now.saturating_add(3000),
            lines: 0,
        });
    }
    fn observe(&mut self, id: ChatLineId, text: &str, now: u64) -> u8 {
        if let Some(routes) = self.seen.get(&id) {
            return *routes;
        }
        let mut routes = 0;
        if let Some(mut pending) = self.pending.take()
            && now <= pending.expires
        {
            let route = if pending.phase < 2 {
                if text == SEPARATOR {
                    pending.phase = 1;
                    true
                } else if response_header(pending.channel).is_match(text) {
                    pending.phase = 2;
                    true
                } else if response_complete(pending.channel).is_match(text) {
                    routes |= pending.channel.bit() | pending.origin.bit();
                    false
                } else {
                    if pending.phase == 0 {
                        self.pending = Some(pending);
                    }
                    false
                }
            } else {
                pending.lines += 1;
                pending.expires = now.saturating_add(3000);
                true
            };
            if route {
                routes |= pending.channel.bit() | pending.origin.bit();
                if !(pending.phase == 2 && (text == SEPARATOR || pending.lines >= 100)) {
                    self.pending = Some(pending);
                }
            }
        }
        if self.selected != Channel::Party {
            self.party_feedback = 0;
        } else if self.party_feedback != 0 {
            let expected = if self.party_feedback == 2 {
                "You are not in a party right now."
            } else {
                SEPARATOR
            };
            if text == expected {
                routes |= Channel::Party.bit();
                self.party_feedback = if self.party_feedback == 3 {
                    0
                } else {
                    self.party_feedback + 1
                };
            } else {
                self.party_feedback = 0;
            }
        }
        self.seen.insert(id, routes);
        routes
    }
    fn visible(&mut self, id: ChatLineId, text: &str, client: bool, now: u64) -> bool {
        if !self.config.enabled {
            return true;
        }
        let text = text.trim();
        if client && crate::architect_draft::is_chat_prompt(text) {
            return true;
        }
        let routes = self.observe(id, text, now);
        self.selected == Channel::All
            || (client && text.starts_with("[Skysoft] "))
            || routes & self.selected.bit() != 0
            || routed_text(self.selected, text)
    }
    fn outgoing(&mut self, message: &str, now: u64) -> Option<String> {
        if !self.config.enabled {
            return None;
        }
        if let Some(command) = message.strip_prefix('/') {
            self.command(command, now);
            return None;
        }
        let command = match self.selected {
            Channel::All => return None,
            Channel::Guild => "gc",
            Channel::Dm => "r",
            Channel::Party => "pc",
        };
        if self.selected == Channel::Party {
            self.party_feedback = 1;
        }
        Some(format!("{command} {message}"))
    }
}

fn regexes() -> &'static [Regex; 9] {
    static PATTERNS: OnceLock<[Regex; 9]> = OnceLock::new();
    PATTERNS.get_or_init(|| [
        r"^(?:Party invite from .+|.+ has invited you to join their party!|.+ invited .+ to the party!(?: They have 60 seconds to accept\.)?|You have 60 seconds to accept\. Click here to join!|You have joined .+'s party!|You'll be partying with: .+|.+ joined the party\.|.+ has disconnected, they have \d+ minutes to rejoin before (?:they are removed from the party|the party is disbanded)\.|.+ has rejoined\.|You left the party\.|.+ has left the party\.|You have been (?:removed|kicked) from the party.*|.+ has been removed from the party\.|Kicked .+ because they were offline\.|.+ was removed from your party because they disconnected\.|.+ has disbanded the party!|The party was disbanded.*|The party was transferred to .+|.+ was (?:promoted to Party Moderator|demoted to Party Member).*|.+ has (?:promoted .+ to Party Moderator|demoted .+ to Party Member).*|Party chat is (?:now )?(?:muted|unmuted).*|All [Ii]nvite is now (?:enabled|disabled).*|You are not (?:currently )?in a party(?: right now)?\.|Party Members \(\d+\)|Party (?:Leader|Moderators|Members):.*)$",
        r"^(?:Officer > .+?: .*|Guild > .+ (?:joined|left)\.|\[Guild] .+|Guild invite from .+|.+ has invited you to join their guild!|You have been invited to join .+ guild!|You left the guild!|.+ (?:joined|left) the guild\.|.+ (?:was|has been) kicked from the guild\.|The guild was disbanded.*|Guild chat is (?:now )?(?:muted|unmuted).*|Guild (?:Name|Master|Members|Level|Created|MOTD):.*)$",
        r"^(?:Friend request from .+|You sent a friend request to .+!|The friend request to .+ has expired\.|You are now friends with .+|.+ is now your friend!|You removed .+ from your friends list!|.+ removed you from their friends list!|.+ is (?:now|no longer) a best friend!|Friend > .+ (?:joined|left)\.|You have no friends(?: online)?\.|You don't have any friends.*|You cannot message (?:this player|yourself)[.!]|You don't have anyone to reply to!|This player has private messages disabled\.|You must wait .+ before messaging this player again\.|Friends(?: List)?(?: .*)?)$",
        r"^Friends(?: List)?(?: .*)?$",
        r"^Party (?:List|Leader|Moderators|Members)(?::| .*)?.*$",
        r"^Guild (?:List|Name|Master|Members|Online Members|Information)(?::| .*)?.*$",
        r"^(?:You have no friends(?: online)?\.|You don't have any friends.*)$",
        r"^You are not (?:currently )?in a party(?: right now)?\.$",
        r"^You are not (?:currently )?in a guild\.$",
    ].map(|pattern| Regex::new(&pattern.replace(r"\d","[0-9]")).expect("SkySoft chat pattern")))
}

fn response_header(channel: Channel) -> &'static Regex {
    &regexes()[match channel {
        Channel::Dm => 3,
        Channel::Party => 4,
        _ => 5,
    }]
}
fn response_complete(channel: Channel) -> &'static Regex {
    &regexes()[match channel {
        Channel::Dm => 6,
        Channel::Party => 7,
        _ => 8,
    }]
}
fn player_message(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix)
        .and_then(|s| s.split_once(": "))
        .is_some_and(|(sender, body)| {
            !sender.is_empty()
                && !sender
                    .chars()
                    .chain(body.chars())
                    .any(|c| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
        })
}
fn routed_text(channel: Channel, text: &str) -> bool {
    if text
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
    {
        return channel == Channel::All;
    }
    match channel {
        Channel::All => true,
        Channel::Party => player_message(text, "Party > ") || regexes()[0].is_match(text),
        Channel::Guild => player_message(text, "Guild > ") || regexes()[1].is_match(text),
        Channel::Dm => {
            (!text.to_ascii_lowercase().starts_with("from stash:")
                && (player_message(text, "From ") || player_message(text, "To ")))
                || regexes()[2].is_match(text)
        }
    }
}

static TABS: OnceLock<Mutex<Tabs>> = OnceLock::new();
fn tabs() -> &'static Mutex<Tabs> {
    TABS.get_or_init(|| Mutex::new(Tabs::default()))
}
fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}
pub fn configure(config: &Value) {
    let mut config = Config::read(config);
    config.enabled = crate::skysoft_hud::chat_tools(crate::skysoft_hud::CHAT_TABS);
    tabs().lock().unwrap().configure(config);
}
pub fn visible(id: ChatLineId, text: &str, client: bool) -> bool {
    tabs().lock().unwrap().visible(id, text, client, now())
}
pub fn retain(ids: Vec<ChatLineId>) {
    let ids: HashSet<_> = ids.into_iter().collect();
    tabs().lock().unwrap().seen.retain(|id, _| ids.contains(id));
}
pub fn forget(id: ChatLineId) {
    tabs().lock().unwrap().seen.remove(&id);
}
pub fn prune_due() -> bool {
    static MESSAGES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    MESSAGES
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .is_multiple_of(100)
}
pub fn outgoing(message: &str, existing: Vec<ChatLineId>) -> Option<String> {
    let mut t = tabs().lock().unwrap();
    for id in existing {
        t.seen.entry(id).or_insert(0);
    }
    t.outgoing(message, now())
}
pub fn refresh_due() -> bool {
    let mut t = tabs().lock().unwrap();
    if t.applied == t.revision {
        return false;
    }
    t.applied = t.revision;
    true
}
pub fn clear() {
    let mut t = tabs().lock().unwrap();
    t.seen.clear();
    t.pending = None;
    t.party_feedback = 0;
    t.focus = None;
    t.suppress_space = false;
    t.revision = t.revision.wrapping_add(1);
}
pub fn geometry(height: i32, width: i32, chat_height: i32) {
    let mut t = tabs().lock().unwrap();
    let geometry = [height, width, chat_height];
    if t.geometry != Some(geometry) {
        let widths: Vec<_> = t.buttons.iter().map(|(_, r)| r[2]).collect();
        let rects = layout(t.config.position, &widths, geometry);
        for ((_, rect), new) in t.buttons.iter_mut().zip(rects) {
            *rect = new;
        }
        t.geometry = Some(geometry);
    }
}

fn layout(
    position: Position,
    widths: &[i32],
    [height, chat_width, chat_height]: [i32; 3],
) -> Vec<[i32; 4]> {
    let bottom = height - 40;
    let mut x = if position == Position::Right {
        4 + chat_width + 2
    } else {
        4
    };
    let mut y = match position {
        Position::Above => (bottom - chat_height - 20).max(0),
        Position::Below => bottom + 2,
        Position::Right => (bottom - chat_height.max(widths.len() as i32 * 20 - 2)).max(0),
    };
    widths
        .iter()
        .map(|&w| {
            let rect = [x, y, w, 18];
            if position == Position::Right {
                y += 20;
            } else {
                x += w + 2;
            }
            rect
        })
        .collect()
}

pub fn click(mouse: [f32; 2], button: i32) -> bool {
    let mut t = tabs().lock().unwrap();
    if !t.config.enabled || button != 0 {
        return false;
    }
    let selected = t
        .buttons
        .iter()
        .find(|(_, [x, y, w, h])| {
            mouse[0] >= *x as f32
                && mouse[0] < (*x + *w) as f32
                && mouse[1] >= *y as f32
                && mouse[1] < (*y + *h) as f32
        })
        .map(|(c, _)| *c);
    if let Some(c) = selected {
        t.select(c);
        true
    } else {
        false
    }
}

/// Register these controls alongside the native input field, not as paint-only
/// rectangles. The game's UI inspector and controller can then click them.
pub fn widgets() -> Vec<(&'static str, [f32; 4])> {
    let t = tabs().lock().unwrap();
    if !t.config.enabled {
        return Vec::new();
    }
    t.buttons
        .iter()
        .map(|(c, r)| (c.label(), r.map(|n| n as f32)))
        .collect()
}

pub fn keyboard_ready(ready: bool) {
    let mut t = tabs().lock().unwrap();
    t.keyboard_ready = ready;
    if !ready {
        t.focus = None;
        t.suppress_space = false;
    }
}
pub fn clear_keyboard_focus() {
    let mut t = tabs().lock().unwrap();
    t.focus = None;
    t.suppress_space = false;
}

pub fn key(key: &str, modifiers: u32) -> bool {
    let mut t = tabs().lock().unwrap();
    t.suppress_space = false;
    if key == "key.keyboard.escape" {
        t.focus = None;
        return false;
    }
    if !t.config.enabled || !t.keyboard_ready || t.config.channels.is_empty() {
        return false;
    }
    if key == "key.keyboard.tab" {
        let n = t.config.channels.len();
        t.focus = if modifiers & 1 != 0 {
            match t.focus {
                None => Some(n - 1),
                Some(0) => None,
                Some(i) => Some(i - 1),
            }
        } else {
            match t.focus {
                None => Some(0),
                Some(i) if i + 1 < n => Some(i + 1),
                _ => None,
            }
        };
        return true;
    }
    if let Some(i) = t.focus {
        if matches!(
            key,
            "key.keyboard.enter" | "key.keyboard.keypad.enter" | "key.keyboard.space"
        ) {
            let channel = t.config.channels[i];
            t.select(channel);
            // GLFW's typed-character callback follows the handled key.
            t.suppress_space = key == "key.keyboard.space";
            return true;
        }
        if matches!(
            key,
            "key.keyboard.up" | "key.keyboard.down" | "key.keyboard.left" | "key.keyboard.right"
        ) {
            return true; // PixelButtonWidget rejects arrow focus navigation.
        }
    }
    false
}

pub fn char_typed(c: char) -> bool {
    let mut t = tabs().lock().unwrap();
    // At most the immediately following character belongs to the activation.
    // The control socket can deliver a key without its separate char callback;
    // a later pasted/typed sentence must never lose its first space.
    let activation = std::mem::take(&mut t.suppress_space);
    if activation && c == ' ' {
        return true;
    }
    t.focus.is_some()
}
pub fn key_released(key: &str) {
    if key == "key.keyboard.space" {
        tabs().lock().unwrap().suppress_space = false;
    }
}

pub fn render(draw: &mut dyn mod_api::DrawContext, mouse: [f32; 2]) {
    let mut t = tabs().lock().unwrap();
    if !t.config.enabled {
        return;
    }
    let Some(geometry) = t.geometry else {
        return;
    };
    let widths: Vec<_> = t
        .config
        .channels
        .iter()
        .map(|c| (draw.text_width(c.label()) as i32 + 12).max(36))
        .collect();
    let rects = layout(t.config.position, &widths, geometry);
    t.buttons = t.config.channels.iter().copied().zip(rects).collect();
    for &(channel, [x, y, w, h]) in &t.buttons {
        let selected = channel == t.selected;
        let hovered = mouse[0] >= x as f32
            && mouse[0] < (x + w) as f32
            && mouse[1] >= y as f32
            && mouse[1] < (y + h) as f32;
        let fill = if selected {
            -14128232i32
        } else if hovered {
            -11839133
        } else {
            -12893881
        } as u32;
        let shift = crate::chat_motion::input_frame();
        let mut rect = |x: i32, y: i32, w: i32, h: i32, color: u32| {
            draw.fill([x as f32, y as f32 + shift, w as f32, h as f32], color);
        };
        rect(x + 1, y, w - 2, h, (-15658219i32) as u32);
        rect(x, y + 1, w, h - 2, (-15658219i32) as u32);
        let (ix, iy, iw, ih) = (x + 1, y + 1, w - 2, h - 2);
        rect(ix + 1, iy, iw - 2, ih, fill);
        rect(ix, iy + 1, iw, ih - 2, fill);
        let (top, bottom) = if selected {
            (-14867930i32, -9471872i32)
        } else {
            (-9471872, -14867930)
        };
        rect(ix + 1, iy, iw - 2, 1, top as u32);
        rect(ix, iy + 1, 1, ih - 2, top as u32);
        rect(ix + 1, iy + ih - 1, iw - 2, 1, bottom as u32);
        rect(ix + iw - 1, iy + 1, 1, ih - 2, bottom as u32);
        if selected {
            rect(ix + 1, iy + ih - 2, iw - 2, 1, (-10108161i32) as u32);
        }
        let label = channel.label();
        let tw = draw.text_width(label) as i32;
        draw.text(
            label,
            [
                (x + (w - tw + 1) / 2) as f32,
                (y + (h - 9 + 2) / 2) as f32 + shift,
            ],
            0xffffffff,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(n: usize) -> ChatLineId {
        ChatLineId {
            added: n as u64,
            spans: n,
            source: 0,
        }
    }
    fn active(channel: Channel) -> Tabs {
        let mut t = Tabs::default();
        t.configure(Config {
            enabled: true,
            channels: vec![Channel::All, Channel::Dm, Channel::Party, Channel::Guild],
            position: Position::Above,
        });
        t.select(channel);
        t
    }

    #[test]
    fn only_a_local_draft_prompt_bypasses_channel_filtering() {
        let line = "[SkyCore] Puzzle raté. [Récupérer 1 Architect's First Draft du Dungeon Sack]";
        for channel in [Channel::All, Channel::Dm, Channel::Party, Channel::Guild] {
            let mut tabs = active(channel);
            assert!(tabs.visible(id(1), line, true, 0));
            assert_eq!(tabs.visible(id(2), line, false, 0), channel == Channel::All);
        }
    }

    #[test]
    fn channel_router_keeps_exact_social_formats_and_excludes_stash_and_unrelated_system_text() {
        for (c, text) in [
            (Channel::Party, "Party > [MVP+] Tester: hello"),
            (Channel::Party, "You are not in a party right now."),
            (Channel::Party, "Party Members (3)"),
            (
                Channel::Party,
                "Tester has disconnected, they have 5 minutes to rejoin before the party is disbanded.",
            ),
            (Channel::Guild, "Guild > [VIP] Tester: hello"),
            (Channel::Guild, "Officer > Tester: hello"),
            (Channel::Dm, "From [MVP+] Tester: hello"),
            (Channel::Dm, "To Tester: hello"),
            (Channel::Dm, "You don't have anyone to reply to!"),
            (Channel::Dm, "Friend > Tester joined."),
        ] {
            for other in [Channel::Party, Channel::Guild, Channel::Dm] {
                assert_eq!(routed_text(other, text), other == c, "{other:?}: {text}");
            }
        }
        for text in [
            "From stash: 10 items",
            "Hello Party > Tester: hello",
            "Party > : hello",
            "Tester: regular chat",
            "Dungeon starts soon",
            "Party > Tester: hello\nworld",
        ] {
            assert!(!routed_text(Channel::Party, text));
            assert!(!routed_text(Channel::Guild, text));
            assert!(!routed_text(Channel::Dm, text));
        }
    }

    #[test]
    fn manual_input_routes_only_chat_and_list_commands_preserve_origin() {
        let mut t = active(Channel::Party);
        assert_eq!(t.outgoing("hello", 0).as_deref(), Some("pc hello"));
        assert_eq!(t.outgoing("/warp garden", 1), None);
        assert!(t.pending.is_none());
        assert_eq!(t.outgoing("/f list", 2), None);
        t.select(Channel::Guild);
        assert!(!t.visible(id(1), "Friends List", false, 3));
        assert!(!t.visible(id(2), "arbitrary player detail", false, 4));
        t.select(Channel::Party);
        assert!(t.visible(id(1), "Friends List", false, 5));
        assert!(t.visible(id(2), "arbitrary player detail", false, 5));
        t.select(Channel::Dm);
        assert!(t.visible(id(2), "arbitrary player detail", false, 6));
        assert_eq!(t.outgoing("hello", 7).as_deref(), Some("r hello"));
        t.select(Channel::All);
        assert_eq!(t.outgoing("hello", 8), None);
        t.select(Channel::Guild);
        assert_eq!(t.outgoing("hello", 9).as_deref(), Some("gc hello"));
    }

    #[test]
    fn response_tracker_is_identity_based_bounded_and_expires_since_last_content() {
        let mut t = active(Channel::Dm);
        t.visible(id(1), "old detail", false, 0);
        t.outgoing("/p list", 1);
        assert!(!t.visible(id(1), "old detail", false, 2));
        assert!(t.visible(id(2), SEPARATOR, false, 2));
        assert!(t.visible(id(3), "Party Members (2)", false, 3));
        assert!(t.visible(id(4), "new detail", false, 2000));
        assert!(t.visible(id(5), "another detail", false, 4999));
        assert!(!t.visible(id(6), "expired detail", false, 8000));
        t.outgoing("/g list", 9000);
        assert!(t.visible(id(7), SEPARATOR, false, 9001));
        assert!(!t.visible(id(8), "unexpected header", false, 9002));
        assert!(!t.visible(id(9), "Guild List", false, 9003));
        t.outgoing("/g list", 10000);
        assert!(t.visible(id(10), "Guild List", false, 10001));
        for n in 11..111 {
            assert!(t.visible(id(n), "detail", false, 10002));
        }
        assert!(!t.visible(id(111), "over 100 lines", false, 10003));
        t.outgoing("/f list", 11000);
        assert!(t.visible(id(112), "You have no friends online.", false, 11001));
        assert!(t.pending.is_none());
    }

    #[test]
    fn party_error_feedback_preserves_only_the_new_exact_separator_sequence() {
        let mut t = active(Channel::Party);
        assert!(!t.visible(id(1), SEPARATOR, false, 0));
        t.outgoing("hello", 1);
        assert!(!t.visible(id(1), SEPARATOR, false, 2));
        assert!(t.visible(id(2), SEPARATOR, false, 3));
        assert!(t.visible(id(3), "You are not in a party right now.", false, 4));
        assert!(t.visible(id(4), SEPARATOR, false, 5));
        assert!(!t.visible(id(5), SEPARATOR, false, 6));
        t.outgoing("hello", 7);
        assert!(!t.visible(id(6), "unrelated", false, 8));
        assert!(!t.visible(id(7), SEPARATOR, false, 9));
        assert!(t.visible(
            id(8),
            "[Skysoft] Copied chat message to clipboard.",
            true,
            10
        ));
        assert!(!t.visible(id(9), "[Skysoft] server lookalike", false, 10));
        t.select(Channel::All);
        assert!(t.visible(id(9), "[Skysoft] server lookalike", false, 10));
    }

    #[test]
    fn channel_configuration_deduplicates_and_layout_uses_jar_geometry() {
        let config = Config::read(&serde_json::json!({"chat":{"tabs":{"enabled":true,
            "settings":{"position":"UNDER","channels":["DM","ALL","DM","PARTY"]}}}}));
        assert_eq!(
            config.channels,
            vec![Channel::Dm, Channel::All, Channel::Party]
        );
        assert_eq!(config.position, Position::Below);
        let mut t = Tabs::default();
        t.configure(config);
        assert_eq!(t.selected, Channel::All);
        t.configure(Config {
            enabled: true,
            channels: vec![Channel::Party],
            position: Position::Above,
        });
        assert_eq!(t.selected, Channel::Party);
        let widths = [36, 36, 43];
        assert_eq!(
            layout(Position::Above, &widths, [240, 320, 180]),
            vec![[4, 0, 36, 18], [42, 0, 36, 18], [80, 0, 43, 18]]
        );
        assert_eq!(
            layout(Position::Below, &widths, [240, 320, 180]),
            vec![[4, 202, 36, 18], [42, 202, 36, 18], [80, 202, 43, 18]]
        );
        assert_eq!(
            layout(Position::Right, &widths, [240, 320, 180]),
            vec![[326, 20, 36, 18], [326, 40, 36, 18], [326, 60, 43, 18]]
        );
    }

    #[test]
    fn tab_navigation_restores_input_and_does_not_steal_command_completion() {
        configure(&serde_json::json!({"chat":{"tabs":{"enabled":true,
            "settings":{"channels":["ALL","DM","PARTY"],"position":"ABOVE"}}}}));
        clear_keyboard_focus();
        keyboard_ready(true);
        assert!(key("key.keyboard.tab", 0));
        assert!(char_typed('x')); // Button focus, not text input.
        assert!(key("key.keyboard.right", 0)); // No arrow navigation.
        assert!(key("key.keyboard.tab", 0));
        assert!(key("key.keyboard.enter", 0));
        assert_eq!(tabs().lock().unwrap().selected, Channel::Dm);
        assert!(!char_typed('x'));
        assert!(key("key.keyboard.tab", 1));
        assert!(key("key.keyboard.space", 0));
        assert_eq!(tabs().lock().unwrap().selected, Channel::Party);
        assert!(char_typed(' '));
        assert!(!char_typed(' '));
        key("key.keyboard.tab", 0);
        key("key.keyboard.space", 0);
        key_released("key.keyboard.space");
        assert!(!char_typed(' ')); // A control-socket key need not emit a character.
        key("key.keyboard.tab", 0);
        key("key.keyboard.space", 0);
        assert!(!char_typed('p'));
        assert!(!char_typed(' '));
        keyboard_ready(false); // Nonempty input or visible suggestions.
        assert!(!key("key.keyboard.tab", 0));
        assert!(!char_typed('x'));
        clear();
    }
}
