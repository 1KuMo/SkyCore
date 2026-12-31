//! Skyblocker party observation and leap clicks, with the user's fixed role order.
use mod_api::{ClientHost, MenuRef};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Archer,
    Berserker,
    Healer,
    Mage,
    Tank,
}

impl Role {
    pub const ORDER: [Self; 5] = [
        Self::Archer,
        Self::Berserker,
        Self::Healer,
        Self::Mage,
        Self::Tank,
    ];
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "archer" => Some(Self::Archer),
            "berserk" | "berserker" => Some(Self::Berserker),
            "healer" => Some(Self::Healer),
            "mage" => Some(Self::Mage),
            "tank" => Some(Self::Tank),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Archer => "Archer",
            Self::Berserker => "Berserker",
            Self::Healer => "Healer",
            Self::Mage => "Mage",
            Self::Tank => "Tank",
        }
    }
    pub fn color(self) -> u32 {
        0xff000000
            | match self {
                Self::Archer => 15541262,
                Self::Berserker => 16407318,
                Self::Healer => 8523217,
                Self::Mage => 3589859,
                Self::Tank => 1279767,
            }
    }
}

pub fn slots(own: Option<Role>) -> Vec<Role> {
    Role::ORDER
        .into_iter()
        .filter(|r| Some(*r) != own)
        .collect()
}

fn tab_player(text: &str) -> Option<(&str, Option<Role>)> {
    let (left, right) = text.rsplit_once('(')?;
    let class = right.strip_suffix(')')?.split_whitespace().next()?;
    let role = Role::parse(class);
    if role.is_none() && class != "EMPTY" && class != "DEAD" {
        return None;
    }
    let mut parts = left.split_whitespace();
    let level = parts.next()?.strip_prefix('[')?.strip_suffix(']')?;
    if level.is_empty() || !level.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let first = parts.next()?;
    let name = if first.starts_with('[') {
        parts.next()?
    } else {
        first
    };
    if !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return None;
    }
    Some((name, role))
}

struct Member {
    role: Option<Role>,
    alive: bool,
    online: bool,
    ghost: Option<Instant>,
}

#[derive(Default)]
pub struct Party {
    members: HashMap<String, Member>,
    local: String,
    pub own: Option<Role>,
}

impl Party {
    pub fn assigned_names(&self) -> [Option<String>; 4] {
        let Some(own) = self.own.filter(|_| !self.local.is_empty()) else {
            return std::array::from_fn(|_| None);
        };
        let index = |role| Role::ORDER.iter().position(|r| *r == role).unwrap();
        let positions = slots(Some(own));
        let roles = std::array::from_fn(|i| index(positions[i]));
        let roster = self
            .members
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case(&self.local))
            .filter_map(|(name, member)| Some((name.clone(), index(member.role?))))
            .collect::<Vec<_>>();
        crate::leap_slots::assign(roles, &roster)
    }

    /// Only a live, currently observed dungeon teammate can receive an outline.
    /// This deliberately does not infer a class from the entity's name.
    pub fn outline_role(&self, name: &str) -> Option<Role> {
        let member = self.members.get(name)?;
        (member.online && member.alive)
            .then_some(member.role)
            .flatten()
    }

    pub fn observe_tab(&mut self, local: &str, tab: Option<&mod_api::ClientTabList>) {
        self.local.clear();
        self.local.push_str(local);
        for member in self.members.values_mut() {
            member.online = false;
        }
        if let Some(tab) = tab {
            for entry in &tab.entries {
                let display = entry.display.plain();
                let plain = super::hud_parsing::borrow_clean_zone_text(&display);
                let Some((name, role)) = tab_player(plain.trim()) else {
                    continue;
                };
                let member = self.members.entry(name.to_owned()).or_insert(Member {
                    role,
                    alive: false,
                    online: true,
                    ghost: None,
                });
                member.online = true;
                if member
                    .ghost
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
                {
                    if role.is_some() {
                        member.role = role;
                    }
                    member.alive = role.is_some();
                }
                if name == local {
                    self.own = member.role;
                }
            }
        }
    }
    pub fn ghost(&mut self, line: &str, local: &str) {
        let Some((prefix, _)) = line.split_once(" became a ghost.") else {
            return;
        };
        let Some(rest) = prefix.split_once('☠').map(|(_, s)| s.trim()) else {
            return;
        };
        let Some(name) = rest.split_whitespace().next() else {
            return;
        };
        let name = if name == "You" { local } else { name };
        if let Some(member) = self.members.get_mut(name) {
            member.alive = false;
            member.ghost = Some(Instant::now());
        }
    }
    pub fn targets(&self, host: &dyn ClientHost, menu: MenuRef) -> Option<Vec<Target>> {
        let own = crate::client_local_name(host).unwrap_or_default();
        let roles = menu.slot_kinds(host)?;
        let mut targets = Vec::new();
        for (index, kind) in roles.iter().enumerate() {
            if matches!(kind, mod_api::MenuSlotKind::Player(_)) {
                continue;
            }
            let Some(stack) = menu.slot(host, index).flatten() else {
                continue;
            };
            if mod_api::__private::item_key_id(stack.item()).as_deref()
                != Some("minecraft:player_head")
            {
                continue;
            }
            let name = super::clean_zone_text(&stack.display_name_plain(host).unwrap_or_default());
            let name = menu_player_name(&name);
            let Some(name) = name else { continue };
            if name.eq_ignore_ascii_case(&own) {
                continue;
            }
            let mut matching = self
                .members
                .iter()
                .filter(|(known, _)| known.eq_ignore_ascii_case(name));
            let member = matching
                .next()
                .map(|(_, member)| member)
                .filter(|_| matching.next().is_none());
            // The currently open server menu is authoritative for availability.
            // A delayed or temporarily missing Tab row must not veto a head.
            let lore: Vec<_> = stack
                .lore(host)
                .into_iter()
                .map(|line| super::clean_zone_text(&line.plain()))
                .collect();
            let status = lore_status(&lore);
            targets.push(Target {
                name: name.to_owned(),
                role: member
                    .and_then(|member| member.role)
                    .or_else(|| lore_role(&lore)),
                status,
                slot: index,
            });
        }
        Some(targets)
    }

    pub fn menu_assignments(&self, targets: &[Target]) -> [Option<String>; 4] {
        let mut assigned = self.assigned_names();
        let positions = slots(self.own);
        for target in targets.iter().filter(|target| target.status.is_none()) {
            if assigned
                .iter()
                .flatten()
                .any(|name| name.eq_ignore_ascii_case(&target.name))
            {
                continue;
            }
            let open = |i: usize| {
                assigned[i]
                    .as_deref()
                    .is_none_or(|name| target_named(targets, name).is_none())
            };
            let position = (0..4)
                .find(|&i| open(i) && target.role == positions.get(i).copied())
                .or_else(|| (0..4).find(|&i| assigned[i].is_none()))
                .or_else(|| (0..4).find(|&i| open(i)));
            if let Some(position) = position {
                assigned[position] = Some(target.name.clone());
            }
        }
        assigned
    }
}

fn menu_player_name(label: &str) -> Option<&str> {
    let mut name = label.trim();
    if name.starts_with('[') {
        name = name.split_once("] ")?.1.trim();
    }
    ((1..=16).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        .then_some(name)
}

fn lore_role(lore: &[String]) -> Option<Role> {
    lore.iter().find_map(|line| {
        let line = line.trim();
        Role::parse(line).or_else(|| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case("Class").then_some(())?;
            Role::parse(value.split_whitespace().next()?)
        })
    })
}

fn lore_status(lore: impl IntoIterator<Item = impl AsRef<str>>) -> Option<&'static str> {
    let mut status = None;
    for line in lore {
        let has = |needle: &[u8]| {
            line.as_ref()
                .as_bytes()
                .windows(needle.len())
                .any(|part| part.eq_ignore_ascii_case(needle))
        };
        if has(b"dead") {
            return Some("dead");
        }
        if status.is_none() && has(b"offline") {
            status = Some("offline");
        }
    }
    status
}

pub struct Target {
    pub name: String,
    pub role: Option<Role>,
    pub status: Option<&'static str>,
    pub slot: usize,
}

pub fn target_named<'a>(targets: &'a [Target], name: &str) -> Option<&'a Target> {
    let mut matching = targets.iter().filter(|t| t.name.eq_ignore_ascii_case(name));
    let target = matching.next()?;
    matching.next().is_none().then_some(target)
}

pub fn overlay_ready(targets: &[Target], assigned: &[Option<String>; 4]) -> bool {
    targets.iter().any(|target| target.status.is_none())
        && targets.iter().all(|target| {
            target.status.is_some()
                || (assigned
                    .iter()
                    .flatten()
                    .any(|name| name.eq_ignore_ascii_case(&target.name))
                    && target_named(targets, &target.name).is_some())
        })
}

pub fn hit([x, y, w, h]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lore_status_is_line_local_and_dead_takes_precedence() {
        assert_eq!(lore_status(["DE", "AD", "Off", "line"]), None);
        assert_eq!(lore_status(["Mage"]), None);
        assert_eq!(lore_status(["Status: oFFLiNe"]), Some("offline"));
        let lore = ["Offline", "Status: DeAd"]
            .into_iter()
            .chain(std::iter::from_fn(|| -> Option<&str> {
                panic!("read past a definitive status")
            }));
        assert_eq!(lore_status(lore), Some("dead"));
    }
    #[test]
    fn outlines_require_an_online_living_party_member_with_a_known_role() {
        let mut party = Party::default();
        party.members.insert(
            "Teammate".into(),
            Member {
                role: Some(Role::Tank),
                alive: true,
                online: true,
                ghost: None,
            },
        );
        assert_eq!(party.outline_role("Teammate"), Some(Role::Tank));
        assert_eq!(party.outline_role("MageNPC"), None);
        party.members.get_mut("Teammate").unwrap().online = false;
        assert_eq!(party.outline_role("Teammate"), None);
        let member = party.members.get_mut("Teammate").unwrap();
        member.online = true;
        member.alive = false;
        assert_eq!(party.outline_role("Teammate"), None);
    }

    #[test]
    fn fixed_role_slots_do_not_depend_on_party_size_or_deaths() {
        assert_eq!(
            slots(Some(Role::Archer)),
            vec![Role::Berserker, Role::Healer, Role::Mage, Role::Tank]
        );
        assert_eq!(
            slots(Some(Role::Mage)),
            vec![Role::Archer, Role::Berserker, Role::Healer, Role::Tank]
        );
    }
    #[test]
    fn parses_ranked_party_entries_and_ghost_entries_only() {
        assert_eq!(
            tab_player("[300] [MVP] Player_1 (Healer XX)"),
            Some(("Player_1", Some(Role::Healer)))
        );
        assert_eq!(tab_player("[30] Player (EMPTY)"), Some(("Player", None)));
        assert_eq!(tab_player("Other tab text (Mage)"), None);
    }
    #[test]
    fn duplicate_roles_are_not_silently_redirected() {
        let targets = vec![
            Target {
                name: "a".into(),
                role: Some(Role::Mage),
                status: None,
                slot: 1,
            },
            Target {
                name: "b".into(),
                role: Some(Role::Mage),
                status: None,
                slot: 2,
            },
        ];
        assert_eq!(target_named(&targets, "a").unwrap().slot, 1);
        assert_eq!(target_named(&targets, "b").unwrap().slot, 2);
        assert!(target_named(&targets, "missing").is_none());
    }

    #[test]
    fn menu_targets_stay_usable_before_the_tab_loads() {
        let targets = [
            Target {
                name: "Tank".into(),
                role: Some(Role::Tank),
                status: None,
                slot: 12,
            },
            Target {
                name: "Live".into(),
                role: None,
                status: None,
                slot: 14,
            },
        ];
        let mut party = Party::default();
        assert!(overlay_ready(&targets, &party.menu_assignments(&targets)));
        party.own = Some(Role::Mage);
        assert_eq!(party.menu_assignments(&targets)[3].as_deref(), Some("Tank"));
        assert_eq!(menu_player_name("[MVP+] A_player"), Some("A_player"));
        assert_eq!(menu_player_name("Spirit Leap"), None);
        assert_eq!(
            lore_role(&["Class: Berserk XII".into()]),
            Some(Role::Berserker)
        );
    }

    #[test]
    fn deaths_and_disconnects_keep_duplicate_class_assignments_reserved() {
        let mut party = Party::default();
        party.local = "Local".into();
        party.own = Some(Role::Archer);
        for (name, role) in [
            ("First", Role::Mage),
            ("Second", Role::Mage),
            ("Bers", Role::Berserker),
            ("Tank", Role::Tank),
        ] {
            party.members.insert(
                name.into(),
                Member {
                    role: Some(role),
                    alive: true,
                    online: true,
                    ghost: None,
                },
            );
        }
        let before = party.assigned_names();
        assert_eq!(
            before,
            [
                Some("Bers".into()),
                Some("Second".into()),
                Some("First".into()),
                Some("Tank".into()),
            ]
        );
        party.ghost("☠ First became a ghost.", "Local");
        party.members.get_mut("Second").unwrap().online = false;
        assert_eq!(party.assigned_names(), before);
        assert!(target_named(&[], "First").is_none());
    }

    #[test]
    fn ghost_chat_preserves_the_known_role_and_resolves_you_to_local_name() {
        let mut party = Party::default();
        party.members.insert(
            "Local".into(),
            Member {
                role: Some(Role::Archer),
                alive: true,
                online: true,
                ghost: None,
            },
        );
        party.ghost(" ☠ You were killed and became a ghost.", "Local");
        let member = &party.members["Local"];
        assert_eq!(member.role, Some(Role::Archer));
        assert!(!member.alive);
        assert!(member.ghost.is_some());
        assert_eq!(slots(member.role)[1], Role::Healer);
    }
}
