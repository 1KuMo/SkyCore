// SPDX-License-Identifier: LGPL-3.0-only
//! Read-only pet-widget input for the Skysoft port.
//! Adapted from PetTabWidgetReader{,Kt}, PetMenuPatternsKt and
//! PetStoragePetItems.isExactPetExpText (Skysoft 0.1.33).
//! A rounded widget value is NOT exact pet XP, and a skin marker is NOT a
//! skin identity. Keep both distinctions until repository/storage resolution.
use mod_api::{ClientHost, DrawContext, ItemStack, MenuSlotKind, Text, text::TextContent};
use serde_json::Value;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

fn pet_menu_title(title: &str) -> bool {
    static PATTERN: OnceLock<regex::Regex> = OnceLock::new();
    title.contains("Pets")
        && PATTERN
            .get_or_init(|| {
                regex::Regex::new(
                    r#"^(?:\([0-9]+/[0-9]+\) )?Pets(?:: ".*")?(?: \([0-9]+/[0-9]+\))?$"#,
                )
                .unwrap()
            })
            .is_match(title)
}

fn pet_menu_slots() -> impl Iterator<Item = usize> {
    (10..44).filter(|index| !matches!(index % 9, 0 | 8))
}

fn active_pet_stack(host: &dyn ClientHost, stack: &ItemStack) -> bool {
    let lore = stack.lore(host);
    if lore
        .iter()
        .any(|line| line.plain().contains("Click to despawn"))
    {
        return true;
    }
    let Some(raw) = crate::protection::custom_string(stack, "petInfo") else {
        return false;
    };
    serde_json::from_str::<Value>(&raw).is_ok_and(|info| info["active"].as_bool() == Some(true))
}

/// Skysoft's ActivePetHighlighter: keep both the fill and its outline behind
/// the rendered icon, using only markings from the current menu.
pub(super) fn draw_active_pet(host: &dyn ClientHost, draw: &mut dyn DrawContext, title: &str) {
    if !pet_menu_title(title) {
        return;
    }
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let Some(kinds) = menu.slot_kinds(host) else {
        return;
    };
    let mut candidates = pet_menu_slots().filter(|&slot| {
        kinds.get(slot) == Some(&MenuSlotKind::Storage)
            && menu
                .slot(host, slot)
                .flatten()
                .is_some_and(|stack| active_pet_stack(host, &stack))
    });
    if let Some(slot) = candidates.next()
        && candidates.next().is_none()
        && let Some(Some([x, y, w, h])) = menu
            .slot_boxes(host)
            .and_then(|boxes| boxes.get(slot).copied())
    {
        let [x, y, w, h] = [x - 1.0, y - 1.0, w + 2.0, h + 2.0];
        draw.fill([x, y, w, h], 0x6030ff30);
        for edge in [
            [x, y, w, 1.0],
            [x, y + h - 1.0, w, 1.0],
            [x, y + 1.0, 1.0, h - 2.0],
            [x + w - 1.0, y + 1.0, 1.0, h - 2.0],
        ] {
            draw.fill(edge, 0xff30ff30);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
}
impl Rarity {
    fn code(self) -> char {
        match self {
            Self::Common => 'f',
            Self::Uncommon => 'a',
            Self::Rare => '9',
            Self::Epic => '5',
            Self::Legendary => '6',
            Self::Mythic => 'd',
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Common => "COMMON",
            Self::Uncommon => "UNCOMMON",
            Self::Rare => "RARE",
            Self::Epic => "EPIC",
            Self::Legendary => "LEGENDARY",
            Self::Mythic => "MYTHIC",
        }
    }
    fn from_color(color: &str) -> Option<Self> {
        Some(match color {
            "white" | "#ffffff" | "f" => Self::Common,
            "green" | "#55ff55" | "a" => Self::Uncommon,
            "blue" | "#5555ff" | "9" => Self::Rare,
            "dark_purple" | "#aa00aa" | "5" => Self::Epic,
            "gold" | "#ffaa00" | "6" => Self::Legendary,
            "light_purple" | "#ff55ff" | "d" => Self::Mythic,
            _ => return None,
        })
    }
}
pub(super) fn formatted(text: &Text) -> String {
    let line = Line::from_text(text);
    let mut result = String::new();
    let mut previous = None;
    for (at, ch) in line.text.char_indices() {
        let current = line.rarity_at(at);
        if current != previous {
            result.push('§');
            result.push(current.map_or('r', Rarity::code));
            previous = current;
        }
        result.push(ch);
    }
    result.trim().to_owned()
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PetName {
    pub level: u32,
    pub name: String,
    pub rarity: Rarity,
    /// None means no visible marker, not a resolved default skin.
    pub skin_tag: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Amount {
    pub value: f64,
    pub exact: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Xp {
    Unknown,
    MaxedWithoutOverflow,
    Progress {
        /// XP within the displayed level, NOT lifetime XP.
        current: Amount,
        next: Option<Amount>,
        percentage: Option<f64>,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pet {
    pub identity: PetName,
    pub display: Text,
    pub held_item: Option<Text>,
    pub xp: Xp,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LevelProgress {
    pub internal_name: String,
    pub maximum_level: u32,
    /// None for MAX LEVEL without overflow: never fabricate lifetime XP.
    pub total: Option<f64>,
    pub current: Option<f64>,
    pub needed: Option<f64>,
}

fn constants() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../data/skyblock_core/skysoft_pet_constants.json"
        ))
        .expect("bundled Skysoft public pet constants")
    })
}

/// PetLevels.fullTree/rarityOffset and PetRepository.levelToXp. Name lookup
/// must exist in the bundled repository: unknown names never become a Tiger,
/// a generic skull or a made-up level curve.
fn level_curve(name: &PetName) -> Option<(String, u32, Vec<f64>, usize)> {
    let c = &constants()["data"];
    let candidate = name.name.to_ascii_uppercase().replace(' ', "_");
    let internal = if c["pet_types"].get(&candidate).is_some() {
        candidate
    } else {
        c["id_to_display_name"]
            .as_object()?
            .iter()
            .find(|(_, value)| value.as_str() == Some(name.name.as_str()))?
            .0
            .clone()
    };
    let custom = &c["custom_pet_leveling"][&internal];
    let maximum = custom["max_level"].as_u64().unwrap_or(100) as u32;
    let offset = custom["rarity_offset"][name.rarity.key()]
        .as_u64()
        .or_else(|| c["pet_rarity_offset"][name.rarity.key()].as_u64())? as usize;
    let mut levels = c["pet_levels"]
        .as_array()?
        .iter()
        .map(Value::as_f64)
        .collect::<Option<Vec<_>>>()?;
    if let Some(extra) = custom["pet_levels"].as_array() {
        levels.extend(
            extra
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<_>>>()?,
        );
    }
    Some((internal, maximum, levels, offset))
}

impl Pet {
    pub fn level_progress(&self) -> Option<LevelProgress> {
        let (internal_name, maximum_level, levels, offset) = level_curve(&self.identity)?;
        if self.xp == Xp::Unknown {
            return Some(LevelProgress {
                internal_name,
                maximum_level,
                total: None,
                current: None,
                needed: None,
            });
        }
        let level = self.identity.level;
        if level == 0 || level > maximum_level {
            return None;
        }
        let base = levels
            .get(offset..offset + level as usize - 1)?
            .iter()
            .sum::<f64>();
        match self.xp {
            Xp::MaxedWithoutOverflow if level == maximum_level => Some(LevelProgress {
                internal_name,
                maximum_level,
                total: None,
                current: None,
                needed: None,
            }),
            Xp::Progress {
                current: Amount { value, exact: true },
                ..
            } => {
                if level == maximum_level {
                    // This is overflow XP; whether to show it is a text setting.
                    return Some(LevelProgress {
                        internal_name,
                        maximum_level,
                        total: Some(base + value),
                        current: Some(value),
                        needed: None,
                    });
                }
                let needed = *levels.get(offset + level as usize - 1)?;
                // A stale widget during a level transition must not publish
                // an impossible percentage or be treated as a different pet.
                if value >= needed {
                    return None;
                }
                Some(LevelProgress {
                    internal_name,
                    maximum_level,
                    total: Some(base + value),
                    current: Some(value),
                    needed: Some(needed),
                })
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Observation {
    /// Includes truncated, malformed, ambiguous and not-yet-loaded widgets.
    Missing,
    Empty,
    Present(Pet),
}

/// Flatten literal components while retaining the effective colour of each
/// UTF-8 character. Legacy formatting is decoded only for parsing: the original
/// Text is kept unmodified for future display, click and hover preservation.
#[derive(Default)]
struct Line {
    text: String,
    colors: Vec<(usize, Option<Rarity>)>,
}
impl Line {
    fn slice(&self, start: usize, end: usize) -> Self {
        Self {
            text: self.text[start..end].into(),
            colors: self
                .colors
                .iter()
                .filter(|(at, _)| *at >= start && *at < end)
                .map(|(at, c)| (at - start, *c))
                .collect(),
        }
    }
    fn from_text(text: &Text) -> Self {
        let mut line = Self::default();
        line.append(text, None);
        line
    }
    fn append(&mut self, text: &Text, inherited: Option<Rarity>) {
        let base = text.style.color.as_ref().map_or(inherited, |color| {
            Rarity::from_color(&color.to_ascii_lowercase())
        });
        if let TextContent::Literal(s) = &text.content {
            let mut color = base;
            let mut chars = s.chars();
            while let Some(c) = chars.next() {
                if c == '§' {
                    if let Some(code) = chars.next() {
                        let code = code.to_ascii_lowercase();
                        if code == 'r' {
                            color = base;
                        } else if code.is_ascii_hexdigit() {
                            color = Rarity::from_color(&code.to_string());
                        }
                    }
                    continue;
                }
                self.colors.push((self.text.len(), color));
                self.text.push(c);
            }
        }
        for child in &text.children {
            self.append(child, base);
        }
    }
    fn rarity_at(&self, byte: usize) -> Option<Rarity> {
        self.colors.iter().find(|(at, _)| *at == byte)?.1
    }
}

fn name(line: &Line) -> Option<PetName> {
    let tail = line.text.trim_start().strip_prefix("[Lvl ")?;
    let (level, mut pet) = tail.split_once("] ")?;
    let level: u32 = level.replace(',', "").parse().ok()?;
    if level == 0 {
        return None;
    }
    let mut skin_tag = None;
    if pet.starts_with('[') {
        let (tag, rest) = pet.split_once("] ")?;
        let digits = tag.strip_prefix('[')?.strip_suffix('✦')?;
        if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        skin_tag = Some(format!("[{digits}✦]"));
        pet = rest;
    }
    if let Some(without_skin) = pet.strip_suffix(" ✦") {
        pet = without_skin;
        // A trailing symbol and an alternate numbered skin may coexist.
        if skin_tag.is_none() {
            skin_tag = Some("✦".into());
        }
    }
    if pet.is_empty()
        || !pet
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '-'))
    {
        return None;
    }
    let at = line.text.len()
        - if line.text.ends_with(" ✦") {
            " ✦".len()
        } else {
            0
        }
        - pet.len();
    let rarity = line.rarity_at(at)?;
    Some(PetName {
        level,
        name: pet.into(),
        rarity,
        skin_tag,
    })
}

fn amount(raw: &str) -> Option<Amount> {
    if raw.is_empty()
        || !raw
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b',' | b'.' | b'k' | b'M'))
    {
        return None;
    }
    let (digits, factor, exact) = if let Some(s) = raw.strip_suffix('k') {
        (s, 1_000.0, false)
    } else if let Some(s) = raw.strip_suffix('M') {
        (s, 1_000_000.0, false)
    } else {
        (raw, 1.0, true)
    };
    let value = digits.replace(',', "").parse::<f64>().ok()? * factor;
    (value.is_finite() && value >= 0.0 && value <= 9_007_199_254_740_991.0)
        .then_some(Amount { value, exact })
}

fn xp(line: &str) -> Option<Xp> {
    let line = line.strip_prefix(' ')?;
    if line == "MAX LEVEL" {
        return Some(Xp::MaxedWithoutOverflow);
    }
    let (values, rest) = line.split_once(" XP")?;
    let percentage = if rest.is_empty() {
        None
    } else {
        let raw = rest.strip_prefix(" (")?.strip_suffix("%)")?;
        if !raw.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
            return None;
        }
        let value: f64 = raw.parse().ok()?;
        if !value.is_finite() || !(0.0..=100.0).contains(&value) {
            return None;
        }
        Some(value)
    };
    let values = values.strip_prefix('+').unwrap_or(values);
    let (current, next) = if let Some((a, b)) = values.split_once('/') {
        (amount(a)?, Some(amount(b)?))
    } else {
        (amount(values)?, None)
    };
    if next.is_some_and(|n| n.value <= 0.0) {
        return None;
    }
    Some(Xp::Progress {
        current,
        next,
        percentage,
    })
}

pub(super) fn observe(lines: &[Text]) -> Observation {
    let plain: Vec<_> = lines.iter().map(Line::from_text).collect();
    let headers: Vec<_> = plain
        .iter()
        .enumerate()
        .filter(|(_, l)| l.text.trim() == "Pet:")
        .map(|(i, _)| i)
        .collect();
    // Do not select one arbitrarily if two independent widgets are present.
    let [header] = headers.as_slice() else {
        return Observation::Missing;
    };
    let i = header + 1;
    let Some(pet_line) = plain.get(i) else {
        return Observation::Missing;
    };
    if pet_line.text.trim() == "No pet selected" {
        return Observation::Empty;
    }
    let Some(identity) = name(pet_line) else {
        return Observation::Missing;
    };
    let Some(next) = plain.get(i + 1) else {
        return Observation::Missing;
    };
    let (held_item, parsed) = if let Some(value) = xp(&next.text) {
        (None, value)
    } else {
        if next.text.trim().is_empty() {
            return Observation::Missing;
        }
        let Some(value) = plain.get(i + 2).and_then(|l| xp(&l.text)) else {
            return Observation::Missing;
        };
        (Some(lines[i + 1].clone()), value)
    };
    Observation::Present(Pet {
        identity,
        display: lines[i].clone(),
        held_item,
        xp: parsed,
    })
}

fn identity_only(lines: &[Text]) -> Option<Pet> {
    let mut headers = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| Line::from_text(line).text.trim() == "Pet:");
    let (index, _) = headers.next()?;
    if headers.next().is_some() {
        return None;
    }
    let display = lines.get(index + 1)?.clone();
    let identity = name(&Line::from_text(&display))?;
    Some(Pet {
        identity,
        display,
        held_item: None,
        xp: Xp::Unknown,
    })
}

/// Session-local input, deliberately not a replacement for Skysoft's full
/// profile/UUID storage reconciliation. Keeps positive evidence across island
/// changes, and never invents missing XP.
#[derive(Default)]
pub(super) struct Tracker {
    observed: Option<(Instant, Observation)>,
    progress: Option<LevelProgress>,
    expected: Option<(Instant, PetName)>,
    despawned: Option<PetName>,
    visual: Option<VisualEvidence>,
}
#[derive(Clone)]
pub(super) struct VisualEvidence {
    identity: PetName,
    pub skin: Option<String>,
    pub stack: ItemStack,
}
fn same_visual(a: &PetName, b: &PetName) -> bool {
    a.name == b.name && a.rarity == b.rarity && a.skin_tag == b.skin_tag
}
impl Tracker {
    pub const fn new() -> Self {
        Self {
            observed: None,
            progress: None,
            expected: None,
            despawned: None,
            visual: None,
        }
    }
    pub fn update(&mut self, lines: &[Text], now: Instant) {
        let mut observed = observe(lines);
        if observed == Observation::Missing {
            let Some(pet) = identity_only(lines) else {
                return;
            };
            if self
                .current(now)
                .is_some_and(|known| known.identity == pet.identity)
            {
                return;
            }
            observed = Observation::Present(pet);
        }
        if matches!((&observed, &self.despawned), (Observation::Present(pet), Some(previous)) if same_equipped(&pet.identity, previous))
        {
            return;
        }
        self.despawned = None;
        if let Some((at, wanted)) = &self.expected {
            if now.saturating_duration_since(*at) <= Duration::from_secs(5) {
                if !matches!(&observed,Observation::Present(p) if same_equipped(&p.identity,wanted))
                {
                    // A chat/menu assertion takes precedence over a stale Tab.
                    return;
                }
            } else {
                self.expected = None;
            }
        }
        if !matches!(&observed,Observation::Present(p)
            if self.visual.as_ref().is_some_and(|v|same_visual(&v.identity,&p.identity)))
        {
            self.visual = None;
        }
        if let Some((at, previous)) = &mut self.observed
            && *previous == observed
        {
            *at = now;
            return;
        }
        self.progress = match &observed {
            Observation::Present(pet) => pet.level_progress(),
            _ => None,
        };
        self.observed = Some((now, observed));
    }
    pub fn current(&self, _now: Instant) -> Option<&Pet> {
        let (_, Observation::Present(pet)) = self.observed.as_ref()? else {
            return None;
        };
        Some(pet)
    }
    pub fn resolved(&self, now: Instant) -> Option<(&Pet, &LevelProgress)> {
        Some((self.current(now)?, self.progress.as_ref()?))
    }
    pub fn visual(&self, now: Instant) -> Option<&VisualEvidence> {
        let pet = self.current(now)?;
        self.visual
            .as_ref()
            .filter(|v| same_visual(&v.identity, &pet.identity))
    }
    /// Only call for server system messages, never arbitrary player chat.
    pub fn chat(&mut self, message: &Text, now: Instant) {
        let line = Line::from_text(message);
        if line.text.starts_with("You despawned your ") {
            let previous = self.current(now).map(|pet| pet.identity.clone());
            *self = Self::new();
            self.despawned = previous;
            return;
        }
        if line.text.starts_with("Your profile was changed to: ") {
            *self = Self::new();
            return;
        }
        let parsed = if let Some(rest) = line.text.strip_prefix("Autopet equipped your") {
            let Some(end) = rest.find('!') else {
                return;
            };
            if !matches!(rest[end..].trim_end(), "!" | "! VIEW RULE") {
                return;
            }
            let start = line.text.len() - rest.len();
            name(&line.slice(start, start + end))
        } else if let Some(rest) = line.text.strip_prefix("You summoned your ") {
            if !rest.ends_with('!') {
                return;
            }
            let start = line.text.len() - rest.len();
            let mut pet = line.slice(start, line.text.len() - 1);
            let prefix = " [Lvl 1] ";
            pet.text = format!("{prefix}{}", pet.text);
            for (at, _) in &mut pet.colors {
                *at += prefix.len();
            }
            name(&pet).map(|mut identity| {
                identity.level = 0;
                identity
            })
        } else {
            None
        };
        if let Some(identity) = parsed {
            self.despawned = None;
            self.expected = Some((now, identity.clone()));
            if self
                .current(now)
                .is_none_or(|pet| !same_equipped(&pet.identity, &identity))
            {
                let display = if identity.level == 0 {
                    format!("§{}{}", identity.rarity.code(), identity.name)
                } else {
                    format!(
                        "§7[Lvl {}] §{}{}",
                        identity.level,
                        identity.rarity.code(),
                        identity.name
                    )
                };
                let pet = Pet {
                    identity,
                    display: Text::literal(display),
                    held_item: None,
                    xp: Xp::Unknown,
                };
                self.progress = pet.level_progress();
                self.observed = Some((now, Observation::Present(pet)));
                self.visual = None;
            }
        }
    }
    pub fn read_menu(&mut self, host: &dyn ClientHost, now: Instant) {
        let Some(title) = host.screen_title() else {
            return;
        };
        let title = super::clean_zone_text(&title);
        if !pet_menu_title(title.trim()) {
            return;
        }
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let Some(kinds) = menu.slot_kinds(host) else {
            return;
        };
        let mut candidates = Vec::new();
        for index in pet_menu_slots() {
            if kinds.get(index) != Some(&MenuSlotKind::Storage) {
                continue;
            }
            let Some(stack) = menu.slot(host, index).flatten() else {
                continue;
            };
            if !active_pet_stack(host, &stack) {
                continue;
            }
            let data = super::economy::custom_data(&stack);
            let Some(raw) = data["petInfo"].as_str() else {
                continue;
            };
            let Ok(info) = serde_json::from_str::<Value>(raw) else {
                continue;
            };
            let Some(display) = stack.display_name(host) else {
                continue;
            };
            let mut line = Line::from_text(&display);
            line.text.insert(0, ' ');
            for (at, _) in &mut line.colors {
                *at += 1;
            }
            let Some(found) = name(&line) else {
                continue;
            };
            if info["tier"].as_str() != Some(found.rarity.key()) {
                continue;
            }
            let skin = info["skin"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(|s| format!("PET_SKIN_{s}"));
            let mut pet = Pet {
                identity: found,
                display,
                xp: Xp::Unknown,
                held_item: stack
                    .lore(host)
                    .into_iter()
                    .find(|line| line.plain().trim().starts_with("Held Item: ")),
            };
            if let Some((internal, maximum, levels, offset)) = level_curve(&pet.identity) {
                if info["type"].as_str() != Some(internal.as_str()) {
                    continue;
                }
                if let Some(exp) = info["exp"]
                    .as_f64()
                    .filter(|value| value.is_finite() && *value >= 0.0)
                    && pet.identity.level <= maximum
                    && let Some(prefix) =
                        levels.get(offset..offset + pet.identity.level as usize - 1)
                    && exp >= prefix.iter().sum::<f64>()
                {
                    pet.xp = Xp::Progress {
                        current: Amount {
                            value: exp - prefix.iter().sum::<f64>(),
                            exact: true,
                        },
                        next: None,
                        percentage: None,
                    };
                }
            }
            candidates.push((pet, skin, stack));
        }
        // Duplicate pets at the same level/XP are not interchangeable.
        if candidates.len() == 1
            && let Some((pet, skin, stack)) = candidates.pop()
            && !self
                .despawned
                .as_ref()
                .is_some_and(|previous| same_equipped(&pet.identity, previous))
            && !self.expected.as_ref().is_some_and(|(at, wanted)| {
                now.saturating_duration_since(*at) <= Duration::from_secs(5)
                    && !same_equipped(&pet.identity, wanted)
            })
        {
            if self.current(now).is_none_or(|observed| {
                observed.identity != pet.identity || observed.xp == Xp::Unknown
            }) || pet.xp != Xp::Unknown
            {
                self.progress = pet.level_progress();
                self.observed = Some((now, Observation::Present(pet.clone())));
            }
            self.visual = Some(VisualEvidence {
                identity: pet.identity,
                skin,
                stack,
            });
        }
    }
}

fn same_equipped(a: &PetName, b: &PetName) -> bool {
    a.name.eq_ignore_ascii_case(&b.name)
        && a.rarity == b.rarity
        && (b.skin_tag.is_none() || a.skin_tag == b.skin_tag)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lines(values: &[&str]) -> Vec<Text> {
        values.iter().map(|s| Text::literal(*s)).collect()
    }
    #[test]
    fn autopet_change_hides_old_pet_until_matching_tab_and_blocks_stale_reversion() {
        let now = Instant::now();
        let mut tracker = Tracker::default();
        let elephant = lines(&["Pet:", " §6[Lvl 2] Elephant", " 15/730 XP"]);
        let tiger = lines(&["Pet:", " §6[Lvl 2] Tiger", " 15/730 XP"]);
        tracker.update(&elephant, now);
        tracker.chat(
            &Text::literal("§cAutopet §eequipped your §7[Lvl 2] §6Tiger§e! §a§lVIEW RULE"),
            now,
        );
        tracker.update(&elephant, now + Duration::from_secs(1));
        assert_eq!(
            tracker
                .current(now + Duration::from_secs(1))
                .unwrap()
                .identity
                .name,
            "Tiger"
        );
        assert_eq!(
            tracker.current(now + Duration::from_secs(1)).unwrap().xp,
            Xp::Unknown
        );
        tracker.update(&tiger, now + Duration::from_secs(2));
        assert_eq!(
            tracker
                .current(now + Duration::from_secs(2))
                .unwrap()
                .identity
                .name,
            "Tiger"
        );
        tracker.update(&elephant, now + Duration::from_millis(2100));
        assert_eq!(
            tracker
                .current(now + Duration::from_millis(2100))
                .unwrap()
                .identity
                .name,
            "Tiger"
        );
        tracker.update(&elephant, now + Duration::from_millis(5001));
        assert_eq!(
            tracker
                .current(now + Duration::from_millis(5001))
                .unwrap()
                .identity
                .name,
            "Elephant"
        );
    }
    #[test]
    fn widget_reads_pet_held_item_and_exact_level_xp_without_guessing_lifetime_xp() {
        let input = lines(&[
            "Other widget",
            "§aPet:",
            " §7[Lvl 99] §6Elephant",
            " §aGreen Bandana",
            " 12,345/1.5M XP (0.8%)",
            "Other widget",
        ]);
        let Observation::Present(pet) = observe(&input) else {
            panic!("widget");
        };
        assert_eq!(pet.identity.name, "Elephant");
        assert_eq!(pet.identity.rarity, Rarity::Legendary);
        assert_eq!(pet.identity.level, 99);
        assert_eq!(pet.display, input[2]);
        assert_eq!(pet.held_item, Some(input[3].clone()));
        assert_eq!(
            pet.xp,
            Xp::Progress {
                current: Amount {
                    value: 12_345.0,
                    exact: true
                },
                next: Some(Amount {
                    value: 1_500_000.0,
                    exact: false
                }),
                percentage: Some(0.8),
            }
        );
    }
    #[test]
    fn component_rarity_inherits_but_an_explicit_unknown_color_does_not() {
        let mut pet = Text::literal(" [Lvl 100] ");
        pet.style.color = Some("gold".into());
        pet.children.push(Text::literal("Golden Dragon"));
        let mut input = vec![Text::literal("Pet:"), pet, Text::literal(" MAX LEVEL")];
        let Observation::Present(result) = observe(&input) else {
            panic!("widget");
        };
        assert_eq!(result.identity.rarity, Rarity::Legendary);
        assert_eq!(result.xp, Xp::MaxedWithoutOverflow);
        input[1].children[0].style.color = Some("red".into());
        assert_eq!(observe(&input), Observation::Missing);
    }
    #[test]
    fn skin_markers_are_retained_without_claiming_to_identify_the_skin() {
        for (raw, tag) in [
            (" §7[Lvl 100] §6Elephant §a✦", "✦"),
            (" §7[Lvl 100] §8[12§a✦§8] §dElephant", "[12✦]"),
        ] {
            let Observation::Present(pet) = observe(&lines(&["Pet:", raw, " MAX LEVEL"])) else {
                panic!("{raw}");
            };
            assert_eq!(pet.identity.name, "Elephant");
            assert_eq!(pet.identity.skin_tag.as_deref(), Some(tag));
        }
    }
    #[test]
    fn missing_widgets_keep_confirmed_pet_but_explicit_empty_clears_it() {
        let now = Instant::now();
        let mut tracker = Tracker::default();
        tracker.update(&lines(&["Pet:", " §6[Lvl 1] Tiger", " 0/100 XP"]), now);
        assert_eq!(tracker.current(now).unwrap().identity.name, "Tiger");
        tracker.update(&[], now + Duration::from_secs(10));
        assert_eq!(
            tracker
                .current(now + Duration::from_secs(10))
                .unwrap()
                .identity
                .name,
            "Tiger"
        );
        tracker.update(&lines(&["Pet:", " No pet selected"]), now);
        assert!(tracker.current(now).is_none());
        for input in [
            lines(&["Pet:"]),
            lines(&["Pet:", " §6[Lvl 1] Tiger", " 0/100 XP", "Pet:"]),
            lines(&["Other:", " §6[Lvl 1] Tiger", " 0/100 XP"]),
        ] {
            assert_eq!(observe(&input), Observation::Missing);
            tracker.update(&input, now);
            assert!(tracker.current(now).is_none());
        }
    }
    #[test]
    fn rounded_values_invalid_progress_and_expiry_are_distinct() {
        let now = Instant::now();
        let mut tracker = Tracker::default();
        tracker.update(
            &lines(&["Pet:", " §9[Lvl 10] Rock", " +1.2k/20,000 XP"]),
            now,
        );
        let Xp::Progress { current, .. } = tracker.current(now).unwrap().xp else {
            panic!("progress");
        };
        assert_eq!(
            current,
            Amount {
                value: 1_200.0,
                exact: false
            }
        );
        assert!(tracker.current(now + Duration::from_millis(500)).is_some());
        for raw in [
            " -1/100 XP",
            " NaN XP",
            " 1/0 XP",
            " 1/100 XP (101%)",
            " 1/100 XP trailing",
        ] {
            assert_eq!(
                observe(&lines(&["Pet:", " §9[Lvl 10] Rock", raw])),
                Observation::Missing
            );
        }
    }
    #[test]
    fn level_curves_handle_rarity_custom_dragons_bingo_and_unknown_names() {
        let read = |raw: &str, xp: &str| {
            let Observation::Present(pet) = observe(&lines(&["Pet:", raw, xp])) else {
                panic!("widget");
            };
            pet.level_progress()
        };
        let common = read(" §f[Lvl 2] Elephant", " 10/110 XP").unwrap();
        assert_eq!(common.total, Some(110.0));
        assert_eq!(common.needed, Some(110.0));
        let legendary = read(" §6[Lvl 2] Elephant", " 10/730 XP").unwrap();
        assert_eq!(legendary.total, Some(670.0));
        assert_eq!(legendary.needed, Some(730.0));
        let bingo = read(" §6[Lvl 2] Bingo", " 10/110 XP").unwrap();
        assert_eq!(bingo.total, Some(110.0)); // all Bingo rarities use offset zero
        let dragon = read(" §6[Lvl 101] Golden Dragon", " 10/1.9M XP").unwrap();
        assert_eq!(dragon.maximum_level, 200);
        assert_eq!(dragon.needed, Some(1_886_700.0));
        assert!(read(" §6[Lvl 100] Golden Dragon", " MAX LEVEL").is_none());
        assert!(read(" §6[Lvl 2] Unknown New Pet", " 10/110 XP").is_none());
        assert!(read(" §6[Lvl 201] Golden Dragon", " MAX LEVEL").is_none());
        assert!(read(" §6[Lvl 2] Elephant", " 730/730 XP").is_none());
    }
    #[test]
    fn maxed_missing_overflow_and_rounded_xp_do_not_become_exact_lifetime_values() {
        let mut tracker = Tracker::default();
        let now = Instant::now();
        tracker.update(
            &lines(&["Pet:", " §6[Lvl 100] Elephant", " MAX LEVEL"]),
            now,
        );
        assert_eq!(tracker.resolved(now).unwrap().1.total, None);
        tracker.update(
            &lines(&["Pet:", " §6[Lvl 99] Elephant", " 1.2k/1.5M XP"]),
            now,
        );
        assert!(tracker.current(now).is_some());
        assert!(tracker.resolved(now).is_none());
        tracker.update(&lines(&["Pet:", " §6[Lvl 2] Elephant", " 15/730 XP"]), now);
        assert_eq!(tracker.resolved(now).unwrap().1.total, Some(675.0));
        tracker.update(&lines(&["Pet:", " No pet selected"]), now);
        assert!(tracker.resolved(now).is_none());
    }
}
