// SPDX-License-Identifier: LGPL-3.0-only
//! Native adaptation of Skysoft 0.1.33's InventoryHud, CustomBarPart,
//! CustomBarRenderable, CustomBarTextElement and HudPosition.
//! See docs/SKYSOFT_PARITY.md for attribution, source classes and remaining gaps.
use mod_api::{ClientHost, DrawContext, GuiDraw, ItemStack, LevelRef, Text};
use serde_json::Value;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static CONFIG: OnceLock<Value> = OnceLock::new();
static CHAT_HISTORY_LIMIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10_000);
static CHAT_TOOLS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);
pub(super) const CHAT_TABS: u8 = 1 << 0;
const CHAT_TIMESTAMPS: u8 = 1 << 1;
const CHAT_COPY: u8 = 1 << 2;
const CHAT_COMPACT: u8 = 1 << 3;
pub(super) const CHAT_MOTION: u8 = 1 << 4;
const CHAT_SEARCH: u8 = 1 << 5;

pub(super) fn chat_tools(flag: u8) -> bool {
    CHAT_TOOLS.load(std::sync::atomic::Ordering::Relaxed) & flag != 0
}

pub fn chat_search_enabled() -> bool {
    chat_tools(CHAT_SEARCH)
}
pub fn chat_compaction_enabled() -> bool {
    chat_tools(CHAT_COMPACT)
}

pub(super) fn chat_tool_defaults() -> Value {
    let chat = &config_value()["chat"];
    let enabled = |section: &str| chat[section]["enabled"].as_bool().unwrap_or(true);
    serde_json::json!({
        "tabs": enabled("tabs"), "timestamps": enabled("timestamps"), "copy": enabled("copyChat"),
        "compact": enabled("compacting"), "animation": true, "search": true, "history_limit": 10_000,
    })
}

pub(super) fn configure_chat_tools(config: &Value) {
    let defaults = chat_tool_defaults();
    let mut flags = 0;
    for (name, flag) in [
        ("tabs", CHAT_TABS),
        ("timestamps", CHAT_TIMESTAMPS),
        ("copy", CHAT_COPY),
        ("compact", CHAT_COMPACT),
        ("animation", CHAT_MOTION),
        ("search", CHAT_SEARCH),
    ] {
        if config[name]
            .as_bool()
            .or_else(|| defaults[name].as_bool())
            .unwrap_or(true)
        {
            flags |= flag;
        }
    }
    let prior = CHAT_TOOLS.swap(flags, std::sync::atomic::Ordering::Relaxed);
    if (prior ^ flags) & CHAT_COMPACT != 0 {
        crate::chat_compaction::clear();
    }
    let limit = config["history_limit"]
        .as_f64()
        .filter(|n| n.is_finite())
        .unwrap_or(10_000.0)
        .clamp(100.0, 16_384.0) as u32;
    CHAT_HISTORY_LIMIT.store(limit, std::sync::atomic::Ordering::Relaxed);
}

pub fn current_chat_history_limit() -> u32 {
    CHAT_HISTORY_LIMIT.load(std::sync::atomic::Ordering::Relaxed)
}

static CHAT_TIMESTAMP_FORMAT: OnceLock<Option<crate::chat_timestamp::TimestampFormat>> =
    OnceLock::new();
static HUD: Mutex<Hud> = Mutex::new(Hud::new());
static STOP_BOBBING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_stop_heart_bobbing(enabled: bool) {
    STOP_BOBBING.store(enabled, std::sync::atomic::Ordering::Relaxed);
}
pub fn stop_heart_bobbing() -> bool {
    STOP_BOBBING.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn stable_heart_y(slot: i32, maximum: f32, absorption: i32, height: i32) -> i32 {
    height - 39 - (slot / 10) * heart_row_spacing(maximum, absorption)
}

fn heart_row_spacing(maximum: f32, absorption: i32) -> i32 {
    let rows = ((maximum + absorption as f32) / 20.0).ceil() as i32;
    (10 - (rows.max(1) - 2)).max(3)
}

pub fn heart_stack_height(maximum: f32, absorption: i32) -> i32 {
    let slots = (maximum / 2.0).ceil() as i32 + (absorption + 1) / 2;
    9 + (slots.saturating_sub(1).max(0) / 10) * heart_row_spacing(maximum, absorption)
}
pub fn replaces_server_stats() -> bool {
    let hud = HUD.lock().unwrap();
    let bars = &config_value()["playerHud"]["customBars"];
    hud.active
        && hud.ready()
        && enabled(bars, "enabled")
        && ["health", "health_text", "mana"]
            .iter()
            .all(|key| crate::skysoft_layout::enabled(key, true))
}

fn timestamp_format(config: &Value) -> Option<crate::chat_timestamp::TimestampFormat> {
    let timestamps = &config["chat"]["timestamps"];
    crate::chat_timestamp::TimestampFormat::parse(
        timestamps["settings"]["format"]
            .as_str()
            .unwrap_or("TWENTY_FOUR_HOUR"),
    )
}

/// Dark-grey local-time prefix for SkySoft `chat.timestamps`, if enabled.
pub fn chat_timestamp_prefix() -> Option<String> {
    if !chat_tools(CHAT_TIMESTAMPS) {
        return None;
    }
    let format = (*CHAT_TIMESTAMP_FORMAT.get()?)?;
    crate::chat_timestamp::now_prefix(format)
}

/// Received client inventory, not PlayerRef::inventory_slots (server-only).
pub struct Snapshot {
    pub hotbar: Vec<Option<ItemStack>>,
    pub armor: Vec<Option<ItemStack>>,
    pub selected: usize,
    pub level: i32,
    pub progress: f32,
    pub speed: i32,
    pub highlight_ticks: i32,
    pub spectator: bool,
}

struct Hud {
    level: Option<LevelRef>,
    active: bool,
    pet_active: bool,
    snapshot: Option<(Instant, Snapshot)>,
    requested: Option<Instant>,
    hearts: Vec<GuiDraw>,
    hearts_at: Option<Instant>,
    heart_height: i32,
    health: Option<BarValue>,
    mana: Option<BarValue>,
    pet: super::skysoft_pet::Tracker,
    pet_renderer: Option<super::skysoft_pet_render::Renderer>,
}

impl Hud {
    const fn new() -> Self {
        Self {
            level: None,
            active: false,
            pet_active: false,
            snapshot: None,
            requested: None,
            hearts: Vec::new(),
            hearts_at: None,
            heart_height: 9,
            health: None,
            mana: None,
            pet: super::skysoft_pet::Tracker::new(),
            pet_renderer: None,
        }
    }

    fn ready(&self) -> bool {
        (self.active || self.pet_active)
            && self.snapshot.as_ref().is_some_and(|(at, s)| {
                !s.spectator
                    && s.hotbar.len() == 9
                    && s.armor.len() == 4
                    && at.elapsed() < Duration::from_millis(500)
            })
    }
}

fn config(host: &dyn ClientHost) -> &'static Value {
    CONFIG.get_or_init(|| {
        mod_api::ConfigPath::new("skyblock_core/skysoft_hud.json")
            .ok()
            .and_then(|path| host.data_files().read(&path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| {
                serde_json::from_str(include_str!("../data/skyblock_core/skysoft_hud.json"))
                    .expect("bundled Skysoft settings")
            })
    })
}

fn config_value() -> &'static Value {
    static DEFAULTS: OnceLock<Value> = OnceLock::new();
    CONFIG.get().unwrap_or_else(|| {
        DEFAULTS.get_or_init(|| {
            serde_json::from_str(include_str!("../data/skyblock_core/skysoft_hud.json")).unwrap()
        })
    })
}

pub(super) fn load_information_config(host: &dyn ClientHost) -> &'static Value {
    &config(host)["information"]
}

pub(super) fn information_config() -> &'static Value {
    &config_value()["information"]
}

pub(super) fn layout_toggle_defaults() -> Value {
    let player = &config_value()["playerHud"];
    let inventory = &player["inventoryHud"];
    let bars = &player["customBars"];
    let bar_default = enabled(bars, "enabled");
    serde_json::json!({
        "player": {"enabled": enabled(config_value(), "enabled")},
        "hotbar": {"enabled": enabled(inventory, "enabled")},
        "armor": {"enabled": enabled(inventory, "enabled") && enabled(&inventory["settings"], "armor")},
        "selected_item": {"enabled": enabled(&player["selectedItemName"], "enabled")},
        "health": {"enabled": bar_default},
        "mana": {"enabled": bar_default},
        "experience": {"enabled": bar_default},
        "health_text": {"enabled": enabled(&bars["settings"]["numbers"], "health")},
        "speed": {"enabled": bar_default && enabled(&bars["settings"]["displays"], "speed")},
    })
}

pub(super) fn imported_pet_enabled() -> bool {
    enabled(config_value(), "petEnabled")
}

/// Default editor bounds when the corresponding live resource/pet is absent.
/// Live rendering supplies the precise content-dependent dimensions.
pub fn layout_default(key: &str, screen: [f32; 2]) -> ([f32; 2], [f32; 2], f32) {
    let c = config_value();
    let information = &c["information"];
    if let Some((name, size)) = match key {
        "server_info" => Some(("serverInfoDisplay", [62.0, 27.0])),
        "local_clock" => Some(("realTimeDisplay", [40.0, 9.0])),
        _ => None,
    } {
        let (at, scale) = place(&information[name]["position"], screen, size);
        return (at, size, scale);
    }
    let inv = &c["playerHud"]["inventoryHud"];
    let b = &c["playerHud"]["customBars"];
    let inventory = enabled(inv, "enabled");
    let (position, size) = match key {
        "health_text" => {
            let (at, size, scale) = layout_default("health", screen);
            let p = &b["healthTextPosition"];
            return (
                [
                    at[0] + size[0] * scale / 2.0 - 50.0 + number(p, "x", 0.0),
                    at[1] + scale.round() + number(p, "y", 0.0),
                ],
                [100.0, 9.0],
                number(p, "scale", 1.0),
            );
        }
        "hotbar" => (&inv["position"], [166.0, 22.0]),
        "armor" => (&inv["armorPosition"], [22.0, 76.0]),
        "selected_item" => (
            &c["playerHud"]["selectedItemName"]["position"],
            [120.0, 15.0],
        ),
        "pet" => (&c["petDisplay"]["general"]["position"], [110.0, 32.0]),
        "speed" => (&b["speedPosition"], [44.0, 11.0]),
        name => {
            let vanilla = b["settings"]["displays"][name] == "VANILLA";
            let position = if vanilla {
                if name == "health" {
                    "vanillaHealthPosition".into()
                } else {
                    "vanillaExperiencePosition".into()
                }
            } else {
                format!("{name}Position")
            };
            let row = if inventory { 166.0_f32 } else { 182.0_f32 };
            let width = if name == "experience" {
                row - 4.0 - (row * 54.0 / 182.0).round()
            } else {
                (row - 4.0) / 2.0
            };
            let dimension = &b[format!("{name}Dimensions")];
            (
                &b[position],
                if vanilla {
                    [82.0, 9.0]
                } else {
                    [
                        (width + number(dimension, "widthOffset", 0.0)).max(24.0),
                        (14.0 + number(dimension, "heightOffset", 0.0)).max(10.0),
                    ]
                },
            )
        }
    };
    let (mut at, scale) = place(position, screen, size);
    if matches!(key, "health" | "mana" | "experience")
        && inventory
        && b["settings"]["displays"][key] != "VANILLA"
    {
        let old = if key == "experience" { 124 } else { 89 };
        let correction = 8 + (size[0] as i32 + 1) / 2 - (old + 1) / 2;
        at[0] += if key == "health" {
            correction as f32
        } else {
            -correction as f32
        };
    }
    if !matches!(key, "hotbar" | "armor" | "pet") {
        at[1] -= bottom_reservation(c);
    }
    (at, size, scale)
}

pub fn chat_copy_matches(host: &dyn ClientHost, code: i32) -> bool {
    let copy = &config(host)["chat"]["copyChat"];
    chat_tools(CHAT_COPY) && copy["settings"]["key"].as_i64().unwrap_or(340) == i64::from(code)
}

pub fn tick(
    host: &dyn ClientHost,
    skyblock: bool,
    pet_enabled: bool,
    tab: Option<mod_api::ClientTabList>,
) {
    let c = config(host);
    crate::chat_motion::configure(c);
    crate::chat_tabs::configure(c);
    CHAT_TIMESTAMP_FORMAT.get_or_init(|| timestamp_format(c));
    let level = host.local_player().and_then(|p| p.level(host));
    let hud_enabled = crate::skysoft_layout::enabled("player", enabled(c, "enabled"));
    let pet_lines = if skyblock
        && (hud_enabled || pet_enabled)
        && c["petDisplay"]["general"]["enabled"]
            .as_bool()
            .unwrap_or(false)
    {
        tab.map(|tab| {
            // API order is the same drawn player-info order as Skysoft's Tab
            // reader. Header/footer are not widget rows and must not be joined.
            tab.entries
                .into_iter()
                .map(|entry| entry.display)
                .collect::<Vec<_>>()
        })
    } else {
        None
    };
    let mut hud = HUD.lock().unwrap();
    if hud.level != level {
        let pet = if level.is_some() && hud.level.is_some() {
            Some(std::mem::take(&mut hud.pet))
        } else {
            None
        };
        *hud = Hud::new();
        hud.level = level;
        if let Some(pet) = pet {
            hud.pet = pet;
        }
    }
    hud.active = skyblock && level.is_some() && hud_enabled;
    hud.pet_active = skyblock && level.is_some() && pet_enabled;
    if hud.active || hud.pet_active {
        hud.pet
            .update(pet_lines.as_deref().unwrap_or(&[]), Instant::now());
        hud.pet.read_menu(host, Instant::now());
    }
}
pub fn pet_chat(message: &Text) {
    let mut hud = HUD.lock().unwrap();
    if hud.active || hud.pet_active {
        hud.pet.chat(message, Instant::now());
    }
}

pub fn snapshot_due(level: LevelRef) -> bool {
    let mut hud = HUD.lock().unwrap();
    if !(hud.active || hud.pet_active || crate::mask_hud::active(level)) || hud.level != Some(level)
    {
        return false;
    }
    if hud
        .requested
        .is_some_and(|at| at.elapsed() < Duration::from_millis(50))
    {
        return false;
    }
    hud.requested = Some(Instant::now());
    true
}

pub fn active(level: LevelRef) -> bool {
    let hud = HUD.lock().unwrap();
    hud.active && hud.level == Some(level)
}

pub fn observe_snapshot(level: LevelRef, snapshot: Snapshot) {
    let mut hud = HUD.lock().unwrap();
    if (hud.active || hud.pet_active || crate::mask_hud::active(level)) && hud.level == Some(level)
    {
        hud.snapshot = Some((Instant::now(), snapshot));
    }
}
pub fn head_snapshot() -> Option<Option<ItemStack>> {
    let hud = HUD.lock().unwrap();
    let (at, snapshot) = hud.snapshot.as_ref()?;
    if at.elapsed() >= Duration::from_millis(500) || snapshot.armor.len() != 4 {
        return None;
    }
    // Horizon's received armor array is head/chest/legs/feet, unlike
    // Hypixel public API's legacy inv_armor NBT (feet/legs/chest/head).
    Some(snapshot.armor[0].clone())
}

pub fn observe_hearts(level: LevelRef, hearts: Vec<GuiDraw>, height: i32) {
    let mut hud = HUD.lock().unwrap();
    if hud.active && hud.level == Some(level) {
        hud.hearts = hearts;
        hud.hearts_at = Some(Instant::now());
        hud.heart_height = height;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BarValue {
    current: i32,
    maximum: i32,
    overflow: i32,
}

impl BarValue {
    fn regular(self) -> i32 {
        self.current.min(self.maximum)
    }
    fn overflow(self) -> i32 {
        self.overflow.max((self.current - self.maximum).max(0))
    }
    fn displayed(self) -> i32 {
        self.regular() + self.overflow()
    }
}

fn integer(s: &str) -> Option<i32> {
    s.replace(',', "").parse().ok()
}

/// The numeric resource immediately before a stat glyph; unrelated fractions
/// (secrets, skill XP, ability text) must never be treated as health/mana.
fn resource(line: &str, glyphs: &[char]) -> Option<BarValue> {
    let (at, glyph) = line.char_indices().find(|(_, ch)| glyphs.contains(ch))?;
    let number = line[..at]
        .trim_end()
        .rsplit_once(|c: char| !(c.is_ascii_digit() || c == ',' || c == '/'))
        .map_or(line[..at].trim(), |(_, n)| n);
    let (current, maximum) = number.split_once('/')?;
    let current = integer(current)?;
    let maximum = integer(maximum)?;
    if maximum <= 0 {
        return None;
    }
    let tail = line[at + glyph.len_utf8()..].trim_start();
    let tail = tail.strip_prefix("Mana").unwrap_or(tail).trim_start();
    let overflow = tail
        .find(['ʬ', '\u{e017}'])
        .and_then(|end| integer(tail[..end].trim()))
        .unwrap_or(0);
    Some(BarValue {
        current,
        maximum,
        overflow,
    })
}

pub fn actionbar(line: &str) {
    let mut hud = HUD.lock().unwrap();
    if !hud.active {
        return;
    }
    // Skysoft's parser accepts the vanilla glyph and the server font stat glyph.
    if let Some(value) = resource(line, &['❤', '\u{e010}']) {
        hud.health = Some(value);
    }
    if let Some(value) = resource(line, &['✎', '\u{e003}']) {
        hud.mana = Some(value);
    }
}

pub(super) fn number(c: &Value, key: &str, default: f32) -> f32 {
    c[key]
        .as_f64()
        .filter(|v| v.is_finite())
        .map_or(default, |n| n as f32)
}

pub(super) fn enabled(c: &Value, key: &str) -> bool {
    c[key].as_bool().unwrap_or(false)
}

fn bottom_reservation(c: &Value) -> f32 {
    let c = &c["playerHud"]["inventoryHud"];
    if !enabled(c, "enabled") {
        return 0.0;
    }
    4.0 + if enabled(&c["settings"], "inventory") {
        62.0
    } else if enabled(&c["settings"], "armor") || enabled(&c["settings"], "equipment") {
        58.0
    } else {
        0.0
    }
}

/// Softconfig ChromaColour storage is chroma:alpha:red:green:blue.
pub(super) fn color(c: &Value, key: &str, default: u32) -> u32 {
    c[key]
        .as_str()
        .and_then(|s| {
            let parts: Vec<_> = s.split(':').collect();
            if parts.len() != 5 {
                return None;
            }
            let a = parts[1].parse::<u8>().ok()?;
            let r = parts[2].parse::<u8>().ok()?;
            let g = parts[3].parse::<u8>().ok()?;
            let b = parts[4].parse::<u8>().ok()?;
            Some(u32::from_be_bytes([a, r, g, b]))
        })
        .unwrap_or(default)
}

fn anchor(value: f32, centered: bool, explicit: Option<&str>) -> i32 {
    match explicit {
        Some("START") => 0,
        Some("CENTER") => 1,
        Some("END") => 2,
        _ if centered => 1,
        _ if value < 0.0 => 2,
        _ => 0,
    }
}

fn coordinate(anchor: i32, length: i32) -> i32 {
    match anchor {
        1 => length / 2,
        2 => length,
        _ => 0,
    }
}

fn axis(c: &Value, screen: f32, object: f32, horizontal: bool) -> f32 {
    let (key, center, explicit, object_anchor) = if horizontal {
        ("x", "centerX", "horizontalAnchor", "horizontalObjectAnchor")
    } else {
        ("y", "centerY", "verticalAnchor", "verticalObjectAnchor")
    };
    let offset = number(c, key, 0.0) as i32;
    let a = anchor(offset as f32, enabled(c, center), c[explicit].as_str());
    let obj = c[object_anchor]
        .as_str()
        .map_or(a, |s| anchor(0.0, false, Some(s)));
    let object = object.round() as i32;
    // HudPosition.getAbs*0AllowingOverflow clamps the start, not the end.
    (offset + coordinate(a, screen as i32 - object) + coordinate(a, object)
        - coordinate(obj, object))
    .max(0) as f32
}

pub(super) fn place(c: &Value, screen: [f32; 2], size: [f32; 2]) -> ([f32; 2], f32) {
    let scale = number(c, "scale", 1.0).clamp(0.1, 10.0);
    (
        [
            axis(c, screen[0], size[0] * scale, true),
            axis(c, screen[1], size[1] * scale, false),
        ],
        scale,
    )
}

pub(super) fn push(draw: &mut dyn DrawContext, at: [f32; 2], scale: f32) {
    use mod_api::client::hud_layout::PoseOp;
    let _ = draw.gui_paint(&[GuiDraw::Push(vec![
        PoseOp::Translate(at[0], at[1]),
        PoseOp::Scale(scale, scale),
    ])]);
}
pub(super) fn pop(draw: &mut dyn DrawContext) {
    let _ = draw.gui_paint(&[GuiDraw::Pop]);
}

fn rounded(draw: &mut dyn DrawContext, rect: [i32; 4], color: u32) {
    let [x, y, w, h] = rect;
    if w <= 0 || h <= 0 {
        return;
    }
    if h <= 4 {
        draw.fill([x as f32, y as f32, w as f32, h as f32], color);
        return;
    }
    if w > 4 {
        for [rx, ry, rw, rh] in [
            [x + 2, y, w - 4, 1],
            [x + 1, y + 1, w - 2, 1],
            [x, y + 2, w, h - 4],
            [x + 1, y + h - 2, w - 2, 1],
            [x + 2, y + h - 1, w - 4, 1],
        ] {
            draw.fill([rx as f32, ry as f32, rw as f32, rh as f32], color);
        }
        return;
    }
    // Identical per-column boundary to BarFillDirectionKt, including tiny fills.
    for dx in 0..w {
        let inset = (2 - dx.min(w - dx - 1)).max(0);
        if h > inset * 2 {
            draw.fill(
                [
                    (x + dx) as f32,
                    (y + inset) as f32,
                    1.0,
                    (h - inset * 2) as f32,
                ],
                color,
            );
        }
    }
}

fn rgb_offset(color: u32, delta: i32) -> u32 {
    let [a, r, g, b] = color.to_be_bytes();
    u32::from_be_bytes([
        a,
        (i32::from(r) + delta).clamp(0, 255) as u8,
        (i32::from(g) + delta).clamp(0, 255) as u8,
        (i32::from(b) + delta).clamp(0, 255) as u8,
    ])
}

fn glossy(draw: &mut dyn DrawContext, rect: [i32; 4], color: u32) {
    rounded(draw, rect, color);
    let [x, y, w, h] = rect;
    if w > 4 && h > 4 {
        draw.fill(
            [(x + 2) as f32, (y + 1) as f32, (w - 4) as f32, 1.0],
            rgb_offset(color, 42),
        );
        draw.fill(
            [(x + 2) as f32, (y + h - 2) as f32, (w - 4) as f32, 1.0],
            rgb_offset(color, -48),
        );
    }
}

fn outline_text(draw: &mut dyn DrawContext, s: &str, at: [f32; 2], argb: u32, details: &Value) {
    if enabled(details, "textOutline") {
        let outline = color(details, "textOutlineColor", 0xff000000);
        for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            draw.text(s, [at[0] + dx, at[1] + dy], outline, false);
        }
    }
    draw.text(s, at, argb, false);
}

fn separated(n: i32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn short(n: i32) -> String {
    for (unit, divisor) in [("b", 1_000_000_000.0), ("m", 1_000_000.0), ("k", 1_000.0)] {
        if f64::from(n) >= divisor {
            let value = f64::from(n) / divisor;
            let text = if value.abs() >= 100.0 {
                format!("{value:.0}")
            } else {
                format!("{value:.1}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            };
            return format!("{text}{unit}");
        }
    }
    n.to_string()
}

fn resource_text(draw: &dyn DrawContext, value: Option<BarValue>, width: i32) -> String {
    let Some(value) = value else {
        return "---/---".into();
    };
    let exact = format!(
        "{}/{}",
        separated(value.displayed()),
        separated(value.maximum)
    );
    if draw.text_width(&exact) <= (width - 4) as f32 {
        exact
    } else {
        format!("{}/{}", short(value.displayed()), short(value.maximum))
    }
}

fn fill_widths(value: BarValue, inner: i32) -> (i32, i32) {
    let total = ((inner as f32 * value.displayed() as f32
        / (value.maximum + value.overflow()).max(1) as f32)
        .round() as i32)
        .clamp(0, inner);
    let base = ((total as f32 * value.regular() as f32 / value.displayed().max(1) as f32).round()
        as i32)
        .clamp(0, total);
    (base, total - base)
}

fn panel(draw: &mut dyn DrawContext, details: &Value, w: i32, h: i32) {
    let bg = color(details, "backgroundColor", 0xb0101000);
    let line = color(details, "outlineColor", 0xc0226ba5);
    let fill = |draw: &mut dyn DrawContext, rect, c| {
        if enabled(details, "roundedCorners") {
            rounded(draw, rect, c);
        } else {
            let [x, y, w, h] = rect;
            draw.fill([x as f32, y as f32, w as f32, h as f32], c);
        }
    };
    if enabled(details, "outline") {
        fill(draw, [0, 0, w, h], line);
        // The configured background is enabled in the imported preset.
        if enabled(details, "background") {
            fill(draw, [1, 1, w - 2, h - 2], bg);
        }
    } else if enabled(details, "background") {
        fill(draw, [0, 0, w, h], bg);
    }
}

fn grid(
    draw: &mut dyn DrawContext,
    c: &Value,
    pos: &Value,
    slots: &[Option<ItemStack>],
    columns: i32,
    selected: Option<usize>,
    layout_key: &str,
) {
    let rows = slots.len() as i32 / columns;
    let (w, h) = (columns * 18 + 4, rows * 18 + 4);
    let (at, scale) = place(pos, draw.size(), [w as f32, h as f32]);
    let (at, scale) =
        crate::skysoft_layout::place(layout_key, draw.size(), [w as f32, h as f32], at, scale);
    push(draw, at, scale);
    let details = &c["details"];
    panel(draw, details, w, h);
    for (i, slot) in slots.iter().enumerate() {
        let x = 2 + i as i32 % columns * 18;
        let y = 2 + i as i32 / columns * 18;
        if enabled(details, "slotBackgrounds") {
            rounded(
                draw,
                [x, y, 18, 18],
                color(details, "slotBackgroundColor", 0xd01e1e24),
            );
        }
        if let Some(stack) = slot {
            draw.item_stack(stack, [(x + 1) as f32, (y + 1) as f32], 16.0);
            if stack.count() != 1 {
                let count = stack.count().to_string();
                draw.text(
                    &count,
                    [(x + 18) as f32 - draw.text_width(&count), (y + 10) as f32],
                    color(details, "itemCountColor", 0xff715d9e),
                    enabled(details, "itemCountShadow"),
                );
            }
        }
        if selected == Some(i) {
            let right = x + 18;
            let bottom = y + 18;
            // InventoryHudRenderable.drawOutline, rounded 1-pixel cyan border.
            for rect in [
                [x + 2, y, 14, 1],
                [x + 1, y + 1, 1, 1],
                [right - 2, y + 1, 1, 1],
                [x, y + 2, 1, 14],
                [right - 1, y + 2, 1, 14],
                [x + 1, bottom - 2, 1, 1],
                [right - 2, bottom - 2, 1, 1],
                [x + 2, bottom - 1, 14, 1],
            ] {
                let [x, y, w, h] = rect;
                draw.fill([x as f32, y as f32, w as f32, h as f32], 0xff55ffff);
            }
        }
    }
    pop(draw);
}

fn bars(draw: &mut dyn DrawContext, c: &Value, inventory: bool, hud: &Hud, snapshot: &Snapshot) {
    let details = &c["details"];
    let row_width: i32 = if inventory { 166 } else { 182 };
    let vitality_width = (row_width as f32 * 54.0 / 182.0).round() as i32;
    for (name, value, default_width, icon) in [
        ("health", hud.health, (row_width - 4) / 2, "\u{e010}"),
        ("mana", hud.mana, (row_width - 4) / 2, "\u{e003}"),
        ("experience", None, row_width - 4 - vitality_width, ""),
    ] {
        if !crate::skysoft_layout::enabled(name, enabled(c, "enabled")) {
            continue;
        }
        let vanilla = c["settings"]["displays"][name] == "VANILLA";
        let position_key = if vanilla {
            format!(
                "vanilla{}Position",
                if name == "health" {
                    "Health"
                } else {
                    "Experience"
                }
            )
        } else {
            format!("{name}Position")
        };
        let dimension = &c[format!("{name}Dimensions")];
        let width = if vanilla {
            82
        } else {
            (default_width + number(dimension, "widthOffset", 0.0) as i32).max(24)
        };
        let height = if vanilla {
            9
        } else {
            (14 + number(dimension, "heightOffset", 0.0) as i32).max(10)
        };
        let show_icon = !vanilla && enabled(&details[name], "showIcon");
        let track_x = if show_icon && details["icons"] == "LEFT" {
            10
        } else {
            0
        };
        let track_width = width - if show_icon { 10 } else { 0 };
        let (mut at, scale) = place(
            &c[&position_key],
            draw.size(),
            [width as f32, height as f32],
        );
        let vanilla_health = vanilla && name == "health";
        if !vanilla && inventory {
            let old = if name == "experience" { 124 } else { 89 };
            let correction = (182 - row_width) / 2 + (width + 1) / 2 - (old + 1) / 2;
            at[0] += if name == "health" {
                correction as f32
            } else {
                -correction as f32
            };
        }
        at[1] -= bottom_reservation(config_value());
        let placement = if vanilla_health {
            crate::skysoft_layout::place_untracked
        } else {
            crate::skysoft_layout::place
        };
        let (at, scale) = placement(name, draw.size(), [width as f32, height as f32], at, scale);
        if c["settings"]["displays"][name] == "CUSTOM" {
            push(draw, at, scale);
            let bar_height = (height - 7).max(3);
            let d = &details[name];
            rounded(
                draw,
                [track_x, 5, track_width, bar_height],
                color(d, "backgroundColor", 0xc0101010),
            );
            if name == "experience" {
                let width =
                    ((track_width - 2) as f32 * snapshot.progress.clamp(0.0, 1.0)).round() as i32;
                glossy(
                    draw,
                    [track_x + 1, 6, width, bar_height - 2],
                    color(d, "barColor", 0xff7bff4a),
                );
            } else if let Some(value) = value {
                let (base, overflow) = fill_widths(value, track_width - 2);
                glossy(
                    draw,
                    [track_x + 1, 6, base, bar_height - 2],
                    color(d, "barColor", 0xff7bb8ff),
                );
                glossy(
                    draw,
                    [track_x + 1 + base, 6, overflow, bar_height - 2],
                    color(d, "overflowColor", 0xff4974ff),
                );
            }
            if show_icon {
                outline_text(
                    draw,
                    icon,
                    [
                        if track_x > 0 {
                            0.0
                        } else {
                            (width - 10) as f32
                        },
                        (5 + (bar_height - 9) / 2) as f32,
                    ],
                    color(d, "iconColor", 0xff475fff),
                    details,
                );
            }
            pop(draw);
        }
        let show_number = enabled(&c["settings"]["numbers"], name);
        if if name == "health" {
            crate::skysoft_layout::enabled("health_text", show_number)
        } else {
            show_number
        } {
            let text = if name == "experience" {
                snapshot.level.to_string()
            } else {
                resource_text(draw, value, track_width)
            };
            let p = &c[format!("{name}TextPosition")];
            let multiplier = crate::skysoft_layout::scale(name);
            let text_scale = number(p, "scale", 1.0) * multiplier;
            let text_width = (draw.text_width(&text) * text_scale).round() as i32;
            let center = ((track_x as f32 + track_width as f32 / 2.0) * scale).round();
            let x = at[0] + center - (text_width / 2) as f32 + number(p, "x", 0.0) * multiplier;
            let y = at[1] + scale.round() + number(p, "y", 0.0) * multiplier;
            let (mut text_at, text_scale) = if name == "health" {
                crate::skysoft_layout::place(
                    "health_text",
                    draw.size(),
                    [draw.text_width(&text), 9.0],
                    [x, y],
                    text_scale,
                )
            } else {
                ([x, y], text_scale)
            };
            if vanilla_health {
                text_at[1] +=
                    heart_stack_offset(&c[&position_key], draw.size(), hud.heart_height, scale);
            }
            push(draw, text_at, text_scale);
            outline_text(
                draw,
                &text,
                [0.0, 0.0],
                color(&details[name], "textColor", 0xffffffff),
                details,
            );
            pop(draw);
        }
    }
    if crate::skysoft_layout::enabled(
        "speed",
        enabled(c, "enabled") && enabled(&c["settings"]["displays"], "speed"),
    ) {
        let (at, scale) = place(&c["speedPosition"], draw.size(), [44.0, 11.0]);
        let (at, scale) = crate::skysoft_layout::place(
            "speed",
            draw.size(),
            [44.0, 11.0],
            [at[0], at[1] - bottom_reservation(config_value())],
            scale,
        );
        push(draw, at, scale);
        let d = &details["speed"];
        rounded(draw, [0, 1, 44, 9], color(d, "backgroundColor", 0xc0101010));
        let value = separated(snapshot.speed);
        let icon = if enabled(d, "showIcon") {
            "\u{e022}"
        } else {
            ""
        };
        let icon_width = if icon.is_empty() {
            0.0
        } else {
            draw.text_width(icon) + 1.0
        };
        let x = ((44.0 - icon_width - draw.text_width(&value)) / 2.0).round();
        outline_text(
            draw,
            icon,
            [x, 2.0],
            color(d, "iconColor", 0xffffffff),
            details,
        );
        outline_text(
            draw,
            &value,
            [x + icon_width, 2.0],
            color(d, "textColor", 0xffffffff),
            details,
        );
        pop(draw);
    }
}

pub fn render(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    information: super::skysoft_server_info::Settings,
) {
    let c = config(host);
    super::skysoft_server_info::render(host, draw, &c["information"], information);
    let mut hud = HUD.lock().unwrap();
    if (hud.active || hud.pet_active)
        && !hud
            .snapshot
            .as_ref()
            .is_some_and(|(_, snapshot)| snapshot.spectator)
    {
        let Hud {
            pet, pet_renderer, ..
        } = &mut *hud;
        pet_renderer
            .get_or_insert_with(super::skysoft_pet_render::Renderer::default)
            .render(host, draw, &c["petDisplay"], pet);
    }
    if !hud.active || !hud.ready() {
        return;
    }
    let mut transformed = crate::skysoft_hud_draw::HudDraw::new(draw);
    let draw: &mut dyn DrawContext = &mut transformed;
    let snapshot = &hud.snapshot.as_ref().unwrap().1;
    let inventory = &c["playerHud"]["inventoryHud"];
    let hotbar = crate::skysoft_layout::enabled("hotbar", enabled(inventory, "enabled"));
    if host.screen_menu().is_none() || enabled(&inventory["settings"], "showInScreens") {
        if hotbar {
            grid(
                draw,
                inventory,
                &inventory["position"],
                &snapshot.hotbar,
                9,
                Some(snapshot.selected),
                "hotbar",
            );
        }
        if crate::skysoft_layout::enabled(
            "armor",
            enabled(inventory, "enabled") && enabled(&inventory["settings"], "armor"),
        ) {
            grid(
                draw,
                inventory,
                &inventory["armorPosition"],
                &snapshot.armor,
                1,
                None,
                "armor",
            );
        }
    }
    let b = &c["playerHud"]["customBars"];
    bars(draw, b, hotbar, &hud, snapshot);
    let selected = &c["playerHud"]["selectedItemName"];
    if crate::skysoft_layout::enabled("selected_item", enabled(selected, "enabled"))
        && let Some(Some(stack)) = snapshot.hotbar.get(snapshot.selected)
    {
        let alpha = if enabled(&selected["settings"], "alwaysVisible") {
            255
        } else {
            (snapshot.highlight_ticks * 256 / 10).clamp(0, 255)
        };
        if alpha > 0 {
            let name = stack
                .display_name(host)
                .unwrap_or_else(|| Text::literal(""));
            let width = draw.text_width(&name.plain()) + 8.0;
            let (at, scale) = place(&selected["position"], draw.size(), [width, 15.0]);
            let (at, scale) = crate::skysoft_layout::place(
                "selected_item",
                draw.size(),
                [width, 15.0],
                [at[0], at[1] - bottom_reservation(c)],
                scale,
            );
            push(draw, at, scale);
            if enabled(&selected["details"], "background") {
                let opacity = number(&selected["details"], "backgroundOpacity", 40.0);
                let bg = ((alpha as f32 * opacity / 100.0).round() as u32) << 24;
                rounded(draw, [0, 0, width as i32, 15], bg);
            }
            let _ = draw.gui_paint(&[GuiDraw::Text {
                text: name,
                x: 4,
                y: 3,
                color: ((alpha as u32) << 24) | 0xffffff,
                shadow: true,
            }]);
            pop(draw);
        }
    }
}

/// Only cancel layers for which a replacement is actually available this frame.
pub fn layer_pre(host: &dyn ClientHost, layer: &str, draw: &mut dyn DrawContext) -> bool {
    let c = config(host);
    let hud = HUD.lock().unwrap();
    if !hud.active || !hud.ready() {
        return false;
    }
    match layer {
        "minecraft:hotbar" => crate::skysoft_layout::enabled(
            "hotbar",
            enabled(&c["playerHud"]["inventoryHud"], "enabled"),
        ),
        "minecraft:effects" => false,
        "minecraft:selected_item_name" => crate::skysoft_layout::enabled(
            "selected_item",
            enabled(&c["playerHud"]["selectedItemName"], "enabled"),
        ),
        "minecraft:contextual_info_bar" => crate::skysoft_layout::enabled(
            "experience",
            enabled(&c["playerHud"]["customBars"], "enabled"),
        ),
        "minecraft:vehicle_health" => crate::skysoft_layout::enabled(
            "health",
            enabled(&c["playerHud"]["customBars"], "enabled"),
        ),
        "minecraft:player_health"
            if crate::skysoft_layout::enabled(
                "health",
                enabled(&c["playerHud"]["customBars"], "enabled"),
            ) && hud
                .hearts_at
                .is_some_and(|at| at.elapsed() < Duration::from_millis(100)) =>
        {
            let mut transformed = crate::skysoft_hud_draw::HudDraw::new(draw);
            let draw: &mut dyn DrawContext = &mut transformed;
            let b = &c["playerHud"]["customBars"];
            if b["settings"]["displays"]["health"] == "VANILLA" {
                let screen = draw.size();
                let position = &b["vanillaHealthPosition"];
                let (at, scale) = place(position, screen, [82.0, 9.0]);
                let (mut at, scale) = crate::skysoft_layout::place(
                    "health",
                    screen,
                    [82.0, 9.0],
                    [at[0], at[1] - bottom_reservation(c)],
                    scale,
                );
                at[1] += heart_stack_offset(position, screen, hud.heart_height, scale);
                let top = screen[1] as i32 - 39 - (hud.heart_height - 9);
                push(draw, at, scale);
                push(
                    draw,
                    [-(screen[0] as i32 / 2 - 91) as f32, -top as f32],
                    1.0,
                );
                let _ = draw.gui_paint(&hud.hearts);
                pop(draw);
                pop(draw);
            }
            true
        }
        _ => false,
    }
}

// Keep editor positions at the one-row anchor; the live SkySoft layout
// measures from the top of the full heart stack.
fn heart_stack_offset(position: &Value, screen: [f32; 2], height: i32, scale: f32) -> f32 {
    axis(position, screen[1], height as f32 * scale, false)
        - axis(position, screen[1], 9.0 * scale, false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn stable_hearts_keep_vanilla_rows_without_random_or_regeneration_offsets() {
        assert_eq!(super::stable_heart_y(9, 20.0, 0, 334), 295);
        assert_eq!(super::stable_heart_y(0, 20.0, 0, 334), 295);
        assert_eq!(super::stable_heart_y(10, 20.0, 4, 334), 285);
        assert_eq!(super::stable_heart_y(9, 20.0, 4, 334), 295);
        assert_eq!(super::stable_heart_y(40, 100.0, 0, 334), 267);
    }
    use super::*;
    #[test]
    fn skysoft_health_text_follows_absorption_rows_up_and_back_down() {
        let position = serde_json::json!({"y": 38, "verticalAnchor": "END"});
        let screen = [480.0, 270.0];
        let offset = |maximum, absorption| {
            heart_stack_offset(
                &position,
                screen,
                heart_stack_height(maximum, absorption),
                1.0,
            )
        };
        assert_eq!(offset(20.0, 0), 0.0);
        assert_eq!(offset(20.0, 4), -10.0);
        assert_eq!(offset(20.0, 24), -18.0);
        assert_eq!(offset(20.0, 0), 0.0);
    }
    #[derive(Default)]
    struct Drawing {
        fills: Vec<([f32; 4], u32)>,
    }
    impl DrawContext for Drawing {
        fn fill(&mut self, rect: [f32; 4], color: u32) {
            self.fills.push((rect, color));
        }
        fn text_width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    #[test]
    fn glossy_fill_keeps_two_pixel_corners_and_reference_highlight_shade() {
        let mut drawing = Drawing::default();
        glossy(&mut drawing, [0, 0, 9, 7], 0xff7bb8ff);
        let mut pixels = [[0_u32; 9]; 7];
        for ([x, y, w, h], color) in drawing.fills {
            for row in pixels.iter_mut().skip(y as usize).take(h as usize) {
                for pixel in row.iter_mut().skip(x as usize).take(w as usize) {
                    *pixel = color;
                }
            }
        }
        assert_eq!(
            pixels[0],
            [
                0, 0, 0xff7bb8ff, 0xff7bb8ff, 0xff7bb8ff, 0xff7bb8ff, 0xff7bb8ff, 0, 0
            ]
        );
        assert_eq!(pixels[1][2], 0xffa5e2ff);
        assert_eq!(pixels[3][0], 0xff7bb8ff);
        assert_eq!(pixels[5][2], 0xff4b88cf);
        assert_eq!(pixels[6][0], 0);
    }

    #[test]
    fn resource_numbers_compact_only_when_the_exact_pair_does_not_fit() {
        let draw = Drawing::default();
        let value = Some(BarValue {
            current: 1234,
            maximum: 5000,
            overflow: 0,
        });
        assert_eq!(resource_text(&draw, value, 81), "1,234/5,000");
        assert_eq!(resource_text(&draw, value, 50), "1.2k/5k");
        assert_eq!(resource_text(&draw, None, 81), "---/---");
        assert_eq!(short(123456), "123k");
    }
    #[test]
    fn resource_parser_uses_the_stat_glyph_not_other_fractions() {
        assert_eq!(
            resource("Secrets 1/5   1,234/5,000❤   800/1,000✎ Mana 150ʬ", &['✎']),
            Some(BarValue {
                current: 800,
                maximum: 1000,
                overflow: 150
            })
        );
        assert_eq!(
            resource("Secrets 1/5   1,234/5,000❤   800/1,000✎ Mana", &['❤']),
            Some(BarValue {
                current: 1234,
                maximum: 5000,
                overflow: 0
            })
        );
        assert_eq!(resource("Secrets 1/5   Ability unavailable", &['✎']), None);
        assert_eq!(resource("0/0✎ Mana", &['✎']), None);
    }
    #[test]
    fn resource_overflow_matches_skysoft_capacity_and_regular_split() {
        assert_eq!(
            fill_widths(
                BarValue {
                    current: 800,
                    maximum: 1000,
                    overflow: 150
                },
                69
            ),
            (48, 9)
        );
        assert_eq!(
            fill_widths(
                BarValue {
                    current: 1200,
                    maximum: 1000,
                    overflow: 0
                },
                69
            ),
            (58, 11)
        );
        assert_eq!(
            fill_widths(
                BarValue {
                    current: 0,
                    maximum: 1000,
                    overflow: 0
                },
                69
            ),
            (0, 0)
        );
    }
    #[test]
    fn imported_anchors_include_object_anchor_and_scaled_armor_bounds() {
        let c: Value =
            serde_json::from_str(include_str!("../data/skyblock_core/skysoft_hud.json")).unwrap();
        assert_eq!(
            place(
                &c["playerHud"]["inventoryHud"]["armorPosition"],
                [960.0, 540.0],
                [22.0, 76.0]
            ),
            ([930.0, 451.0], 1.1)
        );
        assert_eq!(
            place(
                &c["playerHud"]["inventoryHud"]["position"],
                [960.0, 540.0],
                [166.0, 22.0]
            ),
            ([400.0, 517.0], 1.0)
        );
        assert_eq!(
            axis(&c["petDisplay"]["general"]["position"], 960.0, 100.0, true),
            788.0
        );
    }
}
