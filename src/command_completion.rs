//! Local completions for Hypixel search commands and the native profile viewer.
use crate::{clean_zone_text, economy::Market, party_helper, profile_viewer::valid_name};
use mod_api::{
    Text,
    text::{TextClick, TextHover},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

static SKYBLOCK: AtomicBool = AtomicBool::new(false);
static HYPIXEL: AtomicBool = AtomicBool::new(false);
static PROFILE_VIEWER: AtomicBool = AtomicBool::new(true);
static ENABLED: AtomicBool = AtomicBool::new(true);
static FRIENDS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static ITEMS: Mutex<ItemNames> = Mutex::new(ItemNames {
    revision: None,
    bazaar: BTreeMap::new(),
    auction: BTreeMap::new(),
});

struct ItemNames {
    revision: Option<u64>,
    bazaar: BTreeMap<String, String>,
    auction: BTreeMap<String, String>,
}

pub fn scope(skyblock: bool, hypixel: bool) {
    SKYBLOCK.store(skyblock, Ordering::Relaxed);
    if HYPIXEL.swap(hypixel, Ordering::Relaxed) && !hypixel {
        FRIENDS.lock().unwrap().clear();
    }
}

pub fn configure(enabled: bool, profile_viewer: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
    PROFILE_VIEWER.store(profile_viewer, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn observe_friends(message: &Text, line: &str) {
    if !enabled() || !HYPIXEL.load(Ordering::Relaxed) {
        return;
    }
    for line in line.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix("You are now friends with ")
            .map(|name| name.trim_end_matches(['.', '!']))
            .filter(|name| valid_name(name))
        {
            FRIENDS.lock().unwrap().insert(name.to_owned());
        } else if let Some(name) = line
            .strip_prefix("You removed ")
            .and_then(|line| line.strip_suffix(" from your friends list!"))
            .filter(|name| valid_name(name))
        {
            FRIENDS
                .lock()
                .unwrap()
                .retain(|friend| !friend.eq_ignore_ascii_case(name));
        }
    }
    if !line
        .lines()
        .any(|line| line.trim_start().starts_with("Friends (Page "))
    {
        return;
    }
    let mut nodes = vec![message];
    let mut friends = FRIENDS.lock().unwrap();
    while let Some(node) = nodes.pop() {
        nodes.extend(&node.children);
        if !matches!(&node.style.click, Some(TextClick::RunCommand(command)) if command.starts_with("/viewprofile "))
        {
            continue;
        }
        if let Some(TextHover::Text(hover)) = &node.style.hover
            && let Some(name) = hover.plain().lines().find_map(|line| {
                line.trim()
                    .strip_prefix("Click here to view ")?
                    .strip_suffix("'s profile")
                    .filter(|name| valid_name(name))
                    .map(str::to_owned)
            })
        {
            friends.insert(name);
        }
    }
}

pub fn update_market(market: &Market) {
    let mut items = ITEMS.lock().unwrap();
    if items.revision == Some(market.revision) {
        return;
    }
    let catalog: HashMap<_, _> = market
        .entries
        .iter()
        .filter(|entry| !entry.vanilla)
        .map(|entry| (entry.id.as_str(), entry.name.as_str()))
        .collect();
    let names = |id: &str| {
        let label = catalog
            .get(id)
            .copied()
            .filter(|label| *label != "Enchanted Book")
            .or_else(|| market.item_data.get(id)?.get("name")?.as_str())
            .map(clean_zone_text)
            .unwrap_or_else(|| id.replace('_', " "));
        let label = label.trim();
        (!label.is_empty() && !label.contains(['\n', '\r']) && !label.starts_with('/'))
            .then(|| (label.to_lowercase(), label.to_owned()))
    };
    items.bazaar = market.bazaar.keys().filter_map(|id| names(id)).collect();
    items.auction = market
        .lowest
        .keys()
        .filter(|id| !market.bazaar.contains_key(*id))
        .filter(|id| !id.contains(';') || catalog.contains_key(id.as_str()))
        .filter_map(|id| names(id))
        .collect();
    items.revision = Some(market.revision);
}

const PARTY_COMMANDS: &[&str] = &[
    "accept",
    "demote",
    "disband",
    "invite",
    "join",
    "kick",
    "kickoffline",
    "leave",
    "list",
    "mute",
    "promote",
    "setrank",
    "transfer",
    "warp",
];

fn matching_names<'a>(prefix: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let prefix = prefix.to_ascii_lowercase();
    let mut names = BTreeMap::new();
    for candidate in candidates.into_iter().filter(|name| valid_name(name)) {
        let key = candidate.to_ascii_lowercase();
        if key.starts_with(&prefix) && key != prefix {
            names.entry(key).or_insert(candidate);
        }
    }
    names.into_values().map(str::to_owned).collect()
}

/// Returns the replacement start in bytes and candidates for the prefix up to the cursor.
pub fn suggest(
    input: &str,
    players: &[String],
    server_names: &BTreeSet<String>,
) -> Option<(usize, Vec<String>)> {
    if !enabled() {
        return None;
    }
    let (root, rest) = input.strip_prefix('/')?.split_once(' ')?;
    let args = rest.trim_start_matches(' ');
    let start = input.len() - args.len();
    match root {
        "bz" | "bazaar" | "ah" | "auctionhouse" | "ahs" | "ahsearch"
            if SKYBLOCK.load(Ordering::Relaxed) =>
        {
            if args.is_empty() {
                return None;
            }
            let prefix = args.to_lowercase();
            let items = ITEMS.lock().unwrap();
            let bazaar = matches!(root, "bz" | "bazaar");
            let rewrite = matches!(root, "ah" | "auctionhouse");
            let names = if bazaar {
                &items.bazaar
            } else {
                &items.auction
            };
            let matches = names
                .range(prefix.clone()..)
                .take_while(|(key, _)| key.starts_with(&prefix))
                .filter(|(key, _)| rewrite || *key != &prefix)
                .map(|(_, label)| {
                    if rewrite {
                        format!("/ahs {label}")
                    } else {
                        label.clone()
                    }
                })
                .collect();
            Some((if rewrite { 0 } else { start }, matches))
        }
        "p" | "party" if HYPIXEL.load(Ordering::Relaxed) || SKYBLOCK.load(Ordering::Relaxed) => {
            let party = party_helper::completion_names();
            let friends = FRIENDS.lock().unwrap();
            let known_players = || {
                players
                    .iter()
                    .chain(server_names)
                    .chain(friends.iter())
                    .map(String::as_str)
            };
            if let Some((action, rest)) = args.split_once(' ') {
                let player = rest.trim_start_matches(' ');
                let names = match action {
                    "promote" | "demote" | "kick" | "transfer" | "setrank" => {
                        matching_names(player, party.iter().map(String::as_str))
                    }
                    "invite" | "accept" | "join" => matching_names(player, known_players()),
                    _ => return None,
                };
                return Some((input.len() - player.len(), names));
            }
            Some((
                start,
                matching_names(
                    args,
                    PARTY_COMMANDS
                        .iter()
                        .copied()
                        .chain(known_players())
                        .chain(party.iter().map(String::as_str)),
                ),
            ))
        }
        "pv" if PROFILE_VIEWER.load(Ordering::Relaxed) => {
            let party = party_helper::completion_names();
            let friends = FRIENDS.lock().unwrap();
            Some((
                start,
                matching_names(
                    args,
                    players
                        .iter()
                        .chain(server_names)
                        .chain(friends.iter())
                        .chain(&party)
                        .map(String::as_str),
                ),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_market_and_player_suggestions_and_rewrites_auction_item_searches() {
        let mut market = Market::default();
        market.item_data.insert(
            "SCARF_STUDIES".into(),
            serde_json::json!({"name": "Scarf's Studies"}),
        );
        market
            .bazaar
            .insert("SCARF_STUDIES".into(), Default::default());
        market.lowest.insert("SCARF_STUDIES".into(), 1.0);
        market.lowest.insert("SCARF_GRIMOIRE".into(), 1.0);
        market.item_data.insert(
            "SCARF_GRIMOIRE".into(),
            serde_json::json!({"name": "Scarf's Grimoire"}),
        );
        scope(true, true);
        configure(true, true);
        update_market(&market);
        observe_friends(&Text::literal(""), "You are now friends with Scarlet");
        let players = ["Scarab".into(), "Other".into()];
        let server_names = BTreeSet::new();
        let complete = |line| suggest(line, &players, &server_names);
        assert_eq!(
            complete("/bz sca"),
            Some((4, vec!["Scarf's Studies".into()]))
        );
        assert_eq!(
            complete("/ah sca"),
            Some((0, vec!["/ahs Scarf's Grimoire".into()]))
        );
        assert_eq!(
            complete("/ahs sca"),
            Some((5, vec!["Scarf's Grimoire".into()]))
        );
        assert_eq!(
            complete("/p invite sca"),
            Some((10, vec!["Scarab".into(), "Scarlet".into()]))
        );
        assert_eq!(
            complete("/pv sca"),
            Some((4, vec!["Scarab".into(), "Scarlet".into()]))
        );
        configure(false, true);
        assert_eq!(complete("/pv sca"), None);
        scope(false, false);
        configure(true, true);
    }
}
