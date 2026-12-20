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
    pub own: Option<Role>,
    pub own_alive: bool,
}

impl Party {
    /// Only a live, currently observed dungeon teammate can receive an outline.
    /// This deliberately does not infer a class from the entity's name.
    pub fn outline_role(&self, name: &str) -> Option<Role> {
        let member = self.members.get(name)?;
        (member.online && member.alive)
            .then_some(member.role)
            .flatten()
    }

    pub fn observe(&mut self, host: &dyn ClientHost) {
        let local = crate::client_local_name(host).unwrap_or_default();
        self.own_alive = false;
        for member in self.members.values_mut() {
            member.online = false;
        }
        if let Some(tab) = host.client_session().client_tab_list() {
            for entry in tab.entries {
                let plain = super::clean_zone_text(&entry.display.plain());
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
                    self.own_alive = member.alive;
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
    pub fn targets(&self, host: &dyn ClientHost, menu: MenuRef) -> Vec<Target> {
        let own = crate::client_local_name(host).unwrap_or_default();
        let roles = menu.slot_kinds(host).unwrap_or_default();
        let mut targets = Vec::new();
        for (index, kind) in roles.iter().enumerate() {
            if matches!(kind, mod_api::MenuSlotKind::Player(_)) {
                continue;
            }
            let Some(Some(stack)) = menu.slot(host, index) else {
                continue;
            };
            if mod_api::__private::item_key_id(stack.item()).as_deref()
                != Some("minecraft:player_head")
            {
                continue;
            }
            let name = super::clean_zone_text(&stack.display_name_plain(host).unwrap_or_default());
            if name == own {
                continue;
            }
            let Some(member) = self.members.get(&name) else {
                continue;
            };
            let Some(role) = member.role else {
                continue;
            };
            let lore = stack
                .lore(host)
                .iter()
                .map(|t| t.plain())
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            let status = if !member.alive || lore.contains("dead") {
                Some("dead")
            } else if !member.online || lore.contains("offline") {
                Some("offline")
            } else {
                None
            };
            targets.push(Target {
                name,
                role,
                status,
                slot: index,
            });
        }
        targets
    }
}

pub struct Target {
    pub name: String,
    pub role: Role,
    pub status: Option<&'static str>,
    pub slot: usize,
}

/// Never pick an arbitrary player when two teammates have the same class.
pub fn target_for(targets: &[Target], role: Role) -> Option<&Target> {
    let mut matching = targets.iter().filter(|t| t.role == role);
    let target = matching.next()?;
    if matching.next().is_some() {
        None
    } else {
        Some(target)
    }
}

pub fn clickable_slot(targets: &[Target], own: Option<Role>, index: usize) -> Option<usize> {
    let own = own?;
    let roles = slots(Some(own));
    target_for(targets, *roles.get(index)?)
        .filter(|t| t.status.is_none())
        .map(|t| t.slot)
}

pub fn hit([x, y, w, h]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let targets = vec![Target {
            name: "healer".into(),
            role: Role::Healer,
            status: Some("dead"),
            slot: 12,
        }];
        assert!(target_for(&targets, slots(Some(Role::Archer))[0]).is_none());
        assert_eq!(
            target_for(&targets, slots(Some(Role::Archer))[1])
                .unwrap()
                .status,
            Some("dead")
        );
        assert_eq!(
            target_for(&targets, slots(Some(Role::Mage))[2])
                .unwrap()
                .slot,
            12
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
                role: Role::Mage,
                status: None,
                slot: 1,
            },
            Target {
                name: "b".into(),
                role: Role::Mage,
                status: None,
                slot: 2,
            },
        ];
        assert!(target_for(&targets, Role::Mage).is_none());
    }

    #[test]
    fn manual_shortcuts_never_click_dead_offline_missing_or_unknown_targets() {
        let mut targets = vec![Target {
            name: "healer".into(),
            role: Role::Healer,
            status: Some("dead"),
            slot: 12,
        }];
        assert_eq!(clickable_slot(&targets, Some(Role::Archer), 1), None);
        targets[0].status = Some("offline");
        assert_eq!(clickable_slot(&targets, Some(Role::Mage), 2), None);
        targets[0].status = None;
        assert_eq!(clickable_slot(&targets, Some(Role::Archer), 1), Some(12));
        assert_eq!(clickable_slot(&targets, Some(Role::Mage), 2), Some(12));
        assert_eq!(clickable_slot(&targets, Some(Role::Mage), 1), None);
        assert_eq!(clickable_slot(&targets, Some(Role::Mage), 4), None);
        assert_eq!(clickable_slot(&targets, None, 2), None);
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
