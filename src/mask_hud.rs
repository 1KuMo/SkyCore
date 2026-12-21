// SPDX-License-Identifier: BSD-3-Clause
//! Odin 0.3.6 InvincibilityTimer: real icons, server-tick timers and equipped mark.
//! See licenses/odin/NOTICE.md. No party messages or gameplay actions are sent.
use mod_api::{ClientHost, DrawContext, ItemStack, LevelRef};
use serde_json::Value;
use std::sync::{Mutex, OnceLock};

const TEXTURES: [&str; 3] = [
    "9bbe721d7ad8ab965f08cbec0b834f779b5197f79da4aea3d13d253ece9dec2",
    "12716ecbf5b8da00b05f316ec6af61e8bd02805b21eb8e440151468dc656549c",
    "66b1b59bc890c9c97527787dde20600c8b86f6b9912d51a6bfcdb0e4c2aa3c97",
];
#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub alert: bool,
    pub dungeons_only: bool,
    pub boss_only: bool,
    pub show: [bool; 3],
    pub at: [f32; 2],
    pub scale: f32,
}
impl Settings {
    pub fn load(c: &Value) -> Self {
        let flag = |key: &str, fallback| c[key].as_bool().unwrap_or(fallback);
        Self {
            enabled: flag("enabled", true),
            alert: flag("alert", true),
            dungeons_only: flag("dungeons_only", true),
            boss_only: flag("boss_only", false),
            show: [
                flag("spirit", true),
                flag("bonzo", true),
                flag("phoenix", true),
            ],
            at: [
                c["x"].as_f64().unwrap_or(671.0) as f32,
                c["y"].as_f64().unwrap_or(359.0) as f32,
            ],
            scale: (c["scale"].as_f64().unwrap_or(2.3000026) as f32).clamp(0.2, 5.0),
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}
pub fn rect(settings: &Settings, screen: [f32; 2]) -> [f32; 4] {
    let size = [
        60.0 * settings.scale,
        settings.show.iter().filter(|v| **v).count() as f32 * 14.0 * settings.scale,
    ];
    [
        settings.at[0].clamp(0.0, (screen[0] - size[0]).max(0.0)),
        settings.at[1].clamp(0.0, (screen[1] - size[1]).max(0.0)),
        size[0],
        size[1],
    ]
}
#[derive(Default)]
struct Tracker {
    level: Option<LevelRef>,
    enabled: bool,
    visible: bool,
    alert: bool,
    pending_alert: Option<usize>,
    active: [u32; 3],
    cooldown: [u32; 3],
}
fn state() -> &'static Mutex<Tracker> {
    static STATE: OnceLock<Mutex<Tracker>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Tracker::default()))
}
pub fn scope(level: Option<LevelRef>, dungeon: bool, boss: bool, settings: &Settings) {
    let mut t = state().lock().unwrap();
    if t.level != level {
        *t = Tracker::default();
        t.level = level;
    }
    t.enabled = settings.enabled && level.is_some() && (!settings.dungeons_only || dungeon);
    t.visible = t.enabled && (!settings.boss_only || boss);
    t.alert = settings.alert;
}
pub fn active(level: LevelRef) -> bool {
    let t = state().lock().unwrap();
    t.enabled && t.level == Some(level)
}
pub fn ping(level: LevelRef, id: i32) {
    if id == 0 {
        return;
    }
    let mut t = state().lock().unwrap();
    if t.level != Some(level) {
        return;
    }
    for n in 0..3 {
        t.active[n] = t.active[n].saturating_sub(1);
        t.cooldown[n] = t.cooldown[n].saturating_sub(1);
    }
}
fn proc_kind(line: &str) -> Option<usize> {
    if line == "Second Wind Activated! Your Spirit Mask saved your life!" {
        return Some(0);
    }
    if line == "Your Phoenix Pet saved you from certain death!" {
        return Some(2);
    }
    static BONZO: OnceLock<regex::Regex> = OnceLock::new();
    BONZO
        .get_or_init(|| regex::Regex::new(r"^Your (?:. )?Bonzo's Mask saved your life!$").unwrap())
        .is_match(line)
        .then_some(1)
}
fn bonzo_cooldown(lore: impl DoubleEndedIterator<Item = impl AsRef<str>>) -> Option<u32> {
    lore.rev().find_map(|line| {
        let clean = crate::clean_zone_text(line.as_ref());
        clean
            .strip_prefix("Cooldown: ")?
            .strip_suffix('s')?
            .parse::<u32>()
            .ok()
            .filter(|v| *v <= 86_400)
    })
}
pub fn chat(host: &dyn ClientHost, line: &str) {
    let Some(kind) = proc_kind(line) else {
        return;
    };
    let custom = if kind == 1 {
        crate::skysoft_hud::head_snapshot()
            .flatten()
            .and_then(|head| bonzo_cooldown(head.lore(host).into_iter().map(|line| line.plain())))
    } else {
        None
    };
    let mut t = state().lock().unwrap();
    if !t.enabled {
        return;
    }
    // User-requested correction to Odin: Phoenix orange invulnerability is
    // shortened from 80 to 60 server ticks. Reuse cooldown is unchanged.
    t.active[kind] = [60, 60, 60][kind];
    t.cooldown[kind] = custom.unwrap_or([30, 180, 60][kind]) * 20;
    if t.alert {
        t.pending_alert = Some(kind);
        let _ = host.play_local_sound(
            &mod_api::SoundPlay::ui("minecraft:block.note_block.pling"),
            0,
        );
    }
}
pub fn take_alert() -> Option<&'static str> {
    state()
        .lock()
        .unwrap()
        .pending_alert
        .take()
        .map(|kind| ["Spirit", "Bonzo", "Phoenix"][kind])
}
fn label(text: &mut String, active: u32, cooldown: u32) -> u32 {
    use std::fmt::Write as _;
    text.clear();
    if active > 0 {
        let _ = write!(text, "{:.2}s", active as f32 / 20.0);
        0xffffaa00
    } else if cooldown > 0 {
        let _ = write!(text, "{:.2}s", cooldown as f32 / 20.0);
        0xffff5555
    } else {
        text.push('✔');
        0xff55ff55
    }
}
pub fn render(host: &dyn ClientHost, draw: &mut dyn DrawContext, settings: &Settings) {
    let (active, cooldown) = {
        let t = state().lock().unwrap();
        if !t.visible {
            return;
        }
        (t.active, t.cooldown)
    };
    static ICONS: OnceLock<Mutex<Option<Vec<Option<ItemStack>>>>> = OnceLock::new();
    let mut icons = ICONS.get_or_init(|| Mutex::new(None)).lock().unwrap();
    let icons = icons.get_or_insert_with(|| {
        TEXTURES
            .iter()
            .map(|texture| crate::skysoft_pet_render::texture_head(host, texture))
            .collect()
    });
    let head = crate::skysoft_hud::head_snapshot()
        .flatten()
        .and_then(|s| crate::protection::custom_string(&s, "id"));
    let [x, y, _, _] = rect(settings, draw.size());
    let mut transformed = crate::skysoft_hud_draw::HudDraw::new(draw);
    let draw: &mut dyn DrawContext = &mut transformed;
    crate::skysoft_hud::push(draw, [x, y], settings.scale);
    let mut row = 0;
    let mut text = String::new();
    for kind in 0..3 {
        if !settings.show[kind] {
            continue;
        }
        let y = row as f32 * 14.0;
        if let Some(icon) = &icons[kind] {
            draw.item_stack(icon, [0.0, y - 1.0], 16.0);
        }
        let equipped = match kind {
            0 => matches!(head.as_deref(), Some("SPIRIT_MASK" | "STARRED_SPIRIT_MASK")),
            1 => matches!(head.as_deref(), Some("BONZO_MASK" | "STARRED_BONZO_MASK")),
            _ => false, // Odin marks worn masks, not the Phoenix row.
        };
        if equipped {
            draw.fill([14.0, y + 3.0, 1.0, 9.0], 0xffaa00aa);
        }
        let color = label(&mut text, active[kind], cooldown[kind]);
        draw.text(&text, [16.0, y + 3.0], color, true);
        row += 1;
    }
    crate::skysoft_hud::pop(draw);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_proc_messages_and_lore_control_odin_timers() {
        assert_eq!(
            proc_kind("Second Wind Activated! Your Spirit Mask saved your life!"),
            Some(0)
        );
        assert_eq!(
            proc_kind("Your Phoenix Pet saved you from certain death!"),
            Some(2)
        );
        assert_eq!(proc_kind("Your Bonzo's Mask saved your life!"), Some(1));
        assert_eq!(
            proc_kind("Party > Tester: Your Bonzo's Mask saved your life!"),
            None
        );
        assert_eq!(
            proc_kind("Your Bonzo's Mask saved your life! trailing"),
            None
        );
        assert_eq!(
            bonzo_cooldown(["§7Cooldown: 360s", "Cooldown: 180s"].into_iter()),
            Some(180)
        );
        let mut text = String::new();
        assert_eq!(label(&mut text, 60, 3600), 0xffffaa00);
        assert_eq!(text, "3.00s");
        assert_eq!(label(&mut text, 0, 3598), 0xffff5555);
        assert_eq!(text, "179.90s");
        assert_eq!(label(&mut text, 0, 0), 0xff55ff55);
        assert_eq!(text, "✔");
    }
}
