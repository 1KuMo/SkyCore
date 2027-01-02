//! Server and Tab event lines in Custom Scoreboard 1.14.2's Prism preset order.
use mod_api::{ClientTabList, Text};
use regex::Regex;
use std::sync::LazyLock;

use super::{colored, plain};

struct EventRule {
    islands: &'static [&'static str],
    area: Option<&'static str>,
    lines: Regex,
    details: Option<(Regex, usize)>,
}

impl EventRule {
    fn new(islands: &'static [&'static str], pattern: &str) -> Self {
        Self {
            islands,
            area: None,
            lines: exact(pattern),
            details: None,
        }
    }

    fn area(mut self, area: &'static str) -> Self {
        self.area = Some(area);
        self
    }

    fn details(mut self, header: &str, count: usize) -> Self {
        self.details = Some((exact(header), count));
        self
    }
}

fn exact(pattern: &str) -> Regex {
    Regex::new(&format!(r"\A(?:{pattern})\z")).expect("static scoreboard event pattern")
}

const BROODMOTHER: usize = 8;
const FLIGHT: usize = 10;
const TAB_EVENT: usize = 12;
const DUNGEONS: usize = 22;
const MEDALS: usize = 23;

static EVENTS: LazyLock<[EventRule; 26]> = LazyLock::new(|| {
    let rule = EventRule::new;
    [
        rule(&["Crimson Isle"], r"Challenge: .+|Difficulty: .+|Points: -?[\w.]+.*|Time: [\w.]+.*").area("Dojo Arena"),
        rule(&[], r"\d+(?:st|nd|rd|th) Anniversary [\d:]+"),
        rule(&["Jerry's Workshop"], r"Event Start: [\d:,.]+|Next Wave: (?:[\d:,.]+|Soon!)|Wave \d+|Magma Cubes Left: -?\d+|Your Total Damage: [\d+,.]+.*|Your Cube Damage: [\d+,.]+"),
        rule(&["Garden"], r"(?:Barn )?Pasting: [\d,.]+%?|Cleanup: [\d,.]*%?"),
        rule(&["Hub"], r"Carnival [\d:,.]+|Carnival Tokens: [\d,.]+|Catch a Fish|Fruit Digging|Zombie Shootout|Time Left: [\w:,. ]+|Fruits: \d+/\d+|Score: \d+.*|Catch Streak: \d+|Accuracy: [\d.,]+%|Kills: \d+"),
        rule(&[], r"Queued:.*|Tier: .*|Position: #\d+ Since: .*|Waiting on party leader!"),
        rule(&["Galatea", "Moonglade Marsh", "Torrhus Canyon", "Safari", "Critter Safari"], r".*Whispers: [\w,.]+.*|HOTF: [\w,.]+.*|Captured Mobs: [\d,.]+")
            .details(r"(?:Agatha|Miria)'s Contest.*", 2),
        rule(&["Dark Auction"], r"Starting in: [\w:,. ]+|Time Left: [\w:,. ]+")
            .details(r"Current Item:", 1),
        rule(&["Spider's Den"], r"Broodmother: .+"),
        rule(&["Dwarven Mines", "Crystal Hollows", "Mineshaft"], r"᠅ (?:Gemstone|Mithril|Glacite).*|Event: .*|Zone: .*|Find tickets on the|ground and bring them|to the raffle box|Tickets: \d+ \([\d.,]+%\)|Pool: [\d.,]+|Give Tasty Mithril to Don!|Remaining: (?:\d+ Tasty Mithril|FULL|\d+ goblins?)|Your Tasty Mithril: \d+.*|Nearby Players: .*|Kill goblins!|Your kills: \d+ ☠.*|Not started.*|Event Bonus: \+\d+.|Fossil Dust: [\d.,]+.*"),
        rule(&["Private Island", "Garden"], r"Flight Duration: [\d:]+"),
        rule(&[], r"Server closing.*|Server Restart: .+"),
        rule(&[], r"\z"), // The active event comes from the Tab widget.
        rule(&[], r"New Year Event! [\d:]*"),
        rule(&["Kuudra"], r"Auto-closing in: [\d+:,.]+|Starting in: [\d+:,.]+|Time Elapsed: .+|Instance Shutdown In: .+|Wave: \d+(?: - \d+:\d+)?|Tokens: [\w,]+|Submerges In: [\w ?]+"),
        rule(&["The End"], r"(?:Protector|Dragon) HP: [\d,.]* .|Your Damage: [\d,.]+"),
        rule(&["The Rift", "Rift"], r"Effigies: ⧯*|Hot Dog Contest|Eaten: \d+/\d+|Time spent sitting|with Ävaeìkx: .*|Clues: \d+/\d+|First Up|Find and talk with Barry|Talk with Barry|Protestors handled: \d+/\d+|TIME SLICED!|Big damage in: [\w ]+"),
        rule(&["Private Island"], r"⚡ Redstone: [\d.,]+%"),
        rule(&[], r".*Essence: [\d,.]+"),
        rule(&["Hub"], r"Year \d+ Votes|Waiting for|your vote\.\.\.|\|{15}.+").area("Election Room"),
        rule(&[], r"\z").details(r"Jacob's Contest", 3),
        rule(&["Crimson Isle"], r"Boss: \d+%|Damage Soaked:|Kill the Magmas:|The boss is (?:re)?forming!|Boss Health:|[\d.]+[kM]?/10M❤|▎+").area("Magma Chamber"),
        rule(&["The Catacombs"], r"No Alive Dragons|- [\w ]+Dragon [\w,.]+.|Auto-closing in: [\d+:,.]+|Starting in: [\d+:,.]+|Keys: ■ [✗✓] ■ .x|Time Elapsed: (?:\w+[ydhms] ?)+|Cleared: [\w,.]+% \([\w,.]+\)|Solo|\[\w\] \w{2,16} (?:\[Lvl?[\w,.]*\]?|[\w,.]+.?)| - (?:Healthy|Reinforced|Laser|Chaos) [\w,.]*.|- (?:Healthy|Reinforced|Laser|Chaos) [\w,.]*."),
        rule(&["Hub", "Garden"], r"(?:GOLD|SILVER|BRONZE) medals: [\d,]+"),
        rule(&[], r"Spooky Festival (?:\d+:)?\d{1,2}:\d{2}"),
        rule(&["The Farming Islands", "The Barn"], r"Pelts: [\d,.]+.*")
            .details(r"Tracker Mob Location:", 1),
    ]
});

pub(super) fn groups(
    source: &[(String, &Text)],
    tab: Option<&ClientTabList>,
    island: &str,
    area: &str,
) -> (Vec<Text>, Vec<bool>) {
    let mut consumed = vec![false; source.len()];
    let mut groups = Vec::new();
    for (event, rule) in EVENTS.iter().enumerate() {
        if (!rule.islands.is_empty() && !rule.islands.contains(&island))
            || rule.area.is_some_and(|expected| expected != area)
        {
            continue;
        }
        let mut lines = Vec::new();
        let mut remaining: usize = 0;
        for (index, (value, text)) in source.iter().enumerate() {
            let value = value.trim();
            if value.is_empty() {
                if event == DUNGEONS
                    && lines
                        .last()
                        .is_some_and(|line: &Text| !line.plain().is_empty())
                {
                    lines.push(Text::literal(""));
                }
                remaining = remaining.saturating_sub(1);
                continue;
            }
            if consumed[index] || value.ends_with("hypixel.net") {
                remaining = 0;
                continue;
            }
            if remaining > 0 && super::line_rank(value) != super::UNKNOWN {
                remaining = 0;
            }
            if let Some((header, count)) = &rule.details
                && header.is_match(value)
            {
                remaining = *count + 1;
            }
            if remaining > 0 || rule.lines.is_match(value) {
                consumed[index] = true;
                lines.push(if event == FLIGHT {
                    flight(value).unwrap_or_else(|| (*text).clone())
                } else {
                    (*text).clone()
                });
            }
            remaining = remaining.saturating_sub(1);
        }
        while lines.last().is_some_and(|line| line.plain().is_empty()) {
            lines.pop();
        }
        if event == TAB_EVENT && !matches!(island, "The Catacombs" | "Kuudra") {
            lines.extend(tab.and_then(active_tab_event).into_iter().flatten());
        } else if event == BROODMOTHER && lines.is_empty() {
            lines.extend(tab.and_then(|tab| {
                tab.entries
                    .iter()
                    .find(|entry| rule.lines.is_match(plain(&entry.display).trim()))
                    .map(|entry| entry.display.clone())
            }));
        }
        if event == MEDALS {
            lines.sort_by_key(|line| match plain(line).split_whitespace().next() {
                Some("GOLD") => 0,
                Some("SILVER") => 1,
                _ => 2,
            });
        }
        groups.extend(lines);
    }
    (groups, consumed)
}

fn active_tab_event(tab: &ClientTabList) -> Option<[Text; 2]> {
    let mut rows = tab.entries.iter();
    let header = rows.find(|entry| plain(&entry.display).starts_with("Event: "))?;
    let name = plain(&header.display);
    if [
        "Spooky Festival",
        "Carnival",
        "th SkyBlock Anniversary",
        "New Year Celebration",
    ]
    .iter()
    .any(|blocked| name.contains(blocked))
    {
        return None;
    }
    let time = rows
        .map(|entry| plain(&entry.display))
        .take_while(|line| line.starts_with(char::is_whitespace))
        .find_map(|line| line.trim().strip_prefix("Ends In: ").map(str::to_owned))?;
    Some([
        header.display.clone(),
        colored(" Ends In: ", "white", false).append(colored(time, "yellow", false)),
    ])
}

fn flight(line: &str) -> Option<Text> {
    let values = line
        .strip_prefix("Flight Duration: ")?
        .split(':')
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let display = match *values.as_slice() {
        [hours, minutes, seconds] if hours > 0 => format!("{hours}:{minutes:02}:{seconds:02}"),
        [0, minutes, seconds] | [minutes, seconds] => format!("{minutes:02}:{seconds:02}"),
        _ => return None,
    };
    Some(colored("Flight Duration: ", "white", false).append(colored(display, "green", false)))
}
