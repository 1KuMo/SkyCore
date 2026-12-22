// SPDX-License-Identifier: BSD-3-Clause
//! Odin Better Party Finder observation + public-stat requests.
//! Auto Kick is intentionally not implemented: it is disabled in the source preset.
//! Public inventories are decoded in a bounded worker, never on the render thread.
use mod_api::{ClientHost, DrawContext, LevelRef, Text};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub stats: bool,
    pub kick_line: bool,
    pub helper_hud: bool,
    pub helper_right: f32,
    pub helper_top: f32,
}
impl Settings {
    pub fn load(v: &Value) -> Self {
        Self {
            enabled: v["enabled"].as_bool().unwrap_or(true),
            stats: v["stats_display"].as_bool().unwrap_or(true),
            kick_line: v["send_kick_line"].as_bool().unwrap_or(true),
            helper_hud: v["helper_hud"].as_bool().unwrap_or(true),
            helper_right: v["helper_right"]
                .as_f64()
                .filter(|n| n.is_finite())
                .unwrap_or(10.0)
                .clamp(0.0, 320.0) as f32,
            helper_top: v["helper_top"]
                .as_f64()
                .filter(|n| n.is_finite())
                .unwrap_or(47.0)
                .clamp(0.0, 240.0) as f32,
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}
struct Reply {
    epoch: u64,
    name: String,
    data: Result<Value, String>,
}
struct Worker {
    tx: mpsc::SyncSender<(u64, String)>,
    rx: mpsc::Receiver<Reply>,
}
struct Preview {
    name: String,
    class: String,
    seen: Instant,
    stats: Option<String>,
}
#[derive(Default)]
struct State {
    epoch: u64,
    level: Option<LevelRef>,
    worker: Option<Worker>,
    failed: bool,
    pending: HashSet<String>,
    preview: Option<Preview>,
}
fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}
pub fn scope(level: Option<LevelRef>) {
    let mut t = state().lock().unwrap();
    if t.level != level {
        t.level = level;
        t.epoch = t.epoch.wrapping_add(1);
        t.pending.clear();
        t.preview = None;
    }
}
fn joined(line: &str) -> Option<(&str, &str)> {
    static PATTERN: OnceLock<regex::Regex> = OnceLock::new();
    let matched=PATTERN.get_or_init(||regex::Regex::new(
        r"^Party Finder > (?:\[[^\]\r\n]{1,12}\])? ?([A-Za-z0-9_]{1,16}) joined the (?:dungeon )?group! \(([^()\r\n]{1,60})\)$"
    ).unwrap()).captures(line)?;
    Some((matched.get(1)?.as_str(), matched.get(2)?.as_str()))
}
pub(crate) fn get_json(url: &str, limit: usize) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(8)))
        .max_redirects(2)
        .build()
        .into();
    let mut response = agent
        .get(url)
        .header("User-Agent", "SkyCore/0.1 (public party finder stats)")
        .call()
        .map_err(|_| "Public stats request failed".to_owned())?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read public stats response".to_owned())?;
    if bytes.len() > limit {
        return Err("Public stats response exceeds limit".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "Invalid public stats JSON".into())
}
fn profile(name: &str) -> Result<Value, String> {
    let identity = get_json(
        &format!("https://api.minecraftservices.com/minecraft/profile/lookup/name/{name}"),
        16 * 1024,
    )?;
    let id = identity["id"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("Player identity unavailable")?;
    let public = get_json(
        &format!("https://api.odtheking.com/hypixel/get/{id}"),
        8 * 1024 * 1024,
    )?;
    if public.get("cause").is_some_and(|v| !v.is_null()) {
        return Err("Hypixel public profile unavailable".into());
    }
    let selected = public["profiles"]
        .as_array()
        .ok_or("Profiles unavailable")?
        .iter()
        .filter(|p| p["selected"].as_bool() == Some(true))
        .collect::<Vec<_>>();
    if selected.len() != 1 {
        return Err("Selected public profile is missing or ambiguous".into());
    }
    let member = selected[0]["members"]
        .get(id)
        .filter(|v| v.is_object())
        .ok_or("Member data unavailable")?;
    // Keep only public fields used by this display; never persist raw profiles.
    let inventory = inventory_summary(member);
    Ok(serde_json::json!({
        "dungeons":member["dungeons"],
        "player_stats":member["player_stats"],
        "tunings":member["accessory_bag_storage"]["tuning"]["slot_0"],
        "inventory":inventory
    }))
}
fn item_mp(item: &crate::public_item_data::Item, contacts: Option<usize>) -> Option<u64> {
    static REQUIRES: OnceLock<regex::Regex> = OnceLock::new();
    let requires =
        REQUIRES.get_or_init(|| regex::Regex::new(r"^§7§4☠ §cRequires §5.+§c.$").unwrap());
    if item.lore.iter().any(|s| requires.is_match(s)) {
        return Some(0);
    }
    let rarity = item.lore.iter().rev().find_map(|line| {
        let line = crate::clean_zone_text(line);
        let words = line.split_whitespace().collect::<Vec<_>>();
        for (rarity, points) in [
            ("VERY SPECIAL", 5),
            ("UNCOMMON", 5),
            ("COMMON", 3),
            ("RARE", 8),
            ("EPIC", 12),
            ("LEGENDARY", 16),
            ("MYTHIC", 22),
            ("DIVINE", 0),
            ("SPECIAL", 3),
        ] {
            let target = rarity.split_whitespace().collect::<Vec<_>>();
            if words.windows(target.len()).any(|w| w == target.as_slice()) {
                return Some(points);
            }
        }
        None
    })?;
    let value = rarity * if item.id == "HEGEMONY_ARTIFACT" { 2 } else { 1 };
    Some(
        value
            + if item.id == "ABICASE" {
                contacts? / 2
            } else {
                0
            } as u64,
    )
}
fn inventory_summary(member: &Value) -> Value {
    use crate::public_item_data::decode;
    let inventory = &member["inventory"];
    let bag = decode(&inventory["bag_contents"]["talisman_bag"]);
    let contacts = member["nether_island_player_data"]["abiphone"]["active_contacts"]
        .as_array()
        .map(Vec::len);
    let mut mp = bag.as_ref().and_then(|bag| {
        let mut points: HashMap<&str, u64> = HashMap::new();
        for item in bag.iter().flatten() {
            let value = item_mp(item, contacts)?;
            let key = if item.id.starts_with("PARTY_HAT") || item.id.starts_with("BALLOON_HAT") {
                "PARTY_HAT"
            } else {
                item.id.as_str()
            };
            points
                .entry(key)
                .and_modify(|p| *p = (*p).max(value))
                .or_insert(value);
        }
        let base = points.values().sum::<u64>();
        let prism = member["rift"]["access"]["consumed_prism"]
            .as_bool()
            .unwrap_or(false);
        Some(base + if prism { 11 } else { 0 })
    });
    let tuning = &member["accessory_bag_storage"]["tuning"]["slot_0"];
    let mut estimated = false;
    if mp.is_none() || mp == Some(0) {
        if let Some(tunings) = tuning.as_object() {
            mp = tunings
                .values()
                .map(Value::as_u64)
                .collect::<Option<Vec<_>>>()
                .map(|v| v.into_iter().sum::<u64>() * 10);
            estimated = true;
        }
    }
    let armor = decode(&inventory["inv_armor"]);
    let armor = armor.filter(|items| items.len() >= 4).map(|items| {
        items
            .into_iter()
            .map(|item| item.map(|item| serde_json::json!({"name":item.name,"lore":item.lore})))
            .collect::<Vec<_>>()
    });
    let contents = decode(&inventory["inv_contents"]);
    let chest = decode(&inventory["ender_chest_contents"]);
    let mut missing = Vec::new();
    let mut complete = contents.is_some() && chest.is_some();
    let mut all = contents
        .into_iter()
        .chain(chest)
        .flatten()
        .flatten()
        .map(|i| i.id)
        .collect::<Vec<_>>();
    if let Some(backpacks) = inventory["backpack_contents"].as_object() {
        for contents in backpacks.values() {
            if let Some(items) = decode(contents) {
                all.extend(items.into_iter().flatten().map(|i| i.id));
            } else {
                complete = false;
            }
        }
    }
    if complete {
        if !all.iter().any(|id| {
            ["HYPERION", "ASTRAEA", "SCYLLA", "VALKYRIE"]
                .iter()
                .any(|s| id.contains(s))
        }) {
            missing.push("Blade");
        }
        if !all.iter().any(|id| id.contains("TERMINATOR")) {
            missing.push("Terminator");
        }
    }
    if let Some(pets) = member["pets_data"]["pets"].as_array() {
        if !pets.iter().any(|p| {
            p["type"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("GOLDEN_DRAGON"))
        }) {
            missing.push("Golden Dragon");
        }
        if !pets.iter().any(|p| {
            p["type"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("ENDER_DRAGON"))
        }) {
            missing.push("Ender Dragon");
        }
    }
    serde_json::json!({"mp":mp,"estimated":estimated,"armor":armor,"missing":missing})
}
fn worker() -> Option<Worker> {
    let (tx, requests) = mpsc::sync_channel::<(u64, String)>(8);
    let (results, rx) = mpsc::sync_channel::<Reply>(8);
    std::thread::Builder::new()
        .name("skycore-party-stats".into())
        .spawn(move || {
            let mut cache: HashMap<String, (Instant, Result<Value, String>)> = HashMap::new();
            while let Ok((epoch, name)) = requests.recv() {
                let key = name.to_ascii_lowercase();
                cache.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(300));
                let data = if let Some((_, data)) = cache.get(&key) {
                    data.clone()
                } else {
                    let data = profile(&name);
                    if data.is_ok() {
                        if cache.len() >= 128 {
                            cache.clear();
                        }
                        cache.insert(key, (Instant::now(), data.clone()));
                    }
                    data
                };
                if results.send(Reply { epoch, name, data }).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(Worker { tx, rx })
}
pub fn chat(_host: &mut dyn ClientHost, line: &str, settings: &Settings, local: &str) {
    if !settings.enabled || (!settings.stats && !settings.kick_line && !settings.helper_hud) {
        return;
    }
    let Some((name, class)) = joined(line) else {
        return;
    };
    if local.is_empty() || name.eq_ignore_ascii_case(local) {
        return;
    }
    let mut t = state().lock().unwrap();
    if t.level.is_none() || t.pending.contains(&name.to_ascii_lowercase()) {
        return;
    }
    if settings.helper_hud {
        t.preview = Some(Preview {
            name: name.into(),
            class: class.into(),
            seen: Instant::now(),
            stats: None,
        });
    }
    if t.failed || (!settings.stats && !settings.kick_line) {
        return;
    }
    if t.worker.is_none() {
        t.worker = worker();
        if t.worker.is_none() {
            t.failed = true;
            return;
        }
    }
    let epoch = t.epoch;
    if t.worker
        .as_ref()
        .unwrap()
        .tx
        .try_send((epoch, name.to_owned()))
        .is_ok()
    {
        t.pending.insert(name.to_ascii_lowercase());
    }
}
fn level(xp: f64) -> Option<f64> {
    if !xp.is_finite() || xp < 0.0 {
        return None;
    }
    let costs = [
        50., 75., 110., 160., 230., 330., 470., 670., 950., 1340., 1890., 2665., 3760., 5260.,
        7380., 10300., 14400., 20000., 27600., 38000., 52500., 71500., 97000., 132000., 180000.,
        243000., 328000., 445000., 600000., 800000., 1065000., 1410000., 1900000., 2500000.,
        3300000., 4300000., 5600000., 7200000., 9200000., 12000000., 15000000., 19000000.,
        24000000., 30000000., 38000000., 48000000., 60000000., 75000000., 93000000., 116250000.,
    ];
    let mut left = xp;
    for (i, cost) in costs.iter().enumerate() {
        if left < *cost {
            return Some(i as f64 + left / cost);
        }
        left -= cost;
    }
    Some(50.0 + left / 200_000_000.0)
}
fn piece(text: impl Into<String>, color: &str) -> Text {
    let mut t = Text::literal(text);
    t.style.color = Some(color.into());
    t
}
fn hover(mut t: Text, text: String) -> Text {
    t.style.hover = Some(mod_api::TextHover::Text(Box::new(Text::literal(text))));
    t
}
fn number(v: Option<f64>, decimals: usize) -> String {
    v.filter(|v| v.is_finite())
        .map_or("?".into(), |v| format!("{v:.decimals$}"))
}
fn time(v: Option<f64>) -> String {
    v.filter(|v| v.is_finite() && *v >= 0.0)
        .map_or("?".into(), |v| {
            let seconds = (v / 1000.0) as u64;
            format!("{}m {}s", seconds / 60, seconds % 60)
        })
}
fn floor_hover(dungeon: &Value, title: &str, prefix: &str) -> String {
    let mut lines = vec![title.to_owned()];
    for n in 1..=7 {
        let key = n.to_string();
        lines.push(format!(
            "{prefix}{n}: S+ {} | S {} | Runs {}",
            time(dungeon["fastest_time_s_plus"][&key].as_f64()),
            time(dungeon["fastest_time_s"][&key].as_f64()),
            number(dungeon["tier_completions"][&key].as_f64(), 0)
        ));
    }
    lines.join("\n")
}
fn display(name: &str, data: &Value) -> Text {
    let d = &data["dungeons"];
    let c = &d["dungeon_types"]["catacombs"];
    let m = &d["dungeon_types"]["master_catacombs"];
    let mut root = Text::literal("");
    let mut line = piece("           ", "light_purple");
    line.style.strikethrough = Some(true);
    root.children.extend([
        line.clone(),
        piece(format!(" {name} "), "aqua"),
        line,
        piece("\n", "gray"),
    ]);
    root.children.push(hover(
        piece(
            format!(
                "Cata: {}",
                number(c["experience"].as_f64().and_then(level), 2)
            ),
            "yellow",
        ),
        format!("Catacombs XP: {}", number(c["experience"].as_f64(), 0)),
    ));
    root.children.push(piece(" | Secrets: ", "gray"));
    let secrets = d["secrets"].as_f64();
    let mut runs = 0.0;
    let mut known = true;
    for dungeon in [c, m] {
        if let Some(tiers) = dungeon["tier_completions"].as_object() {
            runs += (1..=7)
                .filter_map(|n| tiers.get(&n.to_string()).and_then(Value::as_f64))
                .sum::<f64>();
        } else {
            known = false;
        }
    }
    let average = if known && runs > 0.0 {
        secrets.map(|s| s / runs)
    } else {
        None
    };
    root.children.push(hover(
        piece(
            format!("{} ({})", number(secrets, 0), number(average, 1)),
            "yellow",
        ),
        format!(
            "Total runs: {}",
            if known {
                number(Some(runs), 0)
            } else {
                "?".into()
            }
        ),
    ));
    let blood = c["watcher_kills"]
        .as_object()
        .map(|m| m.values().filter_map(Value::as_f64).sum::<f64>());
    root.children.push(hover(
        piece(format!(" | Blood: {}\n", number(blood, 0)), "red"),
        format!(
            "Watcher kills: {}\nBlood mob kills: {}",
            number(blood, 0),
            number(
                data["player_stats"]["kills"]["watcher_summon_undead"].as_f64(),
                0
            )
        ),
    ));
    root.children.push(piece("Classes: ", "gray"));
    let mut levels = Vec::new();
    for (i, (class, color)) in [
        ("healer", "light_purple"),
        ("mage", "aqua"),
        ("berserk", "red"),
        ("archer", "gold"),
        ("tank", "green"),
    ]
    .iter()
    .enumerate()
    {
        if i > 0 {
            root.children.push(piece("/", "dark_gray"));
        }
        let xp = d["player_classes"][*class]["experience"].as_f64();
        let value = xp.and_then(level);
        if let Some(value) = value {
            levels.push(value);
        }
        root.children.push(hover(
            piece(number(value, 2), color),
            format!("{class} XP: {}", number(xp, 0)),
        ));
    }
    let average = (levels.len() == 5).then(|| levels.iter().sum::<f64>() / 5.0);
    root.children.push(piece(
        format!(" (Avg: {})\nFloors: ", number(average, 1)),
        "gray",
    ));
    root.children.push(hover(
        piece("Normal", "gold"),
        floor_hover(c, "Normal", "F"),
    ));
    root.children.push(piece(" | ", "dark_gray"));
    root.children
        .push(hover(piece("Master", "red"), floor_hover(m, "Master", "M")));
    let inv = &data["inventory"];
    let tunings = data["tunings"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| format!("{}: {}", k.replace('_', " "), number(v.as_f64(), 0)))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let description = if inv["estimated"].as_bool() == Some(true) {
        format!("Estimated from allocated tunings, like Odin's fallback.\n{tunings}")
    } else {
        format!("Public accessory bag.\n{tunings}")
    };
    root.children.push(hover(
        piece(
            format!(" | MP: {}\n", number(inv["mp"].as_f64(), 0)),
            "light_purple",
        ),
        description,
    ));
    if let Some(armor) = inv["armor"].as_array() {
        let mut any = false;
        for (slot, glyph) in [(3, "⛑"), (2, "🛡"), (1, "👖"), (0, "👢")] {
            let Some(item) = armor.get(slot).filter(|i| i.is_object()) else {
                continue;
            };
            if !any {
                root.children.push(piece("Armor: ", "gray"));
                any = true;
            } else {
                root.children.push(piece(" | ", "dark_gray"));
            }
            let lore = item["lore"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n");
            root.children.push(hover(
                piece(glyph, "gray"),
                format!("{}\n{lore}", item["name"].as_str().unwrap_or("?")),
            ));
        }
        if any {
            root.children.push(piece("\n", "gray"));
        }
    }
    if let Some(missing) = inv["missing"].as_array().filter(|v| !v.is_empty()) {
        root.children.push(piece("Missing: ", "gray"));
        for (i, item) in missing.iter().filter_map(Value::as_str).enumerate() {
            if i > 0 {
                root.children.push(piece(" | ", "dark_gray"));
            }
            let (label, color) = match item {
                "Blade" => ("Wither Blade", "dark_purple"),
                "Terminator" => ("Term", "red"),
                "Golden Dragon" => ("GDrag", "gold"),
                _ => ("EDrag", "dark_purple"),
            };
            root.children.push(hover(
                piece(format!("✖ {label}"), color),
                format!("Missing {item}"),
            ));
        }
        root.children.push(piece("\n", "gray"));
    }
    let mut bottom = piece("                           ", "light_purple");
    bottom.style.strikethrough = Some(true);
    root.children.push(bottom);
    root
}
pub fn tick(host: &mut dyn ClientHost, settings: &Settings) {
    let replies = {
        let mut t = state().lock().unwrap();
        let mut replies = Vec::new();
        if let Some(worker) = &t.worker {
            while let Ok(reply) = worker.rx.try_recv() {
                replies.push(reply);
            }
        }
        let epoch = t.epoch;
        let active = t.level.is_some();
        let replies = replies
            .into_iter()
            .filter(|r| r.epoch == epoch && active)
            .collect::<Vec<_>>();
        for reply in &replies {
            t.pending.remove(&reply.name.to_ascii_lowercase());
            if let Some(preview) = t
                .preview
                .as_mut()
                .filter(|p| p.name.eq_ignore_ascii_case(&reply.name))
            {
                preview.stats = Some(match &reply.data {
                    Ok(data) => {
                        let dungeons = &data["dungeons"];
                        let cata = dungeons["dungeon_types"]["catacombs"]["experience"]
                            .as_f64()
                            .and_then(level);
                        format!(
                            "Cata {} · Secrets {}",
                            number(cata, 1),
                            number(dungeons["secrets"].as_f64(), 0)
                        )
                    }
                    Err(_) => "Public stats unavailable".into(),
                });
            }
        }
        replies
    };
    if !settings.enabled {
        return;
    }
    for reply in replies {
        if settings.stats {
            let text = match reply.data {
                Ok(data) => display(&reply.name, &data),
                Err(error) => piece(format!("[Odin] {}: {error}", reply.name), "red"),
            };
            let _ = host.chat_line(text);
        }
        if settings.kick_line {
            let mut kick = piece(format!("Press to kick {}", reply.name), "green");
            kick.style.click = Some(mod_api::text::TextClick::RunCommand(format!(
                "/party kick {}",
                reply.name
            )));
            let _ = host.chat_line(kick);
        }
    }
}

pub(super) fn helper_hud(
    draw: &mut dyn DrawContext,
    settings: &Settings,
    roster_bottom: f32,
    listings: Option<(Option<crate::leap::Role>, usize, usize)>,
    screen: Option<&mod_api::ScreenView<'_>>,
) -> f32 {
    if !settings.enabled || !settings.helper_hud {
        return roster_bottom;
    }
    let party = state().lock().unwrap();
    let preview = party
        .preview
        .as_ref()
        .filter(|join| join.seen.elapsed() < Duration::from_secs(30));
    if listings.is_none() && preview.is_none() {
        return roster_bottom;
    }
    let mut rows = vec![("Party Finder Helper".to_owned(), 0xffffe066)];
    if let Some((role, total, missing)) = listings {
        rows.push((format!("Listings on page: {total}"), 0xffeeeeee));
        if let Some(role) = role {
            rows.push((
                format!("Missing {} (verified): {missing}", role.name()),
                0xff88ff88,
            ));
        }
    }
    if let Some(join) = preview {
        rows.push((format!("{} · {}", join.name, join.class), 0xff55ffff));
        if let Some(stats) = &join.stats {
            rows.push((stats.clone(), 0xffeeeeee));
        }
    }
    drop(party);
    let [screen_width, screen_height] = draw.size();
    let width = rows
        .iter()
        .map(|(row, _)| draw.text_width(row))
        .fold(0.0, f32::max)
        + 10.0;
    let height = rows.len() as f32 * 11.0 + 8.0;
    if width > screen_width || height > screen_height {
        return roster_bottom;
    }
    let [x, y] = crate::skysoft_layout::place_fixed(
        crate::skysoft_layout::PARTY_FINDER,
        [screen_width, screen_height],
        [width, height],
        [
            screen_width - width - settings.helper_right,
            settings.helper_top.max(roster_bottom),
        ],
    );
    draw.fill([x, y, width, height], 0xc0181818);
    for (index, (row, color)) in rows.into_iter().enumerate() {
        draw.text(&row, [x + 5.0, y + 4.0 + index as f32 * 11.0], color, true);
    }
    let right_region = screen.map_or(screen_width / 2.0, |screen| screen.rect[0] + screen.rect[2]);
    if x + width > right_region {
        roster_bottom.max(y + height + 4.0)
    } else {
        roster_bottom
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finder_only_accepts_real_join_lines_and_unknown_stats_stay_unknown() {
        assert_eq!(
            joined("Party Finder > [MVP+] Tester_2 joined the dungeon group! (Mage Level 50)"),
            Some(("Tester_2", "Mage Level 50"))
        );
        assert!(
            joined("Party > Tester: Party Finder > Foo joined the dungeon group! (Mage)").is_none()
        );
        assert!(joined("Party Finder > Foo/kick joined the dungeon group! (Mage)").is_none());
        assert_eq!(level(50.0), Some(1.0));
        assert_eq!(level(0.0), Some(0.0));
        assert_eq!(level(-1.0), None);
        assert!(display("Tester", &Value::Null).plain().contains("MP: ?"));
        assert!(
            display("Tester", &Value::Null)
                .plain()
                .contains("Secrets: ?")
        );
    }
}
