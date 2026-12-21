// SPDX-License-Identifier: GPL-3.0-only
//! Read-only profile summaries from the official Mojang and Hypixel APIs.
use mod_api::DrawContext;
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

struct Profile {
    name: String,
    selected: bool,
    lines: Vec<String>,
}

pub(super) struct Viewer {
    player: String,
    request: Option<Receiver<Result<Vec<Profile>, &'static str>>>,
    profiles: Vec<Profile>,
    error: Option<&'static str>,
    selected: usize,
}

pub(super) fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

impl Viewer {
    pub(super) fn new(player: String, key: Option<String>) -> Self {
        let mut viewer = Self {
            player,
            request: None,
            profiles: Vec::new(),
            error: Some("No API key. A SkyCrypt link is available in chat."),
            selected: 0,
        };
        if let Some(key) = key {
            let (send, receive) = mpsc::channel();
            let player = viewer.player.clone();
            std::thread::spawn(move || {
                let _ = send.send(fetch(&player, &key));
            });
            viewer.request = Some(receive);
            viewer.error = None;
        }
        viewer
    }

    pub(super) fn key(&mut self, key: &str) -> bool {
        match key {
            "key.keyboard.escape" => false,
            "key.keyboard.left" => {
                self.selected = self.selected.saturating_sub(1);
                true
            }
            "key.keyboard.right" => {
                self.selected = (self.selected + 1).min(self.profiles.len().saturating_sub(1));
                true
            }
            _ => true,
        }
    }

    pub(super) fn draw(&mut self, draw: &mut dyn DrawContext) {
        if let Some(request) = &self.request {
            match request.try_recv() {
                Ok(Ok(profiles)) => {
                    self.selected = profiles.iter().position(|p| p.selected).unwrap_or_default();
                    self.profiles = profiles;
                    self.request = None;
                }
                Ok(Err(message)) => {
                    self.error = Some(message);
                    self.request = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("The profile request ended unexpectedly.");
                    self.request = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let [w, h] = draw.size();
        let panel_width = (w - 16.0).clamp(0.0, 340.0);
        let x = (w - panel_width) / 2.0;
        let y = ((h - 166.0) / 2.0).max(0.0);
        draw.fill([0.0, 0.0, w, h], 0xb0000000);
        draw.fill([x, y, panel_width, 166.0], 0xff181825);
        let clipped = draw.push_clip([x, y, panel_width, 166.0]).is_ok();
        let left = x + 12.0;
        draw.text(
            &format!("Profile Viewer — {}", self.player),
            [left, y + 10.0],
            0xffcba6f7,
            true,
        );
        if let Some(profile) = self.profiles.get(self.selected) {
            draw.text(
                &format!(
                    "<  {}  >  ({}/{})",
                    profile.name,
                    self.selected + 1,
                    self.profiles.len()
                ),
                [left, y + 29.0],
                0xffffffff,
                true,
            );
            for (i, line) in profile.lines.iter().enumerate() {
                draw.text(line, [left, y + 47.0 + i as f32 * 13.0], 0xffcdd6f4, false);
            }
        } else {
            let message = self.error.unwrap_or(if self.request.is_some() {
                "Loading profiles…"
            } else {
                "No public SkyBlock profiles found."
            });
            draw.text(message, [left, y + 34.0], 0xffcdd6f4, false);
        }
        draw.text(
            "Left / Right: switch profile    Esc: close",
            [left, y + 150.0],
            0xffa6adc8,
            false,
        );
        if clipped {
            let _ = draw.pop_clip();
        }
    }
}

fn fetch(player: &str, key: &str) -> Result<Vec<Profile>, &'static str> {
    let config = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .build();
    let agent: ureq::Agent = config.into();
    let mut account = agent
        .get(&format!(
            "https://api.mojang.com/users/profiles/minecraft/{player}"
        ))
        .call()
        .map_err(|_| "Mojang could not resolve this player.")?;
    let account: Value = read(account.body_mut(), 4096)?;
    let uuid = account["id"]
        .as_str()
        .filter(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Minecraft player not found.")?;
    let mut response = agent
        .get("https://api.hypixel.net/v2/skyblock/profiles")
        .query("uuid", uuid)
        .header("API-Key", key)
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(403) => "Hypixel refused the API key.",
            ureq::Error::StatusCode(429) => "Hypixel rate-limited the request. Try again later.",
            _ => "Hypixel profiles are temporarily unavailable.",
        })?;
    let data = read(response.body_mut(), 24 * 1024 * 1024)?;
    if data["success"].as_bool() != Some(true) {
        return Err("Hypixel could not load the profiles.");
    }
    Ok(profiles(&data, uuid))
}

fn read(body: &mut ureq::Body, limit: u64) -> Result<Value, &'static str> {
    let bytes = body
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|_| "Could not read the profile response.")?;
    serde_json::from_slice(&bytes).map_err(|_| "Invalid profile response.")
}

fn profiles(data: &Value, uuid: &str) -> Vec<Profile> {
    let Some(list) = data["profiles"].as_array() else {
        return Vec::new();
    };
    list.iter()
        .take(20)
        .filter_map(|profile| {
            let member = profile["members"].get(uuid)?.as_object()?;
            let name = profile["cute_name"]
                .as_str()
                .unwrap_or("Unknown")
                .chars()
                .filter(|c| !c.is_control() && *c != '§')
                .take(32)
                .collect();
            let mut lines = Vec::new();
            if let Some(xp) = member
                .get("leveling")
                .and_then(|v| v["experience"].as_u64())
            {
                lines.push(format!("SkyBlock level: {} (+{} XP)", xp / 100, xp % 100));
            }
            for (label, value) in [
                (
                    "Purse",
                    member
                        .get("currencies")
                        .and_then(|v| v["coin_purse"].as_f64()),
                ),
                ("Bank", profile["banking"]["balance"].as_f64()),
                (
                    "Catacombs XP",
                    member
                        .get("dungeons")
                        .and_then(|v| v["dungeon_types"]["catacombs"]["experience"].as_f64()),
                ),
            ] {
                if let Some(value) = value.filter(|v| v.is_finite() && *v >= 0.0) {
                    lines.push(format!("{label}: {value:.0}"));
                }
            }
            if let Some(mode) = profile["game_mode"]
                .as_str()
                .filter(|s| matches!(*s, "ironman" | "bingo" | "island"))
            {
                lines.push(format!("Mode: {mode}"));
            }
            if lines.is_empty() {
                lines.push("No public stats available for this profile.".into());
            }
            Some(Profile {
                name,
                selected: profile["selected"].as_bool() == Some(true),
                lines,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_selection_preserves_missing_data() {
        let data = serde_json::json!({"profiles": [
            {"cute_name": "Apple", "members": {"other": {}}},
            {"cute_name": "Pear", "selected": true, "members": {"player": {"leveling": {"experience": 245}}}},
            {"cute_name": "Peach", "members": {"player": {}}}
        ]});
        let list = profiles(&data, "player");
        assert_eq!(list.len(), 2);
        assert!(list[0].selected);
        assert_eq!(list[0].lines, ["SkyBlock level: 2 (+45 XP)"]);
        assert_eq!(
            list[1].lines,
            ["No public stats available for this profile."]
        );
    }
}
