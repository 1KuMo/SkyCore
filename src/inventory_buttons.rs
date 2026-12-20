// SPDX-License-Identifier: LGPL-3.0-only
//! SkySoft 0.1.33 inventory-button canvas, activation and editable button records.
//! All commands originate from an explicit left-click; previews never execute.
use mod_api::{
    ClientHost, ConfigFileError, ConfigPath, DrawContext, ItemStack, LevelRef, ScreenView, Text,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const FILE: &str = "skyblock_core/inventory_buttons.json";
const STYLES: [[i32; 3]; 7] = [
    [-9737365, -13882324, -12566464],
    [-13666108, -15453358, -14791302],
    [-12345273, -15254246, -14328792],
    [-3702238, -11718388, -9090542],
    [-6533684, -13297590, -11393679],
    [-2604221, -11921384, -9165531],
    [-16734554, -16237765, -15835811],
];
type Rect = [f32; 4];
fn hit([x, y, w, h]: Rect, p: [f32; 2]) -> bool {
    p[0] >= x && p[0] < x + w && p[1] >= y && p[1] < y + h
}
fn intersects(a: Rect, b: Rect) -> bool {
    a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
}
fn flag(b: &Value, k: &str) -> bool {
    b[k].as_bool().unwrap_or(false)
}
fn num(b: &Value, k: &str, d: f32) -> f32 {
    b[k].as_f64()
        .filter(|n| n.is_finite())
        .map_or(d, |n| n as f32)
}
fn scale(b: &Value) -> f32 {
    num(b, "scale", 1.0).clamp(0.5, 3.0)
}
#[derive(Clone, Copy)]
struct Canvas {
    rect: Rect,
    player: bool,
}
impl Canvas {
    fn anchor(self) -> (f32, f32) {
        let h = if self.player {
            self.rect[3]
        } else {
            self.rect[3].min(166.0)
        };
        (
            self.rect[1]
                + if self.player {
                    0.0
                } else {
                    ((self.rect[3] - 166.0).max(0.0) / 2.0).floor()
                },
            h,
        )
    }
    fn bounds(self, b: &Value) -> Rect {
        let (top, h) = self.anchor();
        let relative = num(b, "y", 0.0) + if flag(b, "anchorBottom") { h } else { 0.0 };
        let y = if relative < 0.0 {
            self.rect[1] + relative
        } else if relative >= h {
            self.rect[1] + self.rect[3] + relative - h
        } else {
            top + relative
        };
        let x = self.rect[0]
            + if flag(b, "anchorRight") {
                self.rect[2]
            } else {
                0.0
            }
            + num(b, "x", 0.0);
        let size = (18.0 * scale(b)).round();
        let growth = size - 18.0;
        [
            x - if x + 18.0 <= self.rect[0] {
                growth
            } else {
                0.0
            },
            y - if y + 18.0 <= self.rect[1] {
                growth
            } else {
                0.0
            },
            size,
            size,
        ]
    }
    fn move_to(self, b: &mut Value, mut at: [f32; 2]) {
        let size = (18.0 * scale(b)).round();
        if at[0] + size <= self.rect[0] {
            at[0] += size - 18.0;
        }
        if at[1] + size <= self.rect[1] {
            at[1] += size - 18.0;
        }
        let (top, h) = self.anchor();
        let y = if at[1] < self.rect[1] {
            at[1] - self.rect[1]
        } else if at[1] >= self.rect[1] + self.rect[3] {
            h + at[1] - self.rect[1] - self.rect[3]
        } else {
            at[1] - top
        };
        b["x"] = json!(
            (at[0]
                - self.rect[0]
                - if flag(b, "anchorRight") {
                    self.rect[2]
                } else {
                    0.0
                })
            .round() as i32
        );
        b["y"] = json!((y - if flag(b, "anchorBottom") { h } else { 0.0 }).round() as i32);
    }
}
#[derive(Clone)]
enum Action {
    Select(usize),
    Add,
    Duplicate,
    Delete,
    Field(&'static str),
    Toggle(&'static str),
    Style(usize),
    Bind,
    Done,
}
#[derive(Default)]
struct State {
    loaded: bool,
    value: Value,
    error: Option<String>,
    selected: Option<usize>,
    field: Option<&'static str>,
    edit_text: String,
    select_all: bool,
    waiting_key: bool,
    hits: Vec<(Rect, Action)>,
    preview: Option<Canvas>,
    drag: Option<[f32; 2]>,
    hover: Option<(usize, Instant)>,
    icons: HashMap<String, ItemStack>,
    pending: Option<(LevelRef, Instant, String)>,
    dirty: bool,
}
fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}
fn read(host: &dyn ClientHost) -> Result<Value, String> {
    let path = ConfigPath::new(FILE).map_err(|e| e.to_string())?;
    let value = match host.data_files().read(&path) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes).map_err(|e| e.to_string())?,
        Err(ConfigFileError::NotFound) => {
            serde_json::from_str(include_str!("../data/skyblock_core/inventory_buttons.json"))
                .unwrap()
        }
        Err(e) => return Err(e.to_string()),
    };
    if !value.is_object()
        || !value["buttons"]
            .as_array()
            .is_some_and(|buttons| buttons.len() <= 256 && buttons.iter().all(Value::is_object))
    {
        return Err("Invalid inventory button settings".into());
    }
    Ok(value)
}
impl State {
    fn init(&mut self, host: &dyn ClientHost) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match read(host) {
            Ok(v) => self.value = v,
            Err(e) => self.error = Some(e),
        }
    }
    fn save(&mut self, host: &dyn ClientHost) {
        let result = (|| {
            let mut latest = read(host)?;
            latest["buttons"] = self.value["buttons"].clone();
            let bytes = serde_json::to_vec_pretty(&latest).map_err(|e| e.to_string())?;
            let path = ConfigPath::new(FILE).map_err(|e| e.to_string())?;
            host.data_files()
                .write(&path, &bytes)
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(latest)
        })();
        match result {
            Ok(v) => {
                self.value = v;
                self.error = None;
                self.dirty = false;
            }
            Err(e) => self.error = Some(e),
        }
    }
    fn placements(
        &self,
        canvas: Canvas,
        reserved: Option<Rect>,
        editor: bool,
    ) -> Vec<(usize, Rect)> {
        self.value["buttons"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(i, b)| {
                if !editor && b["command"].as_str().unwrap_or("").trim().is_empty() {
                    return None;
                }
                if flag(b, "playerInvOnly") && !canvas.player {
                    return None;
                }
                let r = canvas.bounds(b);
                if !canvas.player && intersects(canvas.rect, r)
                    || reserved.is_some_and(|p| intersects(p, r))
                {
                    return None;
                }
                Some((i, r))
            })
            .collect()
    }
    fn icon(&mut self, host: &dyn ClientHost, key: &str) -> Option<ItemStack> {
        if let Some(icon) = self.icons.get(key) {
            return Some(icon.clone());
        }
        static MODELS: OnceLock<Value> = OnceLock::new();
        let models = MODELS.get_or_init(|| {
            serde_json::from_str(include_str!(
                "../data/skyblock_core/inventory_button_icons.json"
            ))
            .unwrap()
        });
        let model = if key.starts_with("minecraft:") {
            json!({"id":key})
        } else if let Some(name) = key.strip_prefix("player:") {
            if name.is_empty()
                || name.len() > 16
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return None;
            }
            json!({"id":"minecraft:player_head","components":{"minecraft:profile":{"name":name}}})
        } else {
            models["models"][key].clone()
        };
        let icon = crate::skysoft_pet_render::stack(host, &model)?;
        self.icons.insert(key.into(), icon.clone());
        Some(icon)
    }
    fn draw_button(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        index: usize,
        r: Rect,
        hover: bool,
        selected: bool,
    ) {
        let b = self.value["buttons"][index].clone();
        let style = STYLES[num(&b, "backgroundIndex", 0.0).clamp(0.0, 6.0) as usize];
        let s = r[2] / 18.0;
        for (inset, height, color) in [
            (0.0, 18.0, style[0]),
            (1.0, 16.0, style[1]),
            (2.0, 5.0, style[2]),
        ] {
            draw.fill(
                [
                    r[0] + inset * s,
                    r[1] + inset * s,
                    (18.0 - 2.0 * inset) * s,
                    height * s,
                ],
                color as u32,
            );
        }
        if hover {
            draw.fill([r[0] + s, r[1] + s, 16.0 * s, 16.0 * s], 0x35ffffff);
        }
        if let Some(key) = b["icon"].as_str()
            && let Some(icon) = self.icon(host, key)
        {
            draw.item_stack(&icon, [r[0] + s, r[1] + s], 16.0 * s);
        }
        if selected {
            for edge in [
                [r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, 1.0],
                [r[0] - 1.0, r[1] + r[3], r[2] + 2.0, 1.0],
                [r[0] - 1.0, r[1] - 1.0, 1.0, r[3] + 2.0],
                [r[0] + r[2], r[1] - 1.0, 1.0, r[3] + 2.0],
            ] {
                draw.fill(edge, 0xff55ffff);
            }
        }
    }
}
fn visible(enabled: bool, screen_id: &str, title: Option<&str>) -> bool {
    enabled
        && screen_id == "inventory"
        && !title.is_some_and(|title| crate::clean_zone_text(title).trim() == "Spirit Leap")
}

pub fn render(
    host: &dyn ClientHost,
    draw: &mut dyn DrawContext,
    screen: &ScreenView<'_>,
    reserved: Option<Rect>,
    enabled: bool,
) {
    if !visible(enabled, screen.id, host.screen_title().as_deref()) {
        state().lock().unwrap().hover = None;
        return;
    }
    let mut t = state().lock().unwrap();
    t.init(host);
    if t.error.is_some() || !flag(&t.value, "enabled") {
        return;
    }
    let canvas = Canvas {
        rect: screen.rect,
        player: screen.menu.is_none(),
    };
    let placements = t.placements(canvas, reserved, false);
    let mut hovered = None;
    for (i, r) in placements {
        let hover = hit(r, screen.mouse);
        t.draw_button(host, draw, i, r, hover, false);
        if hover {
            hovered = Some(i);
        }
    }
    if let Some(i) = hovered {
        if t.hover.as_ref().is_none_or(|(index, _)| *index != i) {
            t.hover = Some((i, Instant::now()));
        }
        let delay = num(&t.value["details"], "tooltipDelay", 600.0).max(0.0) as u64;
        if t.hover
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(delay))
        {
            let b = &t.value["buttons"][i];
            let mut lines = vec![Text::literal(format!(
                "/{}",
                b["command"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .trim_start_matches('/')
            ))];
            if b["requiredKey"].as_i64().unwrap_or(-1) != -1 {
                lines.push(Text::literal("Hold the configured key to use"));
            }
            let _ = draw.gui_tooltip(&lines, screen.mouse);
        }
    } else {
        t.hover = None;
    }
}
pub fn click(
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    button: i32,
    pressed: bool,
    reserved: Option<Rect>,
    enabled: bool,
) -> bool {
    if button != 0 || !visible(enabled, screen.id, host.screen_title().as_deref()) {
        return false;
    }
    let mut t = state().lock().unwrap();
    t.init(host);
    if t.error.is_some() || !flag(&t.value, "enabled") {
        return false;
    }
    let down = t.value["settings"]["clickType"]
        .as_str()
        .unwrap_or("MOUSE_DOWN")
        == "MOUSE_DOWN";
    if down != pressed {
        return false;
    }
    let canvas = Canvas {
        rect: screen.rect,
        player: screen.menu.is_none(),
    };
    let Some((i, _)) = t
        .placements(canvas, reserved, false)
        .into_iter()
        .find(|(_, r)| hit(*r, screen.mouse))
    else {
        return false;
    };
    let b = &t.value["buttons"][i];
    let key = b["requiredKey"].as_i64().unwrap_or(-1) as i32;
    if key != -1 {
        let Some(name) = key_name(key) else {
            return false;
        };
        if !host.is_key_down(&name) {
            return false;
        }
    }
    // Unknown cursor state is not evidence that the cursor is empty.
    let empty = host
        .screen_menu()
        .is_some_and(|menu| matches!(menu.carried(host), Some(None)));
    if empty && let Some(level) = host.local_player().and_then(|p| p.level(host)) {
        let command = b["command"]
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_start_matches('/')
            .to_owned();
        if !command.is_empty() && !command.contains(['\n', '\r', '\0']) && command.len() <= 256 {
            t.pending = Some((level, Instant::now(), command));
        }
    }
    true
}
pub fn tick(host: &mut dyn ClientHost) {
    let pending = state().lock().unwrap().pending.take();
    if let Some((level, at, command)) = pending
        && at.elapsed() < Duration::from_millis(250)
        && host.local_player().and_then(|p| p.level(host)) == Some(level)
    {
        let _ = host.send_chat(&format!("/{command}"));
    }
}
fn key_name(code: i32) -> Option<String> {
    for name in [
        "left.shift",
        "right.shift",
        "left.control",
        "right.control",
        "left.alt",
        "right.alt",
    ] {
        let key = format!("key.keyboard.{name}");
        if crate::chat_copy::keyboard_code(&key) == Some(code) {
            return Some(key);
        }
    }
    if (65..=90).contains(&code) {
        return Some(format!(
            "key.keyboard.{}",
            (code as u8 as char).to_ascii_lowercase()
        ));
    }
    if (48..=57).contains(&code) {
        return Some(format!("key.keyboard.{}", code as u8 as char));
    }
    None
}
pub fn open_editor(host: &dyn ClientHost) {
    let mut t = state().lock().unwrap();
    t.init(host);
    t.field = None;
    t.drag = None;
    t.waiting_key = false;
}
pub fn editor_render(host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let mut t = state().lock().unwrap();
    t.init(host);
    t.hits.clear();
    let size = draw.size();
    draw.fill([0.0, 0.0, size[0], size[1]], 0xc011111b);
    let left = ((size[0] - 196.0 - 24.0 - 176.0) / 2.0).clamp(48.0, (size[0] - 224.0).max(48.0));
    let top = ((size[1] - 166.0) / 2.0).clamp(32.0, (size[1] - 198.0).max(32.0));
    let canvas = Canvas {
        rect: [left, top, 176.0, 166.0],
        player: true,
    };
    t.preview = Some(canvas);
    draw.fill(canvas.rect, 0xffc6c6c6);
    for row in 0..3 {
        for column in 0..9 {
            draw.fill(
                [
                    left + 7.0 + column as f32 * 18.0,
                    top + 83.0 + row as f32 * 18.0,
                    18.0,
                    18.0,
                ],
                0xff373737,
            );
        }
    }
    let placements = t.placements(canvas, None, true);
    for (i, r) in &placements {
        let selected = t.selected == Some(*i);
        t.draw_button(host, draw, *i, *r, hit(*r, mouse), selected);
        t.hits.push((*r, Action::Select(*i)));
    }
    let right = placements
        .iter()
        .map(|(_, r)| r[0] + r[2])
        .fold(left + 176.0, f32::max)
        + 2.0;
    let x = if right + 196.0 <= size[0] - 8.0 {
        right
    } else {
        (left - 204.0).max(8.0)
    };
    let y = 8.0;
    draw.fill([x, y, 196.0, 318.0], 0xf0181c24);
    draw.text("Inventory Buttons", [x + 8.0, y + 8.0], 0xffffffff, true);
    let control =
        |t: &mut State, draw: &mut dyn DrawContext, label: &str, rect: Rect, action: Action| {
            draw.fill(
                rect,
                if hit(rect, mouse) {
                    0xff465169
                } else {
                    0xff2a3040
                },
            );
            draw.text(label, [rect[0] + 4.0, rect[1] + 5.0], 0xffffffff, true);
            t.hits.push((rect, action));
        };
    control(
        &mut t,
        draw,
        "+ New",
        [x + 8.0, y + 24.0, 56.0, 20.0],
        Action::Add,
    );
    control(
        &mut t,
        draw,
        "Copy",
        [x + 68.0, y + 24.0, 56.0, 20.0],
        Action::Duplicate,
    );
    control(
        &mut t,
        draw,
        "Delete",
        [x + 128.0, y + 24.0, 60.0, 20.0],
        Action::Delete,
    );
    if let Some(i) = t
        .selected
        .filter(|i| *i < t.value["buttons"].as_array().map_or(0, Vec::len))
    {
        let b = t.value["buttons"][i].clone();
        for (row, key, title) in [
            (0, "command", "Command"),
            (1, "icon", "Icon ID"),
            (2, "scale", "Scale"),
        ] {
            let yy = y + 52.0 + row as f32 * 38.0;
            draw.text(title, [x + 8.0, yy], 0xffaaaaaa, false);
            let r = [x + 8.0, yy + 11.0, 180.0, 18.0];
            draw.fill(
                r,
                if t.field == Some(key) {
                    0xff343454
                } else {
                    0xff101018
                },
            );
            let value = if t.field == Some(key) {
                t.edit_text.clone()
            } else if key == "scale" {
                format!("{:.2}", scale(&b))
            } else {
                b[key].as_str().unwrap_or("").to_owned()
            };
            draw.text(&value, [r[0] + 3.0, r[1] + 5.0], 0xffeeeeee, false);
            t.hits.push((r, Action::Field(key)));
        }
        for (row, key, label) in [
            (0, "playerInvOnly", "Player inventory only"),
            (1, "anchorRight", "Anchor right"),
            (2, "anchorBottom", "Anchor bottom"),
        ] {
            let label = format!("{} {label}", if flag(&b, key) { "[x]" } else { "[ ]" });
            control(
                &mut t,
                draw,
                &label,
                [x + 8.0, y + 170.0 + row as f32 * 22.0, 180.0, 20.0],
                Action::Toggle(key),
            );
        }
        control(
            &mut t,
            draw,
            &format!("Required key: {}", b["requiredKey"].as_i64().unwrap_or(-1)),
            [x + 8.0, y + 238.0, 180.0, 20.0],
            Action::Bind,
        );
        for n in 0..7 {
            control(
                &mut t,
                draw,
                &n.to_string(),
                [x + 8.0 + n as f32 * 26.0, y + 262.0, 22.0, 18.0],
                Action::Style(n),
            );
        }
    } else {
        draw.text(
            "Select a button or create one.",
            [x + 8.0, y + 58.0],
            0xffaaaaaa,
            false,
        );
    }
    control(
        &mut t,
        draw,
        "Done",
        [x + 8.0, y + 286.0, 180.0, 22.0],
        Action::Done,
    );
    if let Some(error) = &t.error {
        draw.text(error, [8.0, size[1] - 12.0], 0xffff5555, true);
    }
}
pub fn editor_click(host: &dyn ClientHost, mouse: [f32; 2], button: i32) -> bool {
    if button != 0 {
        return false;
    }
    let mut t = state().lock().unwrap();
    if t.dirty {
        t.save(host);
    }
    let action = t
        .hits
        .iter()
        .rev()
        .find(|(r, _)| hit(*r, mouse))
        .map(|(_, a)| a.clone());
    t.field = None;
    t.waiting_key = false;
    match action {
        Some(Action::Select(i)) => {
            t.selected = Some(i);
            if let Some(canvas) = t.preview {
                let r = canvas.bounds(&t.value["buttons"][i]);
                t.drag = Some([mouse[0] - r[0], mouse[1] - r[1]]);
            }
        }
        Some(Action::Add) => {
            let Some(buttons) = t.value["buttons"].as_array_mut() else {
                return false;
            };
            if buttons.len() >= 256 {
                return false;
            }
            let canvas = Canvas {
                rect: [0.0, 0.0, 176.0, 166.0],
                player: true,
            };
            let mut x = 198.0;
            while buttons
                .iter()
                .any(|b| intersects(canvas.bounds(b), [x, -19.0, 18.0, 18.0]))
            {
                x += 20.0;
            }
            buttons.push(json!({"x":x as i32,"y":-19,"icon":null,"playerInvOnly":false,"anchorRight":false,
                "anchorBottom":false,"backgroundIndex":0,"command":"","requiredKey":-1,"scale":1.0,"isUserCreated":true}));
            let selected = buttons.len() - 1;
            t.selected = Some(selected);
            t.save(host);
        }
        Some(Action::Duplicate) => {
            if let Some(i) = t.selected {
                let mut copy = t.value["buttons"][i].clone();
                copy["x"] = json!((num(&copy, "x", 0.0) as i32).saturating_add(20));
                copy["isUserCreated"] = json!(true);
                if let Some(buttons) = t.value["buttons"].as_array_mut()
                    && buttons.len() < 256
                {
                    buttons.push(copy);
                    let selected = buttons.len() - 1;
                    t.selected = Some(selected);
                    t.save(host);
                }
            }
        }
        Some(Action::Delete) => {
            if let Some(i) = t.selected {
                if let Some(buttons) = t.value["buttons"].as_array_mut()
                    && i < buttons.len()
                {
                    if flag(&buttons[i], "isUserCreated") {
                        buttons.remove(i);
                    } else {
                        buttons[i]["command"] = json!("");
                        buttons[i]["icon"] = Value::Null;
                    }
                    t.selected = None;
                    t.save(host);
                }
            }
        }
        Some(Action::Field(key)) => {
            if let Some(i) = t.selected {
                t.edit_text = if key == "scale" {
                    scale(&t.value["buttons"][i]).to_string()
                } else {
                    t.value["buttons"][i][key].as_str().unwrap_or("").to_owned()
                };
                t.field = Some(key);
                t.select_all = true;
            }
        }
        Some(Action::Toggle(key)) => {
            if let Some(i) = t.selected {
                t.value["buttons"][i][key] = json!(!flag(&t.value["buttons"][i], key));
                t.save(host);
            }
        }
        Some(Action::Style(n)) => {
            if let Some(i) = t.selected {
                t.value["buttons"][i]["backgroundIndex"] = json!(n);
                t.save(host);
            }
        }
        Some(Action::Bind) => t.waiting_key = true,
        Some(Action::Done) => {
            t.save(host);
            return true;
        }
        _ => {}
    }
    false
}
pub fn editor_drag(mouse: [f32; 2]) {
    let mut t = state().lock().unwrap();
    if let (Some(i), Some(offset), Some(canvas)) = (t.selected, t.drag, t.preview) {
        canvas.move_to(
            &mut t.value["buttons"][i],
            [mouse[0] - offset[0], mouse[1] - offset[1]],
        );
    }
}
pub fn editor_release(host: &dyn ClientHost) {
    let mut t = state().lock().unwrap();
    if t.drag.take().is_some() || t.dirty {
        t.save(host);
    }
}
pub fn editor_scroll(host: &dyn ClientHost, mouse: [f32; 2], amount: f64) {
    let mut t = state().lock().unwrap();
    let Some((_, Action::Select(i))) = t
        .hits
        .iter()
        .rev()
        .find(|(r, a)| hit(*r, mouse) && matches!(a, Action::Select(_)))
        .cloned()
    else {
        return;
    };
    t.value["buttons"][i]["scale"] = json!(
        (scale(&t.value["buttons"][i]) + if amount > 0.0 { 0.1 } else { -0.1 }).clamp(0.5, 3.0)
    );
    t.save(host);
}
pub fn editor_key(host: &dyn ClientHost, key: &str, modifiers: u32) -> bool {
    let mut t = state().lock().unwrap();
    if t.waiting_key {
        if let Some(i) = t.selected {
            let code = if matches!(key, "key.keyboard.escape" | "key.keyboard.backspace") {
                -1
            } else {
                crate::chat_copy::keyboard_code(key).unwrap_or(-1)
            };
            t.value["buttons"][i]["requiredKey"] = json!(code);
            t.waiting_key = false;
            t.save(host);
        }
        return false;
    }
    if key == "key.keyboard.escape" {
        t.save(host);
        t.field = None;
        t.drag = None;
        return true;
    }
    if key == "key.keyboard.a" && modifiers & 2 != 0 {
        t.select_all = true;
        return false;
    }
    if key == "key.keyboard.enter" || key == "key.keyboard.tab" {
        t.save(host);
        t.field = None;
        return false;
    }
    if key == "key.keyboard.backspace" {
        if let (Some(i), Some(field)) = (t.selected, t.field) {
            if t.select_all {
                t.edit_text.clear();
                t.select_all = false;
            } else {
                t.edit_text.pop();
            }
            if field != "scale" {
                t.value["buttons"][i][field] = json!(t.edit_text);
                t.dirty = true;
            }
        }
    }
    false
}
pub fn editor_char(_host: &dyn ClientHost, c: char) {
    let mut t = state().lock().unwrap();
    let (Some(i), Some(field)) = (t.selected, t.field) else {
        return;
    };
    if c.is_control() {
        return;
    }
    let mut text = if t.select_all {
        String::new()
    } else {
        t.edit_text.clone()
    };
    t.select_all = false;
    if text.len() >= 256 {
        return;
    }
    text.push(c);
    t.edit_text = text.clone();
    if field == "scale" {
        if let Ok(s) = text.parse::<f32>()
            && s.is_finite()
        {
            t.value["buttons"][i][field] = json!(s.clamp(0.5, 3.0));
        }
    } else {
        t.value["buttons"][i][field] = json!(text);
    }
    t.icons.clear();
    t.dirty = true;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leap_hides_buttons_without_hiding_other_inventory_screens() {
        assert!(!visible(true, "inventory", Some("Spirit Leap")));
        assert!(!visible(true, "inventory", Some("§5Spirit §rLeap")));
        assert!(visible(true, "inventory", None));
        assert!(visible(true, "inventory", Some("SkyBlock Menu")));
        assert!(!visible(false, "inventory", None));
        assert!(!visible(true, "pause", None));
    }

    #[test]
    fn imported_anchors_and_scaled_growth_follow_skysoft_canvas() {
        let player = Canvas {
            rect: [100.0, 50.0, 176.0, 166.0],
            player: true,
        };
        let chest = Canvas {
            rect: [100.0, 20.0, 176.0, 222.0],
            player: false,
        };
        let b = json!({"x":4,"y":-19,"scale":1.0});
        assert_eq!(player.bounds(&b), [104.0, 31.0, 18.0, 18.0]);
        assert_eq!(chest.bounds(&b), [104.0, 1.0, 18.0, 18.0]);
        let mut b = json!({"x":25,"y":2,"anchorBottom":true,"scale":1.0});
        assert_eq!(chest.bounds(&b), [125.0, 244.0, 18.0, 18.0]);
        chest.move_to(&mut b, [140.0, 250.0]);
        assert_eq!(chest.bounds(&b), [140.0, 250.0, 18.0, 18.0]);
        let b = json!({"x":-20,"y":-20,"scale":2.0});
        assert_eq!(player.bounds(&b), [62.0, 12.0, 36.0, 36.0]);
    }
}
