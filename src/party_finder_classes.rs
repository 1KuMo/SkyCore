// SPDX-License-Identifier: MPL-2.0
//! Class-specific hints from SkyHanni 9.8.0 DungeonFinderFeatures.
use crate::{clean_zone_text, leap::Role};
use mod_api::{ClientHost, DrawContext, ItemStack, MenuRef, MenuSlotKind, Text};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

static MEMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ (?P<player>.*): (?P<class>.*?) \(.*?(?P<level>[0-9]+).*?\)$").unwrap()
});
static PRICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:[0-9]{2,3}K|[0-9]{1,3}M|[0-9]+\.[0-9]M|[0-9] ?MIL)").unwrap()
});
static CARRY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:CARRY|CARY|CARRIES|CARIES|COMP|TO CATA [0-9]{2})").unwrap()
});

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    colored_class_level: bool,
    mark_missing: bool,
    show_missing: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}

impl Settings {
    pub(super) fn load(value: &Value) -> Self {
        Self {
            enabled: value["enabled"].as_bool().unwrap_or(true),
            colored_class_level: value["colored_class_level"].as_bool().unwrap_or(true),
            mark_missing: value["mark_missing"].as_bool().unwrap_or(true),
            show_missing: value["show_missing"].as_bool().unwrap_or(true),
        }
    }
}

fn roster(lore: &[String]) -> Option<Vec<Role>> {
    let mut roles = Vec::new();
    for line in lore {
        if let Some(fields) = MEMBER.captures(line) {
            roles.push(Role::parse(&fields["class"])?);
        }
    }
    (!roles.is_empty()).then_some(roles)
}

fn gate_class(lore: &[String]) -> Option<Role> {
    if lore.first()?.trim() != "View and select a dungeon class." {
        return None;
    }
    Role::parse(lore.get(2)?.trim().strip_prefix("Currently Selected: ")?)
}

fn party_lore(host: &dyn ClientHost, item: &ItemStack) -> Option<Vec<String>> {
    let name = clean_zone_text(&item.display_name_plain(host)?);
    name.ends_with("'s Party").then(|| plain_lore(host, item))
}

fn plain_lore(host: &dyn ClientHost, item: &ItemStack) -> Vec<String> {
    item.lore(host)
        .iter()
        .map(|line| clean_zone_text(&line.plain()))
        .collect()
}

fn highlight(lore: &[String], own: Role, mark_missing: bool) -> Option<u32> {
    if lore.iter().map(|line| line.trim()).any(|line| {
        line.starts_with("Requires ")
            || matches!(
                line,
                "You don't meet the requirement!" | "Complete previous floor first!"
            )
    }) {
        return Some(0xffaa0000);
    }
    let notes = lore
        .iter()
        .filter_map(|line| line.trim().strip_prefix("Note: "))
        .collect::<Vec<_>>()
        .join(" ");
    if PRICE.is_match(&notes) && CARRY.is_match(&notes) {
        return Some(0xffff5555);
    }
    let notes = notes.to_ascii_uppercase();
    if ["PERM", "VC", "DISCORD"]
        .iter()
        .any(|word| notes.contains(word))
    {
        return Some(0xffff55ff);
    }
    (mark_missing && !roster(lore)?.contains(&own)).then_some(0xff55ff55)
}

#[derive(Default)]
pub(super) struct Finder {
    player: Option<String>,
    own: Option<Role>,
    menu: Option<MenuRef>,
    refresh_after: Option<Instant>,
    marks: Vec<(usize, u32)>,
    listings: Option<(Option<Role>, usize, usize)>,
}

impl Finder {
    pub(super) fn tick(
        &mut self,
        host: &dyn ClientHost,
        skyblock: bool,
        settings: &Settings,
        helper_hud: bool,
    ) {
        let title = (skyblock && (settings.enabled || helper_hud))
            .then(|| host.screen_title())
            .flatten()
            .map(|title| clean_zone_text(&title));
        let Some(title @ ("Catacombs Gate" | "Party Finder")) = title.as_deref() else {
            self.menu = None;
            self.refresh_after = None;
            self.marks.clear();
            self.listings = None;
            return;
        };
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let now = Instant::now();
        if self.menu == Some(menu) && self.refresh_after.is_some_and(|after| now < after) {
            return;
        }
        self.menu = Some(menu);
        self.refresh_after = Some(now + Duration::from_millis(150));
        self.marks.clear();
        self.listings = None;
        let player = crate::client_local_name(host);
        if self.player != player {
            self.player = player;
            self.own = None;
        }
        if self.player.is_none() {
            return;
        }
        if title == "Catacombs Gate" {
            if let Some(item) = menu.slot(host, 45).flatten()
                && let Some(role) = gate_class(&plain_lore(host, &item))
            {
                self.own = Some(role);
            }
        } else if let Some(kinds) = menu.slot_kinds(host) {
            let mut total = 0;
            let mut missing = 0;
            for (slot, kind) in kinds.into_iter().enumerate() {
                if matches!(kind, MenuSlotKind::Storage)
                    && let Some(item) = menu.slot(host, slot).flatten()
                    && let Some(lore) = party_lore(host, &item)
                {
                    total += 1;
                    if let Some(own) = self.own {
                        if helper_hud && roster(&lore).is_some_and(|roles| !roles.contains(&own)) {
                            missing += 1;
                        }
                        if settings.enabled
                            && let Some(color) = highlight(&lore, own, settings.mark_missing)
                        {
                            self.marks.push((slot, color));
                        }
                    }
                }
            }
            self.listings = helper_hud.then_some((self.own, total, missing));
        }
    }

    pub(super) fn listings(&self, host: &dyn ClientHost) -> Option<(Option<Role>, usize, usize)> {
        (self.menu == host.screen_menu())
            .then_some(self.listings)
            .flatten()
    }

    pub(super) fn draw(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext) {
        if self.marks.is_empty() || host.screen_menu() != self.menu {
            return;
        }
        if let Some(boxes) = self.menu.and_then(|menu| menu.slot_boxes(host)) {
            for &(slot, color) in &self.marks {
                if let Some(&Some(rect)) = boxes.get(slot) {
                    draw.fill(rect, color);
                }
            }
        }
    }

    pub(super) fn missing_line(
        &self,
        host: &dyn ClientHost,
        stack: &ItemStack,
        settings: &Settings,
    ) -> Option<Text> {
        let own = self.own?;
        if !settings.enabled
            || !settings.show_missing
            || !host
                .screen_title()
                .is_some_and(|title| clean_zone_text(&title) == "Party Finder")
        {
            return None;
        }
        let lore = party_lore(host, stack)?;
        let roles = roster(&lore)?;
        let mut line = colored("Missing: ", "red");
        for (i, role) in Role::ORDER
            .into_iter()
            .filter(|role| !roles.contains(role))
            .enumerate()
        {
            if i > 0 {
                line.children.push(colored(", ", "gray"));
            }
            let name = if role == Role::Berserker {
                "Berserk"
            } else {
                role.name()
            };
            line.children
                .push(colored(name, if role == own { "green" } else { "gray" }));
        }
        Some(line)
    }
}

pub(super) fn color_levels(
    host: &dyn ClientHost,
    stack: &ItemStack,
    lines: &mut [(Text, u32)],
    settings: &Settings,
) {
    if !settings.enabled
        || !settings.colored_class_level
        || !host
            .screen_title()
            .is_some_and(|title| clean_zone_text(&title) == "Party Finder")
    {
        return;
    }
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let Some(slot) = menu.hovered_slot(host) else {
        return;
    };
    if menu
        .slot_kinds(host)
        .and_then(|kinds| kinds.get(slot).copied())
        != Some(MenuSlotKind::Storage)
        || menu.slot(host, slot).flatten().as_ref() != Some(stack)
    {
        return;
    }
    // The first line is the item name. Match the lore itself rather than
    // assuming fixed positions relative to other tooltip components.
    for (line, rgba) in lines.iter_mut().skip(1) {
        if let Some(member) = member_line(&clean_zone_text(&line.plain())) {
            *line = member;
            *rgba = u32::MAX;
        }
    }
}

fn member_line(line: &str) -> Option<Text> {
    let fields = MEMBER.captures(line)?;
    let level = fields["level"].parse::<u32>().ok()?;
    let color = match level {
        0..=4 => "gray",
        5..=9 => "white",
        10..=14 => "yellow",
        15..=19 => "green",
        20..=24 => "dark_green",
        25..=29 => "aqua",
        30..=34 => "blue",
        35..=39 => "dark_purple",
        40..=44 => "gold",
        _ => "red",
    };
    let mut level_text = colored(&level.to_string(), color);
    if level >= 50 {
        level_text.style.bold = Some(true);
    }
    let mut text = Text::literal("");
    text.children = vec![
        colored(&format!(" {}", &fields["player"]), "aqua"),
        colored(": ", "white"),
        colored(&format!("{} ", &fields["class"]), "yellow"),
        level_text,
    ];
    Some(text)
}

fn colored(text: &str, color: &str) -> Text {
    let mut text = Text::literal(text);
    text.style.color = Some(color.into());
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_lore_matches_skyhanni_level_boundaries_and_format() {
        for (level, color, bold) in [
            (4, "gray", None),
            (5, "white", None),
            (10, "yellow", None),
            (15, "green", None),
            (20, "dark_green", None),
            (25, "aqua", None),
            (30, "blue", None),
            (35, "dark_purple", None),
            (40, "gold", None),
            (45, "red", None),
            (49, "red", None),
            (50, "red", Some(true)),
        ] {
            let line = member_line(&format!(" Test: Berserk ({level})")).unwrap();
            assert_eq!(line.plain(), format!(" Test: Berserk {level}"));
            assert_eq!(line.children[3].style.color.as_deref(), Some(color));
            assert_eq!(line.children[3].style.bold, bold);
        }
        assert!(member_line("Requires a Class at Level 25!").is_none());
    }

    #[test]
    fn selected_class_controls_the_mark_and_priority_matches_skyhanni() {
        let lore = [
            "Dungeon: The Catacombs".into(),
            " Player: Mage (35)".into(),
            " Other: Tank (36)".into(),
        ];
        assert_eq!(highlight(&lore, Role::Mage, true), None);
        assert_eq!(highlight(&lore, Role::Archer, false), None);
        assert_eq!(highlight(&lore, Role::Archer, true), Some(0xff55ff55));
        assert_eq!(highlight(&lore[..1], Role::Archer, true), None);
        assert_eq!(
            highlight(
                &[
                    "Note: 3m comp carry".into(),
                    "Requires a Class at Level 25!".into()
                ],
                Role::Archer,
                true
            ),
            Some(0xffaa0000)
        );
        assert_eq!(
            gate_class(&[
                "View and select a dungeon class.".into(),
                "".into(),
                "Currently Selected: Berserk".into()
            ]),
            Some(Role::Berserker)
        );
    }
}
