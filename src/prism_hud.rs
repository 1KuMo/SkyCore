//! Render the active Prism sidebar and Skyblocker Minimal Tab presets from received data.
use mod_api::{ClientHost, ClientTabList, DrawContext, GuiDraw, Text, client::hud_layout::PoseOp};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(PartialEq, Clone)]
pub(super) struct Sidebar {
    title: Text,
    lines: Vec<Text>,
}

static SIDEBAR: Mutex<Option<(mod_api::LevelRef, Sidebar)>> = Mutex::new(None);
static TAB_SKINS: Mutex<Option<(mod_api::LevelRef, HashMap<u128, String>)>> = Mutex::new(None);

pub fn observe_sidebar(level: mod_api::LevelRef, sidebar: Option<(Text, Vec<Text>)>) {
    *SIDEBAR.lock().unwrap() = sidebar.map(|(title, lines)| (level, Sidebar { title, lines }));
}

pub fn observe_tab_skins(level: mod_api::LevelRef, skins: HashMap<u128, String>) {
    *TAB_SKINS.lock().unwrap() = Some((level, skins));
}

pub(super) fn sidebar_snapshot(host: &dyn ClientHost) -> Option<Sidebar> {
    let level = host.local_player()?.level(host)?;
    let snapshot = SIDEBAR.lock().unwrap();
    let (observed, sidebar) = snapshot.as_ref()?;
    (*observed == level && skyblock_title(&sidebar.title)).then(|| sidebar.clone())
}

static PLAYER_LIST_DOWN: AtomicBool = AtomicBool::new(false);

pub fn observe_prism_tab_key(down: bool) {
    PLAYER_LIST_DOWN.store(down, Ordering::Relaxed);
}

pub(super) fn player_list_down() -> bool {
    PLAYER_LIST_DOWN.load(Ordering::Relaxed)
}

const TITLE: u8 = 0;
const OBJECTIVE: u8 = 19;
const SLAYER: u8 = 20;
const EVENTS: u8 = 22;
const FOOTER: u8 = 25;
const UNKNOWN: u8 = 26;
const TAB_SCALE: f32 = 0.91;
const TAB_GAP: i32 = 5;
const SKYBLOCK_EPOCH_MS: u64 = 1_559_829_300_000;
const SKYBLOCK_HOUR_MS: u64 = 50_000;
const SKYBLOCK_DAY_MS: u64 = 24 * SKYBLOCK_HOUR_MS;
const SKYBLOCK_MONTH_MS: u64 = 31 * SKYBLOCK_DAY_MS;
const SKYBLOCK_YEAR_MS: u64 = 12 * SKYBLOCK_MONTH_MS;

fn plain(text: &Text) -> String {
    crate::clean_zone_text(&text.plain())
}

fn skyblock_title(title: &Text) -> bool {
    plain(title)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("SKYBLOCK"))
}

fn line_rank(line: &str) -> u8 {
    let prefix = line.split_once(':').map_or(line, |(name, _)| name);
    match prefix.trim() {
        "Lobby" | "Server" => 1,
        "Date" => 2,
        "Time" if prefix == line => 3,
        "Island" => 4,
        "Area" => 5,
        "Profile" => 6,
        "Purse" | "Piggy" => 7,
        "Motes" => 8,
        "Bank" => 9,
        "Bits" => 10,
        "Brass" | "Copper" => 11,
        "Sowdust" => 12,
        "Kernels" => 13,
        "Gems" => 14,
        "Heat" => 15,
        "Cold" => 16,
        "North Stars" => 17,
        "Soulflow" => 18,
        "Objective" | "Quest" => OBJECTIVE,
        "Slayer" | "Slayer Quest" | "Slayer Quest Started" => SLAYER,
        "Quiver" | "Arrows" => 21,
        "Mayor" => 23,
        "Minister" => 24,
        _ if line.starts_with(['⏣', 'ф', '\u{e067}', '\u{e020}'])
            || line.starts_with("Plot -")
            || line.starts_with("✌ (")
            || line == "Locked" =>
        {
            5
        }
        _ if line.starts_with("www.hypixel.net") || line.starts_with("alpha.hypixel.net") => FOOTER,
        _ if line.split_whitespace().next().is_some_and(|time| {
            (time.ends_with("am") || time.ends_with("pm")) && time.contains(':')
        }) =>
        {
            3
        }
        _ if season(line).is_some() => 2,
        _ if line.split_whitespace().next().is_some_and(|date| {
            let mut fields = date.split('/');
            (0..3).all(|_| {
                fields
                    .next()
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
            }) && fields.next().is_none()
        }) =>
        {
            2
        }
        _ if [
            "Cleared:",
            "Time Elapsed:",
            "Team Deaths:",
            "Secrets Found:",
            "Dungeon",
            "The Catacombs",
            "Boss:",
            "Flight Duration:",
            "Event:",
            "Ends in:",
            "Starts in:",
            "Queue:",
            "Active Event:",
            "Next Event:",
            "Jacob's Contest",
            "Dark Auction",
            "Server closing:",
            "Server Restart:",
        ]
        .iter()
        .any(|prefix| line.starts_with(prefix)) =>
        {
            EVENTS
        }
        _ => UNKNOWN,
    }
}

struct SidebarRow {
    rank: u8,
    text: Text,
}

fn season(line: &str) -> Option<(u64, u64, &'static str)> {
    let (line, phase) = if let Some(line) = line.strip_prefix("Early ") {
        (line, 0)
    } else if let Some(line) = line.strip_prefix("Late ") {
        (line, 2)
    } else {
        (line, 1)
    };
    [
        ("Spring ", "green"),
        ("Summer ", "yellow"),
        ("Autumn ", "gold"),
        ("Winter ", "aqua"),
    ]
    .into_iter()
    .enumerate()
    .find_map(|(index, (name, color))| {
        let day = line
            .strip_prefix(name)?
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse::<u64>()
            .ok()?;
        (1..=31)
            .contains(&day)
            .then_some((index as u64 * 3 + phase, day, color))
    })
}

fn sidebar_time(
    value: &str,
    date: Option<(u64, u64, &'static str)>,
    now_ms: Option<u64>,
) -> Option<Text> {
    let (time, weather) = value.split_once(' ').unwrap_or((value, ""));
    let (clock, pm) = if let Some(clock) = time.strip_suffix("pm") {
        (clock, true)
    } else {
        (time.strip_suffix("am")?, false)
    };
    let (hours, minutes) = clock.split_once(':')?;
    let hours = hours.parse::<u64>().ok()?;
    let minutes = minutes.parse::<u64>().ok()?;
    if !(1..=12).contains(&hours) || minutes >= 60 {
        return None;
    }
    let hour = hours % 12 + if pm { 12 } else { 0 };
    let (hour, minute) = date
        .zip(now_ms.and_then(|now| now.checked_sub(SKYBLOCK_EPOCH_MS)))
        .and_then(|((month, day, _), elapsed)| {
            let minute = (elapsed % SKYBLOCK_HOUR_MS / 833).min(59);
            let observed = month * SKYBLOCK_MONTH_MS
                + (day - 1) * SKYBLOCK_DAY_MS
                + hour * SKYBLOCK_HOUR_MS
                + (minutes + minute % 10) * 833;
            (observed.abs_diff(elapsed % SKYBLOCK_YEAR_MS) < 15_000)
                .then_some((elapsed % SKYBLOCK_DAY_MS / SKYBLOCK_HOUR_MS, minute))
        })
        .unwrap_or((hour, minutes));
    let display_hour = (hour + 11) % 12 + 1;
    let suffix = if hour >= 12 { "pm" } else { "am" };
    let (symbol, color) = match weather.trim() {
        "" if (6..=18).contains(&hour) => ("☀", "yellow"),
        "" => ("☽", "aqua"),
        "☀" => ("☀", "yellow"),
        "☽" => ("☽", "aqua"),
        other => (other, "gray"),
    };
    Some(
        colored(
            format!("{display_hour:02}:{minute:02}{suffix} "),
            "gray",
            false,
        )
        .append(colored(symbol, color, false)),
    )
}

fn dungeon_event_line(value: &str) -> bool {
    let teammate = value.strip_prefix('[').is_some_and(|value| {
        value.split_once("] ").is_some_and(|(class, tail)| {
            class.len() == 1
                && class.as_bytes()[0].is_ascii_alphabetic()
                && tail.split_once(' ').is_some_and(|(name, value)| {
                    (2..=16).contains(&name.len())
                        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                        && (value.starts_with("[Lv")
                            || value.starts_with(|c: char| c.is_ascii_digit()))
                })
        })
    });
    teammate
        || matches!(value, "Solo" | "No Alive Dragons")
        || (value.starts_with("- ") && value.contains("Dragon "))
        || [
            "Keys:",
            "Starting in:",
            "Auto-closing in:",
            "Time Elapsed:",
            "Cleared:",
            "- Healthy ",
            "- Reinforced ",
            "- Laser ",
            "- Chaos ",
        ]
        .iter()
        .any(|prefix| value.starts_with(prefix))
}

fn sidebar_rows(
    sidebar: &Sidebar,
    tab: Option<&ClientTabList>,
    election: Option<&serde_json::Value>,
    dungeon: bool,
    now_ms: Option<u64>,
) -> Vec<SidebarRow> {
    let mut rows = vec![SidebarRow {
        rank: TITLE,
        text: sidebar.title.clone(),
    }];
    let date = sidebar
        .lines
        .iter()
        .find_map(|line| season(plain(line).trim()));
    let mut details = None;
    let mut dungeon_rows = Vec::new();
    let mut restart_rows = Vec::new();
    for line in &sidebar.lines {
        let value = plain(line);
        let value = value.trim();
        if value.is_empty() {
            details = None;
            if dungeon
                && dungeon_rows
                    .last()
                    .is_some_and(|row: &SidebarRow| !row.text.plain().is_empty())
            {
                dungeon_rows.push(SidebarRow {
                    rank: EVENTS,
                    text: Text::literal(""),
                });
            }
            continue;
        }
        if dungeon && dungeon_event_line(value) {
            dungeon_rows.push(SidebarRow {
                rank: EVENTS,
                text: line.clone(),
            });
            continue;
        }
        if value.starts_with("Server closing") || value.starts_with("Server Restart:") {
            restart_rows.push(SidebarRow {
                rank: EVENTS,
                text: line.clone(),
            });
            details = None;
            continue;
        }
        let mut rank = line_rank(value);
        if rank == UNKNOWN {
            if let Some((section, remaining)) = details {
                rank = section;
                details = (remaining > 1).then_some((section, remaining - 1));
            }
        } else {
            details = match rank {
                OBJECTIVE => Some((rank, usize::MAX)),
                SLAYER => Some((rank, 2)),
                EVENTS if value.starts_with("Jacob's Contest") => Some((rank, 3)),
                EVENTS if value.starts_with("Dark Auction") || value.starts_with("Event:") => {
                    Some((rank, 1))
                }
                _ => None,
            };
        }
        if rank == 2
            && let Some((date, lobby)) = value.split_once(char::is_whitespace)
        {
            let lobby = lobby.trim();
            if date.contains('/') && lobby.starts_with(|c: char| c.is_ascii_alphabetic()) {
                rows.push(SidebarRow {
                    rank: 1,
                    text: colored(
                        format!(
                            "{} ",
                            now_ms
                                .and_then(crate::chat_timestamp::scoreboard_date)
                                .as_deref()
                                .unwrap_or(date)
                        ),
                        "gray",
                        false,
                    )
                    .append(colored(lobby, "dark_gray", false)),
                });
                continue;
            }
        }
        let text = match rank {
            2 => season(value).map(|(_, _, color)| colored(value, color, false)),
            3 => sidebar_time(value, date, now_ms),
            7 if value.starts_with("Piggy: ") => {
                Some(colored("Purse: ", "white", false).append(colored(
                    &value["Piggy: ".len()..],
                    "gold",
                    false,
                )))
            }
            11 if value.starts_with("Copper: ") => {
                Some(colored("Brass: ", "white", false).append(colored(
                    &value["Copper: ".len()..],
                    "red",
                    false,
                )))
            }
            _ => None,
        };
        rows.push(SidebarRow {
            rank,
            text: text.unwrap_or_else(|| line.clone()),
        });
    }
    while dungeon_rows
        .last()
        .is_some_and(|row| row.text.plain().is_empty())
    {
        dungeon_rows.pop();
    }
    // The enabled Server Restart event precedes the Dungeons event.
    let restart_index = rows
        .iter()
        .position(|row| row.rank == EVENTS)
        .unwrap_or(rows.len());
    rows.splice(restart_index..restart_index, restart_rows);
    rows.extend(dungeon_rows);
    if let Some(tab) = tab {
        sidebar_info(&mut rows, tab, dungeon);
    }
    if dungeon && !rows.iter().any(|row| row.rank == 4) {
        rows.push(island_row("The Catacombs"));
    }
    if !rows.iter().any(|row| row.rank == 23)
        && !rows
            .iter()
            .any(|row| matches!(row.rank, 4 | 5) && plain(&row.text).contains("Rift"))
        && let Some(election) = election
    {
        election_rows(&mut rows, election, now_ms);
    }
    if !rows.iter().any(|row| row.rank == FOOTER) {
        rows.push(SidebarRow {
            rank: FOOTER,
            text: colored("www.hypixel.net", "yellow", false),
        });
    }
    rows.sort_by_key(|row| row.rank);
    rows
}

fn island_row(name: &str) -> SidebarRow {
    SidebarRow {
        rank: 4,
        text: colored("㋖ ", "gray", false).append(colored(name, "green", false)),
    }
}

fn cookie_bits(host: &dyn ClientHost) -> Option<u64> {
    let title = crate::clean_zone_text(&host.screen_title()?);
    let item_name = match title.as_str() {
        "SkyBlock Menu" => "Booster Cookie",
        "Booster Cookie" => "Bits",
        _ => return None,
    };
    let menu = host.screen_menu()?;
    menu.slot_kinds(host)?
        .iter()
        .enumerate()
        .filter(|&(_, kind)| *kind == mod_api::MenuSlotKind::Storage)
        .find_map(|(slot, _)| {
            let stack = menu.slot(host, slot)??;
            if crate::clean_zone_text(&stack.display_name_plain(host)?) != item_name {
                return None;
            }
            stack.lore(host).iter().find_map(|line| {
                let line = plain(line);
                currency_amount(line.trim().strip_prefix("Bits Available: ")?)
            })
        })
}

fn currency_amount(value: &str) -> Option<u64> {
    let token = value.split_whitespace().next()?.replace(',', "");
    let (number, factor) = match token.as_bytes().last()?.to_ascii_lowercase() {
        b'k' => (&token[..token.len() - 1], 1_000.0),
        b'm' => (&token[..token.len() - 1], 1_000_000.0),
        b'b' => (&token[..token.len() - 1], 1_000_000_000.0),
        _ => (token.as_str(), 1.0),
    };
    let amount = number.parse::<f64>().ok()? * factor;
    (amount.is_finite() && amount >= 0.0).then_some(amount as u64)
}

#[derive(Default)]
struct Bits {
    level: Option<mod_api::LevelRef>,
    balance: Option<u64>,
    available: Option<u64>,
}

impl Bits {
    fn observe(
        &mut self,
        level: Option<mod_api::LevelRef>,
        balance: Option<u64>,
        available: Option<u64>,
    ) -> bool {
        let previous = (self.balance, self.available);
        if self.level != level {
            *self = Self {
                level,
                ..Self::default()
            };
        }
        if let Some(balance) = balance {
            if let (Some(old), Some(available)) = (self.balance, self.available) {
                self.available = Some(available.saturating_sub(balance.saturating_sub(old)));
            }
            self.balance = Some(balance);
        }
        self.available = available.or(self.available);
        (self.balance, self.available) != previous
    }

    fn supplement(&self, rows: &mut Vec<SidebarRow>) {
        let Some(available) = self.available.filter(|&available| available > 0) else {
            return;
        };
        let balance = self.balance.unwrap_or(0);
        let text = colored("Bits: ", "white", false)
            .append(colored(
                crate::economy::coins(balance as f64),
                "aqua",
                false,
            ))
            .append(colored("/", "gray", false))
            .append(colored(
                crate::economy::coins(available as f64),
                "aqua",
                false,
            ));
        if let Some(row) = rows.iter_mut().find(|row| row.rank == 10) {
            row.text = text;
        } else {
            let index = rows
                .iter()
                .position(|row| row.rank > 10)
                .unwrap_or(rows.len());
            rows.insert(index, SidebarRow { rank: 10, text });
        }
    }
}

fn sidebar_info(rows: &mut Vec<SidebarRow>, tab: &ClientTabList, dungeon: bool) {
    let mut info = false;
    for entry in &tab.entries {
        let raw = plain(&entry.display);
        if raw.trim() == "Info" {
            info = true;
            continue;
        }
        if !info {
            continue;
        }
        let Some((label, detail)) = raw.trim().split_once(':') else {
            continue;
        };
        let detail = detail.trim();
        if detail.is_empty() || detail == "None" {
            continue;
        }
        let (rank, text) = match label {
            "Island" | "Area" if !dungeon => (4, island_row(detail).text),
            "Profile Type" if !detail.eq_ignore_ascii_case("unknown") => {
                let (symbol, color) = match detail {
                    "Ironman" => ("♲ ", "gray"),
                    "Stranded" => ("☀ ", "green"),
                    "Bingo" => ("Ⓑ ", "aqua"),
                    _ => ("", "yellow"),
                };
                (6, colored(format!("{symbol}{detail}"), color, false))
            }
            "Bank" | "Bank Balance" if detail.starts_with(|c: char| c.is_ascii_digit()) => {
                let mut value = colored(detail, "gold", false);
                if let Some((coop, personal)) = detail.split_once(" / ") {
                    value = colored(personal, "gold", false)
                        .append(colored("/", "gray", false))
                        .append(colored(coop, "gold", false));
                }
                (9, colored("Bank: ", "white", false).append(value))
            }
            _ => continue,
        };
        if !rows.iter().any(|row| row.rank == rank) {
            rows.push(SidebarRow { rank, text });
        }
    }
}

fn election_rows(rows: &mut Vec<SidebarRow>, election: &serde_json::Value, now_ms: Option<u64>) {
    let mayor = &election["mayor"];
    let minister = &mayor["minister"];
    let perks = mayor["perks"].as_array().into_iter().flatten();
    for (rank, candidate, perks) in [
        (23, mayor, perks.collect::<Vec<_>>()),
        (24, minister, vec![&minister["perk"]]),
    ] {
        let Some(name) = candidate["name"].as_str() else {
            continue;
        };
        let color = match name {
            "Aatrox" => "dark_aqua",
            "Diana" => "dark_green",
            "Diaz" => "gold",
            "Finnegan" | "Paul" => "red",
            "Foxy" | "Scorpius" | "Jerry" | "Derpy" => "light_purple",
            "Marina" => "aqua",
            _ => "yellow",
        };
        let mut text = colored(name, color, false);
        if rank == 23
            && let Some(elapsed) = now_ms.and_then(|now| now.checked_sub(SKYBLOCK_EPOCH_MS))
        {
            let term = 2 * SKYBLOCK_MONTH_MS + 26 * SKYBLOCK_DAY_MS;
            let left = (term + SKYBLOCK_YEAR_MS - elapsed % SKYBLOCK_YEAR_MS) % SKYBLOCK_YEAR_MS;
            let seconds = if left == 0 { SKYBLOCK_YEAR_MS } else { left } / 1000;
            let duration = [
                (seconds / 86_400, "d"),
                (seconds / 3600 % 24, "h"),
                (seconds / 60 % 60, "min"),
                (seconds % 60, "s"),
            ]
            .into_iter()
            .filter(|&(value, _)| value > 0)
            .take(2)
            .map(|(value, suffix)| format!("{value}{suffix}"))
            .collect::<Vec<_>>()
            .join(", ");
            text = text
                .append(colored(" (", "gray", false))
                .append(colored(
                    if duration.is_empty() {
                        "0 seconds".to_owned()
                    } else {
                        duration
                    },
                    "yellow",
                    false,
                ))
                .append(colored(")", "gray", false));
        }
        rows.push(SidebarRow { rank, text });
        for perk in perks.into_iter().filter_map(|perk| perk["name"].as_str()) {
            rows.push(SidebarRow {
                rank,
                text: colored(" - ", "gray", false).append(colored(perk, color, false)),
            });
        }
    }
}

fn colored(value: impl Into<String>, color: &str, bold: bool) -> Text {
    let mut text = Text::literal(value);
    text.style.color = Some(color.into());
    text.style.bold = Some(bold);
    text
}

fn text_at(draws: &mut Vec<GuiDraw>, text: Text, x: i32, y: i32) {
    draws.push(GuiDraw::Text {
        text,
        x,
        y,
        color: u32::MAX,
        shadow: true,
    });
}

fn fill(draws: &mut Vec<GuiDraw>, x: i32, y: i32, w: i32, h: i32, color: u32) {
    draws.push(GuiDraw::Fill {
        x0: x,
        y0: y,
        x1: x + w,
        y1: y + h,
        color,
    });
}

fn sidebar_draws(rows: &[SidebarRow], host: &dyn ClientHost, draw: &mut dyn DrawContext) -> bool {
    if rows.len() < 2 {
        return false;
    }
    let width_of = |text: &Text| {
        host.text_width(text)
            .unwrap_or_else(|_| draw.text_width(&plain(text)).ceil() as i32)
    };
    let width = rows
        .iter()
        .map(|row| width_of(&row.text))
        .max()
        .unwrap_or(0)
        + 10;
    let mut y = 5;
    let mut last_group = 0;
    let mut lines = Vec::new();
    for row in rows {
        let group = match row.rank {
            0..=1 => 0,
            2..=6 => 1,
            7..=18 => 2,
            _ => 3,
        };
        if group != last_group {
            y += 9;
            last_group = group;
        }
        let x = if matches!(row.rank, TITLE | FOOTER) {
            (width - width_of(&row.text)) / 2
        } else {
            5
        };
        text_at(&mut lines, row.text.clone(), x, y);
        y += 9;
    }
    let height = y + 5;
    let [screen_w, screen_h] = draw.size();
    let mut commands = vec![GuiDraw::Push(vec![PoseOp::Translate(
        (screen_w - width as f32).max(0.0).floor(),
        ((screen_h - height as f32) * 0.5).max(0.0).floor(),
    )])];
    // Five-pixel radius, neutral black at 0x55 alpha; horizontal strips
    // avoid overlapping translucent corners.
    let corners = [3, 2, 1, 0, 0];
    for (dy, inset) in corners.into_iter().enumerate() {
        let dy = dy as i32;
        fill(&mut commands, inset, dy, width - inset * 2, 1, 0x55000000);
        fill(
            &mut commands,
            inset,
            height - 1 - dy,
            width - inset * 2,
            1,
            0x55000000,
        );
    }
    fill(&mut commands, 0, 5, width, height - 10, 0x55000000);
    commands.extend(lines);
    commands.push(GuiDraw::Pop);
    draw.gui_paint(&commands).is_ok()
}

struct Row {
    text: Text,
    face: Option<u128>,
    icon: Option<&'static str>,
}

impl Row {
    fn text(text: Text) -> Self {
        Self {
            text,
            face: None,
            icon: None,
        }
    }

    fn icon(text: Text, icon: &'static str) -> Self {
        Self {
            text,
            face: None,
            icon: Some(icon),
        }
    }
}

struct Card {
    title: Text,
    rows: Vec<Row>,
}

impl Card {
    fn new(title: &str, color: &str) -> Self {
        Self {
            title: colored(title, color, true),
            rows: Vec::new(),
        }
    }
}

fn area_cards(tab: &ClientTabList) -> Vec<Card> {
    let mut cards = Vec::new();
    let mut card = Card::new("Players", "aqua");
    let mut info = false;
    for entry in &tab.entries {
        let raw = plain(&entry.display);
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line == "Info" {
            if !info && !card.rows.is_empty() {
                cards.push(card);
                card = Card::new("Info", "yellow");
            }
            info = true;
            continue;
        }
        if !info
            && (line.starts_with("Players (") || line.starts_with("Coop (") || line == "Island")
        {
            if card.rows.is_empty() {
                card.title = colored(line, "aqua", true);
            }
            continue;
        }
        if info
            && !raw.starts_with(' ')
            && let Some((head, detail)) = line.split_once(':')
            && !head.is_empty()
            && !line.starts_with("Ends in:")
        {
            if !card.rows.is_empty() {
                cards.push(card);
            }
            card = Card::new(head, "yellow");
            if !detail.trim().is_empty() {
                card.rows.push(Row::text(entry.display.clone()));
            }
        } else {
            let mut row = Row::text(entry.display.clone());
            if !info && line.contains(&entry.name) {
                row.face = Some(entry.uuid);
                if card.rows.len() == 14 {
                    cards.push(card);
                    card = Card::new("Players", "aqua");
                }
            }
            card.rows.push(row);
        }
    }
    if !info {
        return Vec::new();
    }
    if !card.rows.is_empty() {
        cards.push(card);
    }
    cards
}

fn dungeon_cards(tab: &ClientTabList) -> Vec<Card> {
    let text_at = |index: usize| {
        let entry = tab.entries.get(index)?;
        (!plain(&entry.display).trim().is_empty()).then_some(entry.display.clone())
    };
    if !text_at(25).is_some_and(|text| plain(&text).trim().starts_with("Team Deaths:"))
        && !text_at(44).is_some_and(|text| plain(&text).trim().starts_with("Secrets Found:"))
    {
        return area_cards(tab);
    }
    let mut cards = Vec::new();
    let mut buffs = Card::new("Dungeon Buffs", "gold");
    if let Some(footer) = &tab.footer
        && let Some((_, lines)) = plain(footer).split_once("Dungeon Buffs")
    {
        buffs.rows.extend(
            lines
                .lines()
                .map(str::trim)
                .skip_while(|line| line.is_empty())
                .take_while(|line| line.starts_with("Blessing"))
                .map(|line| Row::icon(Text::literal(line), "minecraft:enchanted_book")),
        );
    }
    if !buffs.rows.is_empty() {
        cards.push(buffs);
    }
    for (title, color, rows) in [
        (
            "Death",
            "red",
            &[
                (25, "minecraft:skeleton_skull"),
                (26, "minecraft:iron_sword"),
                (27, "minecraft:potion"),
                (28, "minecraft:name_tag"),
            ][..],
        ),
        (
            "Downed",
            "red",
            &[
                (21, "minecraft:skeleton_skull"),
                (22, "minecraft:clock"),
                (23, "minecraft:potion"),
            ][..],
        ),
        ("Puzzles", "dark_purple", &[][..]),
        (
            "Discoveries",
            "blue",
            &[
                (30, "minecraft:map"),
                (31, "minecraft:chest"),
                (32, "minecraft:skeleton_skull"),
                (33, "minecraft:skeleton_skull"),
            ][..],
        ),
        (
            "Dungeon Info",
            "gold",
            &[
                (41, "minecraft:name_tag"),
                (42, "minecraft:oak_sign"),
                (43, "minecraft:oak_sign"),
                (44, "minecraft:chest"),
                (45, "minecraft:clock"),
            ][..],
        ),
    ] {
        let mut card = Card::new(title, color);
        card.rows.extend(
            rows.iter()
                .filter_map(|&(index, icon)| text_at(index).map(|text| Row::icon(text, icon))),
        );
        if title == "Puzzles" {
            card.rows.extend(
                (48..60)
                    .map_while(text_at)
                    .take_while(|text| plain(text).contains(": ["))
                    .map(|text| Row::icon(text, "minecraft:oak_sign")),
            );
        }
        if !card.rows.is_empty() {
            cards.push(card);
        }
    }
    for slot in 0..5 {
        let index = 1 + slot * 4;
        let Some(text) = text_at(index).filter(|text| plain(text).contains('(')) else {
            continue;
        };
        let mut card = Card::new("Player", "aqua");
        card.rows.push(Row {
            text,
            face: Some(tab.entries[index].uuid),
            icon: None,
        });
        for (offset, icon) in [(1, "minecraft:clock"), (2, "minecraft:potion")] {
            if let Some(text) = text_at(index + offset) {
                card.rows.push(Row::icon(text, icon));
            }
        }
        cards.push(card);
    }
    cards
}

fn tab_draws(cards: &[Card], host: &dyn ClientHost, draw: &mut dyn DrawContext) -> bool {
    if cards.is_empty() {
        return false;
    }
    let [screen_w, screen_h] = draw.size();
    let max_height = ((screen_h / TAB_SCALE * 0.9) as i32).min(400);
    let mut columns = vec![(0, 0, Vec::new())];
    for (index, card) in cards.iter().enumerate() {
        let height = 15 + card.rows.len() as i32 * 11;
        let width = card
            .rows
            .iter()
            .map(|row| {
                let icon = if row.face.is_some() || row.icon.is_some() {
                    12
                } else {
                    0
                };
                draw.text_width(&plain(&row.text)).ceil() as i32 + icon
            })
            .chain([draw.text_width(&plain(&card.title)).ceil() as i32 + 8])
            .max()
            .unwrap_or(0)
            + 8;
        let (_, used, _) = columns.last().unwrap();
        if *used > 0 && *used + height > max_height {
            columns.push((0, 0, Vec::new()));
        }
        let (widest, used, cards) = columns.last_mut().unwrap();
        cards.push((index, width, height));
        *widest = (*widest).max(width);
        *used += height + TAB_GAP;
    }
    let width = columns
        .iter()
        .map(|(width, _, _)| width + TAB_GAP)
        .sum::<i32>()
        - TAB_GAP;
    let height = columns
        .iter()
        .map(|(_, height, _)| *height)
        .max()
        .unwrap_or(0)
        - TAB_GAP;
    let scale = TAB_SCALE
        .min((screen_w - 8.0) / width as f32)
        .min((screen_h - 8.0) / height as f32);
    if scale <= 0.0 {
        return false;
    }
    let [left, top] = [
        (screen_w - width as f32 * scale) * 0.5,
        (screen_h - height as f32 * scale) * 0.5,
    ];
    let mut commands = vec![GuiDraw::Push(vec![
        PoseOp::Translate(left, top),
        PoseOp::Scale(scale, scale),
    ])];
    let mut icons = Vec::new();
    let mut faces = Vec::new();
    let mut col_x = 0;
    for (index, (col_width, col_height, column)) in columns.iter().enumerate() {
        let mut y = (height + TAB_GAP - col_height) / 2;
        for &(card, w, h) in column {
            let x = if index < columns.len() / 2 {
                col_x + col_width - w
            } else {
                col_x
            };
            let card = &cards[card];
            fill(&mut commands, x + 1, y, w - 2, h, 0x60000000);
            fill(&mut commands, x, y + 1, 1, h - 2, 0x60000000);
            fill(&mut commands, x + w - 1, y + 1, 1, h - 2, 0x60000000);
            commands.push(GuiDraw::Text {
                text: card.title.clone(),
                x: x + 8,
                y: y + 2,
                color: u32::MAX,
                shadow: false,
            });
            for (row_index, row) in card.rows.iter().enumerate() {
                let row_y = y + 12 + row_index as i32 * 11;
                let mut row_x = x + 4;
                if let Some(uuid) = row.face {
                    faces.push((uuid, row_x, row_y));
                    row_x += 12;
                } else if let Some(id) = row.icon {
                    icons.push((id, row_x, row_y - 1));
                    row_x += 12;
                }
                text_at(&mut commands, row.text.clone(), row_x, row_y);
            }
            y += h + TAB_GAP;
        }
        col_x += col_width + TAB_GAP;
    }
    commands.push(GuiDraw::Pop);
    if draw.gui_paint(&commands).is_err() {
        return false;
    }
    if let Some(level) = host.local_player().and_then(|player| player.level(host))
        && let Some((observed, skins)) = TAB_SKINS.lock().unwrap().as_ref()
        && *observed == level
    {
        for (uuid, x, y) in faces {
            if let Some(skin) = skins.get(&uuid) {
                let dst = [
                    left + x as f32 * scale,
                    top + y as f32 * scale,
                    8.0 * scale,
                    8.0 * scale,
                ];
                draw.sprite(skin, [8.0, 8.0, 8.0, 8.0], dst, None);
                draw.sprite(skin, [40.0, 8.0, 8.0, 8.0], dst, None);
            }
        }
    }
    for (id, x, y) in icons {
        if let Ok(id) = mod_api::Identifier::parse(id)
            && let Some(key) = host.item_key(&id)
        {
            draw.item_stack(
                &mod_api::ItemStack::of(key),
                [left + x as f32 * scale, top + y as f32 * scale],
                9.0 * scale,
            );
        }
    }
    true
}

#[derive(Default)]
pub(super) struct View {
    sidebar: Option<Sidebar>,
    election: Option<Arc<serde_json::Value>>,
    tab: Option<ClientTabList>,
    dungeon: bool,
    sidebar_clock: Option<u64>,
    bits: Bits,
    rows: Vec<SidebarRow>,
    cards: Vec<Card>,
}

impl View {
    pub fn update(
        &mut self,
        host: &dyn ClientHost,
        sidebar: Option<Sidebar>,
        tab: Option<&ClientTabList>,
        dungeon: bool,
    ) {
        let changed_tab = self.tab.as_ref() != tab || self.dungeon != dungeon;
        let election = sidebar
            .as_ref()
            .and_then(|_| crate::skyblock_election::cached());
        let changed_election = match (&self.election, &election) {
            (Some(old), Some(new)) => !Arc::ptr_eq(old, new),
            (None, None) => false,
            _ => true,
        };
        let clock = sidebar.as_ref().and_then(|_| {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_millis() as u64;
            Some(ms / 250 * 250)
        });
        let sidebar_changed = self.sidebar != sidebar;
        let bits_changed = self.bits.observe(
            host.local_player().and_then(|player| player.level(host)),
            sidebar
                .as_ref()
                .filter(|_| sidebar_changed)
                .and_then(|sidebar| {
                    sidebar.lines.iter().find_map(|line| {
                        currency_amount(plain(line).trim().strip_prefix("Bits: ")?)
                    })
                }),
            sidebar.as_ref().and_then(|_| cookie_bits(host)),
        );
        if sidebar_changed
            || changed_tab
            || changed_election
            || self.sidebar_clock != clock
            || bits_changed
        {
            self.rows = sidebar.as_ref().map_or_else(Vec::new, |sidebar| {
                sidebar_rows(sidebar, tab, election.as_deref(), dungeon, clock)
            });
            if sidebar.is_some() {
                self.bits.supplement(&mut self.rows);
            }
            self.sidebar = sidebar;
            self.election = election;
            self.sidebar_clock = clock;
        }
        if changed_tab {
            self.cards =
                tab.map_or_else(Vec::new, if dungeon { dungeon_cards } else { area_cards });
            self.tab = tab.cloned();
            self.dungeon = dungeon;
        }
    }

    pub fn sidebar(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext) -> bool {
        sidebar_draws(&self.rows, host, draw)
    }

    pub fn tab(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext) -> bool {
        tab_draws(&self.cards, host, draw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ClientTabListEntry, GameMode};

    fn tab(lines: &[&str]) -> ClientTabList {
        ClientTabList::new(
            lines
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    ClientTabListEntry::new(
                        format!("row{i}"),
                        i as u128,
                        GameMode::Survival,
                        0,
                        Text::literal(*line),
                    )
                })
                .collect(),
            None,
            None,
        )
    }

    #[test]
    fn sidebar_keeps_server_details_with_their_sections() {
        let board = Sidebar {
            title: Text::literal("SKYBLOCK"),
            lines: [
                "www.hypixel.net",
                "Jacob's Contest",
                "Wheat: 137",
                "",
                "Purse: 2,000",
                "Server message",
                "⏣ Village",
                "Objective",
                "Talk to the villagers",
            ]
            .into_iter()
            .map(Text::literal)
            .collect(),
        };
        let rows = sidebar_rows(&board, None, None, false, None);
        let lines: Vec<_> = rows.iter().map(|row| row.text.plain()).collect();
        assert_eq!(
            lines,
            [
                "SKYBLOCK",
                "⏣ Village",
                "Purse: 2,000",
                "Objective",
                "Talk to the villagers",
                "Jacob's Contest",
                "Wheat: 137",
                "www.hypixel.net",
                "Server message"
            ]
        );
    }

    #[test]
    fn sidebar_uses_current_skyblock_title_instead_of_tab_context() {
        assert!(skyblock_title(&Text::literal("§6SKYBLOCK ♫")));
        assert!(!skyblock_title(&Text::literal("HYPIXEL")));
        assert!(!skyblock_title(&Text::literal("SKYWARS")));
    }

    #[test]
    fn sidebar_recovers_prism_fields_from_confirmed_sources() {
        let board = Sidebar {
            title: Text::literal("SKYBLOCK"),
            lines: [
                "12/29/26 m123A",
                "Late Autumn 15th",
                "5:40pm ☀",
                "⏣ Village",
                "www.hypixel.net",
            ]
            .map(Text::literal)
            .to_vec(),
        };
        let tab = tab(&[
            "Bank: 999",
            "Info",
            "Area: Hub",
            "Bank: 1.2M",
            "Profile Type: Ironman",
        ]);
        let election = serde_json::json!({"mayor": {
            "name": "Aatrox", "perks": [{"name": "Pathfinder"}],
            "minister": {"name": "Finnegan", "perk": {"name": "Grand Feast"}}
        }});
        let rows = sidebar_rows(&board, Some(&tab), Some(&election), false, None);
        let lines: Vec<_> = rows.iter().map(|row| row.text.plain()).collect();
        assert_eq!(
            lines,
            [
                "SKYBLOCK",
                "12/29/26 m123A",
                "Late Autumn 15th",
                "05:40pm ☀",
                "㋖ Hub",
                "⏣ Village",
                "♲ Ironman",
                "Bank: 1.2M",
                "Aatrox",
                " - Pathfinder",
                "Finnegan",
                " - Grand Feast",
                "www.hypixel.net",
            ]
        );
    }

    #[test]
    fn scoreboard_dungeon_details_and_clock_use_the_reference_order_and_format() {
        let board = Sidebar {
            title: Text::literal("SKYBLOCK"),
            lines: [
                "Early Spring 1st",
                "9:10am",
                "⏣ The Catacombs (F7)",
                "Piggy: 2,000",
                "Keys: ■ ✓ ■ 1x",
                "Cleared: 66% (137)",
                "",
                "[M] MagePlayer 1234❤",
                "Server closing: 30s",
            ]
            .map(Text::literal)
            .to_vec(),
        };
        let now = SKYBLOCK_EPOCH_MS + 9 * SKYBLOCK_HOUR_MS + 13 * 833;
        let election = serde_json::json!({"mayor": {"name": "Aatrox"}});
        let rows = sidebar_rows(&board, None, Some(&election), true, Some(now));
        let lines: Vec<_> = rows.iter().map(|row| row.text.plain()).collect();
        assert_eq!(
            lines,
            [
                "SKYBLOCK",
                "Early Spring 1st",
                "09:13am ☀",
                "㋖ The Catacombs",
                "⏣ The Catacombs (F7)",
                "Purse: 2,000",
                "Server closing: 30s",
                "Keys: ■ ✓ ■ 1x",
                "Cleared: 66% (137)",
                "",
                "[M] MagePlayer 1234❤",
                "Aatrox (1d, 5h)",
                "www.hypixel.net",
            ]
        );
        assert_eq!(
            sidebar_time("9:10am", season("Late Autumn 2nd"), Some(now))
                .unwrap()
                .plain(),
            "09:10am ☀"
        );
    }

    #[test]
    fn scoreboard_bits_use_confirmed_cookie_amount_and_subtract_only_gains() {
        let level = Some(mod_api::LevelRef::new(
            mod_api::WorldEpoch::new(10),
            mod_api::DimensionKey::OVERWORLD,
        ));
        let mut bits = Bits::default();
        bits.observe(level, Some(50), currency_amount("1.2k"));
        bits.observe(level, Some(150), None);
        bits.observe(level, Some(100), None);
        let mut rows = Vec::new();
        bits.supplement(&mut rows);
        assert_eq!(rows[0].text.plain(), "Bits: 100/1,100");
        bits.observe(None, None, None);
        rows.clear();
        bits.supplement(&mut rows);
        assert!(rows.is_empty());
    }

    #[test]
    fn tab_widgets_require_real_layout_and_keep_indented_fields_together() {
        assert!(area_cards(&tab(&["ordinary player", "lobby"])).is_empty());
        let cards = area_cards(&tab(&[
            "Players (1)",
            "a player",
            "Info",
            "Area: Hub",
            "Event:",
            "  Ends in: 1m",
        ]));
        assert_eq!(
            cards
                .iter()
                .map(|card| card.title.plain())
                .collect::<Vec<_>>(),
            ["Players (1)", "Area", "Event"]
        );
        assert_eq!(cards[2].rows[0].text.plain(), "  Ends in: 1m");
        let mut lines = vec![""; 80];
        lines[25] = "Team Deaths: 2";
        lines[44] = "Secrets Found: 80%";
        lines[48] = "Quiz: [✔]";
        let cards = dungeon_cards(&tab(&lines));
        assert_eq!(
            cards
                .iter()
                .map(|card| card.title.plain())
                .collect::<Vec<_>>(),
            ["Death", "Puzzles", "Dungeon Info"]
        );
    }
}
