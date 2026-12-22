//! Party chat shortcuts from NoammAddons 1.3.7-legit (CC0-1.0).
use super::{Settings, Tracker, captures, queue_command};
use mod_api::ClientHost;
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub(crate) const OPTIONS: [(&str, &str, &str); 12] = [
    (
        "Normal Catacombs (!f7)",
        "/party_helper/chat_shortcuts/normal",
        "normal",
    ),
    (
        "Master Catacombs (!m7)",
        "/party_helper/chat_shortcuts/master",
        "master",
    ),
    (
        "Kuudra (!t5)",
        "/party_helper/chat_shortcuts/kuudra",
        "kuudra",
    ),
    ("Warp (!w)", "/party_helper/chat_shortcuts/warp", "warp"),
    (
        "Invite (!inv)",
        "/party_helper/chat_shortcuts/invite",
        "invite",
    ),
    ("Kick (!k)", "/party_helper/chat_shortcuts/kick", "kick"),
    (
        "Transfer (!pt)",
        "/party_helper/chat_shortcuts/transfer",
        "transfer",
    ),
    (
        "Toggle All Invite (!ai)",
        "/party_helper/chat_shortcuts/all_invite",
        "all_invite",
    ),
    ("Ping (!ping)", "/party_helper/chat_shortcuts/ping", "ping"),
    ("TPS (!tps)", "/party_helper/chat_shortcuts/tps", "tps"),
    ("FPS (!fps)", "/party_helper/chat_shortcuts/fps", "fps"),
    ("Time (!time)", "/party_helper/chat_shortcuts/time", "time"),
];

#[derive(Clone, Debug)]
pub(super) struct SettingsFlags {
    enabled: BTreeSet<&'static str>,
    remote_management: bool,
    coordinates: bool,
}

impl SettingsFlags {
    pub(super) fn load(value: &Value) -> Self {
        Self {
            enabled: OPTIONS
                .into_iter()
                .map(|(_, _, key)| key)
                .filter(|key| value[*key].as_bool().unwrap_or(true))
                .collect(),
            remote_management: value["remote_management"].as_bool().unwrap_or(true),
            coordinates: value["coords"].as_bool().unwrap_or(false),
        }
    }
}

fn player_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn resolve(party: &Tracker, input: &str) -> Option<String> {
    if !player_name(input) {
        return None;
    }
    let input = input.to_ascii_lowercase();
    if party.members.contains(&input) {
        return Some(input);
    }
    let mut names = party.members.iter().filter(|name| name.contains(&input));
    let name = names.next()?;
    names.next().is_none().then(|| name.clone())
}

pub(super) fn parse(line: &str) -> Option<Vec<String>> {
    captures(
        r"^Party > (?:\[[^]\r\n]+] )?([A-Za-z0-9_]{1,16}): [!?.\-@#`/]([A-Za-z][A-Za-z0-9]*)(?:[ \t]+([^\r\n]*))?$",
        line,
    )
}

pub(super) fn handle(
    host: &dyn ClientHost,
    party: &mut Tracker,
    settings: &Settings,
    sender: &str,
    token: &str,
    args: &str,
    now: Instant,
) -> Option<String> {
    if settings.leader_only && !party.is_leader() {
        return None;
    }
    let flags = &settings.shortcuts;
    let mut args = args.split_whitespace();
    let first = args.next();
    if args.next().is_some() {
        return None;
    }
    let local = sender == party.local;
    let manage = local || flags.remote_management;
    let query = match token {
        "fps" | "tps" | "ping" | "time" if flags.enabled.contains(token) && first.is_none() => {
            Some(crate::skysoft_server_info::party_metric(host, token))
        }
        "coords" | "cords" if flags.coordinates && local && first.is_none() => {
            let [x, y, z] = host
                .local_player()?
                .entity()
                .position(host)?
                .map(f64::floor);
            Some(format!("x: {x}, y: {y}, z: {z}"))
        }
        _ => None,
    };
    let command = if let Some(reply) = query {
        Some(format!("/pc {reply}"))
    } else if !manage {
        None
    } else {
        let leader = party.is_leader();
        match token {
            "w" | "warp" if flags.enabled.contains("warp") && leader && first.is_none() => {
                Some("/p warp".into())
            }
            "inv" | "invite" | "kidnap"
                if flags.enabled.contains("invite") && party.can_invite() =>
            {
                let name = first.filter(|name| player_name(name))?;
                Some(format!("/p invite {name}"))
            }
            "k" | "kick" if flags.enabled.contains("kick") && leader => {
                let name = resolve(party, first?)?;
                (name != party.local).then(|| format!("/p kick {name}"))
            }
            "pt" | "ptme" if flags.enabled.contains("transfer") && leader => {
                let name = resolve(party, first.unwrap_or(sender))?;
                (name != party.local).then(|| format!("/p transfer {name}"))
            }
            "ai" | "allinvite" | "allinv"
                if flags.enabled.contains("all_invite") && leader && first.is_none() =>
            {
                Some("/p settings allinvite".into())
            }
            _ if leader => floor(flags, token, first),
            _ => None,
        }
    }?;
    if party
        .shortcut_at
        .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1))
    {
        return None;
    }
    party.shortcut_at = Some(now);
    Some(command)
}

fn floor(flags: &SettingsFlags, token: &str, argument: Option<&str>) -> Option<String> {
    let (mode, number) = token.split_at_checked(1)?;
    let tier: u8 = match (number, argument) {
        ("", Some(number)) | (number, None) => number.parse().ok()?,
        _ => return None,
    };
    match mode {
        "f" if flags.enabled.contains("normal") => queue_command(tier, false, false),
        "m" if flags.enabled.contains("master") && tier > 0 => queue_command(tier, true, false),
        "t" if flags.enabled.contains("kuudra") => {
            let name = ["NORMAL", "HOT", "BURNING", "FIERY", "INFERNAL"]
                .get(usize::from(tier.checked_sub(1)?))?;
            Some(format!("/joininstance KUUDRA_{name}"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noamm_floor_aliases_and_unambiguous_names() {
        let settings = SettingsFlags::load(&Value::Null);
        assert!(settings.remote_management);
        assert!(
            !SettingsFlags::load(&serde_json::json!({"remote_management": false}))
                .remote_management
        );
        assert_eq!(
            floor(&settings, "f7", None).as_deref(),
            Some("/joininstance CATACOMBS_FLOOR_SEVEN")
        );
        assert_eq!(
            floor(&settings, "m", Some("7")).as_deref(),
            Some("/joininstance MASTER_CATACOMBS_FLOOR_SEVEN")
        );
        assert_eq!(
            floor(&settings, "t5", None).as_deref(),
            Some("/joininstance KUUDRA_INFERNAL")
        );
        for token in ["m0", "t0", "t6", "f8", "foo"] {
            assert_eq!(floor(&settings, token, None), None);
        }
        let party = Tracker {
            members: ["amy".into(), "amy_2".into()].into(),
            ..Tracker::default()
        };
        assert_eq!(resolve(&party, "AMY").as_deref(), Some("amy"));
        assert_eq!(resolve(&party, "am"), None);
        assert_eq!(resolve(&party, "amy_"), Some("amy_2".into()));
        assert_eq!(parse("Party > [VIP] Fixture: !f7").unwrap()[1], "f7");
        assert!(parse("Guild > Fixture: !f7").is_none());
    }
}
