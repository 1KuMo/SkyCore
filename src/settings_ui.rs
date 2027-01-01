// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of Stella 1.0.7 ConfigUI, Panel, Subcategory, ToggleUI and HUDEditor.
//! Structure and interaction are source-derived, not the old sidebar mock-up.
use super::settings_paint::{
    self as paint, CRUST, MANTLE, OVERLAY, PURPLE, Paint, Rect, SUBTEXT, TEXT,
};
use super::settings_schema::{self, Kind};
use mod_api::{ClientHost, ConfigFileError, ConfigPath, DrawContext};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Instant;

const FILE: &str = "skyblock_core/config.json";
const WIDTH: f32 = 240.0;
const ROW: f32 = 50.0;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Panel(usize),
    PanelBody,
    Group(usize, usize),
    Item(usize, usize, usize),
    Number(usize, usize, usize),
    Search,
    Editor,
    Hud(usize),
}
#[derive(Clone)]
struct Hit {
    rect: Rect,
    clip: Rect,
    target: Target,
}
struct Drag {
    target: Target,
    offset: [f32; 2],
    slider: Option<(Rect, f32, f32, f32)>,
}
#[derive(Clone, Copy)]
struct HudSpec {
    label: &'static str,
    section: &'static str,
    x: &'static str,
    y: &'static str,
    scale: &'static str,
    size: [f32; 2],
    fallback: [f32; 3],
    gate: &'static str,
}
const HUDS: &[HudSpec] = &[
    HudSpec {
        label: "Dungeon Score / Crypts",
        section: "dungeon_hud",
        x: "x",
        y: "y",
        scale: "scale",
        size: [110.0, 24.0],
        fallback: [190.0, 8.0, 1.0],
        gate: "/dungeon_hud/enabled",
    },
    HudSpec {
        label: "Dungeon Map",
        section: "dungeon_map",
        x: "x",
        y: "y",
        scale: "scale",
        size: [128.0, 128.0],
        fallback: [2.0, 2.0, 1.4],
        gate: "/dungeon_map/enabled",
    },
    HudSpec {
        label: "Dungeon Splits",
        section: "dungeon_splits",
        x: "x",
        y: "y",
        scale: "scale",
        size: [180.0, 110.0],
        fallback: [200.0, 4.0, 1.0],
        gate: "/dungeon_features/run_timers",
    },
    HudSpec {
        label: "Blood Camp",
        section: "blood_camp",
        x: "hud_x",
        y: "hud_y",
        scale: "hud_scale",
        size: [100.0, 9.0],
        fallback: [256.0, 176.0, 2.0],
        gate: "/blood_camp/move_hud",
    },
    HudSpec {
        label: "M7 Dragons",
        section: "dungeon_features/m7_dragons",
        x: "hud_x",
        y: "hud_y",
        scale: "hud_scale",
        size: [120.0, 50.0],
        fallback: [10.0, 10.0, 2.0],
        gate: "/dungeon_features/m7_dragons/hud",
    },
    skysoft_spec("SkySoft Hotbar", "skysoft_layout/hotbar"),
    skysoft_spec("SkySoft Armor", "skysoft_layout/armor"),
    skysoft_spec("SkySoft Health", "skysoft_layout/health"),
    skysoft_spec("SkySoft Mana", "skysoft_layout/mana"),
    skysoft_spec("SkySoft Experience", "skysoft_layout/experience"),
    skysoft_spec("SkySoft Speed", "skysoft_layout/speed"),
    skysoft_spec("SkySoft Item Name", "skysoft_layout/selected_item"),
    skysoft_spec("SkySoft Pet", "skysoft_layout/pet"),
    skysoft_spec("SkySoft HP Text", "skysoft_layout/health_text"),
    skysoft_spec("SkySoft Server Info", "skysoft_layout/server_info"),
    skysoft_spec("SkySoft Local Clock", "skysoft_layout/local_clock"),
    HudSpec {
        label: "Odin Mask Timers",
        section: "mask_hud",
        x: "x",
        y: "y",
        scale: "scale",
        size: [60.0, 42.0],
        fallback: [671.0, 359.0, 2.3000026],
        gate: "/mask_hud/enabled",
    },
    HudSpec {
        scale: "",
        gate: "/party_helper/roster_hud",
        ..skysoft_spec("SkySoft Party Display", "skysoft_layout/party_display")
    },
    HudSpec {
        scale: "",
        gate: "/party_finder/helper_hud",
        ..skysoft_spec("Party Finder Helper", "skysoft_layout/party_finder_helper")
    },
    odin_timer_spec(0),
    odin_timer_spec(1),
    odin_timer_spec(2),
    odin_timer_spec(3),
    odin_timer_spec(4),
    odin_timer_spec(5),
    odin_timer_spec(6),
    odin_timer_spec(7),
    HudSpec {
        label: "Livid Invulnerability",
        section: "boss_overlays/livid_helper",
        x: "x",
        y: "y",
        scale: "scale",
        size: [72.0, 14.0],
        fallback: crate::livid_helper::POSITION,
        gate: "/boss_overlays/livid_helper/timer",
    },
    HudSpec {
        label: "Dungeon Run Tracker",
        section: "drt",
        x: "x",
        y: "y",
        scale: "scale",
        size: [120.0, 44.0],
        fallback: [10.0, 10.0, crate::drt::DEFAULT_HUD_SCALE],
        gate: "/drt/hud",
    },
];
const fn odin_timer_spec(index: usize) -> HudSpec {
    let timer = crate::odin_tick_timers::TIMERS[index];
    HudSpec {
        label: timer.label,
        section: timer.layout,
        x: "x",
        y: "y",
        scale: "scale",
        size: [116.0, 14.0],
        fallback: [12.0, 92.0, 1.0],
        gate: timer.toggle,
    }
}
const fn skysoft_spec(label: &'static str, section: &'static str) -> HudSpec {
    HudSpec {
        label,
        section,
        x: "x",
        y: "y",
        scale: "scale",
        size: [1.0, 1.0],
        fallback: [0.0, 0.0, 1.0],
        gate: "",
    }
}

pub(super) struct Screen {
    panels: Vec<settings_schema::Panel>,
    open: HashMap<(usize, usize), bool>,
    scroll: Vec<f32>,
    value: Value,
    loaded: bool,
    error: Option<String>,
    update: Option<Value>,
    hits: Vec<Hit>,
    drag: Option<Drag>,
    search: String,
    normalized_search: String,
    search_index: HashMap<(&'static str, &'static str), String>,
    search_focus: bool,
    search_cursor: usize,
    select_all: bool,
    numeric: Option<(usize, usize, usize, String)>,
    editor: bool,
    editor_filter: Option<&'static str>,
    drt_move_return: bool,
    inventory_editor: bool,
    profile: Option<crate::profile_viewer::Viewer>,
    drt: Option<crate::drt_ui::View>,
    snapping: bool,
    guides: Vec<(bool, f32)>,
    size: [f32; 2],
    scale: f32,
    mouse: [f32; 2],
    opened: Instant,
    reveal: f32,
    last_frame: Instant,
    panel_scroll: f32,
    panel_order: Vec<usize>,
    panel_preview: Option<(usize, [f32; 2])>,
    deferred_close: bool,
}
impl Default for Screen {
    fn default() -> Self {
        let panels = settings_schema::panels();
        let search_index = settings_schema::search_index(&panels);
        let count = panels.len();
        Self {
            panels,
            open: HashMap::new(),
            scroll: vec![0.0; count],
            value: json!({}),
            loaded: false,
            error: None,
            update: None,
            hits: Vec::new(),
            drag: None,
            search: String::new(),
            normalized_search: String::new(),
            search_index,
            search_focus: false,
            search_cursor: 0,
            select_all: false,
            numeric: None,
            editor: false,
            editor_filter: None,
            drt_move_return: false,
            inventory_editor: false,
            profile: None,
            drt: None,
            snapping: false,
            guides: Vec::new(),
            size: [640.0, 360.0],
            scale: 1.0 / 3.0,
            mouse: [-1.0, -1.0],
            opened: Instant::now(),
            reveal: 0.0,
            last_frame: Instant::now(),
            panel_scroll: 0.0,
            panel_order: (0..count).collect(),
            panel_preview: None,
            deferred_close: false,
        }
    }
}

fn merge(base: &mut Value, overlay: Value) {
    if let (Some(a), Some(b)) = (base.as_object_mut(), overlay.as_object()) {
        for (k, v) in b {
            merge(a.entry(k).or_insert(Value::Null), v.clone());
        }
    } else {
        *base = overlay;
    }
}
fn load(host: &dyn ClientHost) -> Result<Value, String> {
    let mut defaults: Value =
        serde_json::from_str(include_str!("../data/skyblock_core/config.json")).unwrap();
    defaults["skysoft_information"] = crate::skysoft_server_info::Settings::defaults_json(
        crate::skysoft_hud::load_information_config(host),
    );
    defaults["chat_tools"] = crate::skysoft_hud::chat_tool_defaults();
    let mut hud = crate::skysoft_hud::layout_toggle_defaults();
    if let Some(layout) = defaults.get("skysoft_layout") {
        merge(&mut hud, layout.clone());
    }
    defaults["skysoft_layout"] = hud;
    let path = ConfigPath::new(FILE).map_err(|e| e.to_string())?;
    match host.data_files().read(&path) {
        Ok(bytes) => {
            let value: Value = serde_json::from_slice(&bytes)
                .map_err(|e| format!("Invalid settings JSON: {e}"))?;
            if !value.is_object() {
                return Err("Settings root is not an object".into());
            }
            merge(&mut defaults, value);
        }
        Err(ConfigFileError::NotFound) => {}
        Err(error) => return Err(format!("Cannot read settings: {error}")),
    }
    Ok(defaults)
}
fn set(value: &mut Value, path: &str, next: Value) -> Result<(), String> {
    let mut cursor = value;
    let parts: Vec<_> = path.trim_start_matches('/').split('/').collect();
    for (i, key) in parts.iter().enumerate() {
        let map = cursor
            .as_object_mut()
            .ok_or_else(|| format!("Settings section for {path} is not an object"))?;
        if i == parts.len() - 1 {
            map.insert((*key).into(), next);
            return Ok(());
        }
        cursor = map.entry((*key).to_owned()).or_insert_with(|| json!({}));
    }
    Err("Empty settings path".into())
}
fn number(value: &Value, path: &str, fallback: f32) -> f32 {
    value
        .pointer(path)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map_or(fallback, |n| n as f32)
}
fn numeric_value(value: f32, step: f32) -> Value {
    // Integer consumers (notably normal_term_size) use as_u64(), not as_f64().
    if step >= 1.0 && step.fract() == 0.0 {
        json!(value.round() as i64)
    } else {
        json!(value)
    }
}

impl Screen {
    pub(super) fn reset(&mut self) {
        // Keep category expansion/scroll across opens, like Stella's retained ConfigUI.
        self.loaded = false;
        self.error = None;
        self.drag = None;
        self.panel_preview = None;
        self.editor = false;
        self.editor_filter = None;
        self.drt_move_return = false;
        self.inventory_editor = false;
        self.profile = None;
        self.drt = None;
        self.search.clear();
        self.normalized_search.clear();
        self.search_cursor = 0;
        self.search_focus = false;
        self.hits.clear();
        self.reveal = 0.0;
        self.numeric = None;
        self.select_all = false;
        self.opened = Instant::now();
        self.last_frame = self.opened;
        self.deferred_close = false;
        paint::clear();
    }
    fn init(&mut self, host: &dyn ClientHost) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        match load(host) {
            Ok(v) => self.value = v,
            Err(e) => self.error = Some(e),
        }
    }
    fn commit(&mut self, host: &dyn ClientHost, changes: &[(String, Value)]) {
        // Rebase just these fields over the latest file; preserve unknown fields
        // and never replace a malformed/unreadable file with defaults.
        let result = (|| {
            let mut value = load(host)?;
            for (path, next) in changes {
                set(&mut value, path, next.clone())?;
            }
            let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
            let path = ConfigPath::new(FILE).map_err(|e| e.to_string())?;
            host.data_files()
                .write(&path, &bytes)
                .map_err(|e| format!("Cannot save settings: {e}"))?;
            Ok::<_, String>(value)
        })();
        match result {
            Ok(value) => {
                self.value = value.clone();
                self.update = Some(value);
                self.error = None;
            }
            Err(error) => {
                self.error = Some(error);
                // Roll back a drag preview if persistence failed.
                if let Ok(value) = load(host) {
                    self.value = value.clone();
                    self.update = Some(value);
                }
            }
        }
    }
    pub(super) fn take_update(&mut self) -> Option<Value> {
        self.update.take()
    }
    pub(super) fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.deferred_close)
    }
    pub(super) fn open_profile(&mut self, profile: crate::profile_viewer::Viewer) {
        self.reset();
        self.profile = Some(profile);
    }

    pub(super) fn open_drt(&mut self, page: crate::drt_ui::Page) {
        self.reset();
        self.drt = Some(crate::drt_ui::View::new(page));
    }

    pub(super) fn close(&mut self, host: &dyn ClientHost) {
        self.profile = None;
        self.drt = None;
        self.finish_numeric(host);
        self.mouse_released(host);
        paint::clear();
        self.hits.clear();
    }
    fn finish_numeric(&mut self, host: &dyn ClientHost) {
        if let Some((p, g, i, text)) = self.numeric.take() {
            let item = self.item(p, g, i);
            if let Kind::Number { min, max, step } = item.kind
                && let Ok(value) = text.parse::<f32>()
                && value.is_finite()
            {
                let path = item.path;
                let value = ((value / step).round() * step).clamp(min, max);
                self.commit(host, &[(path.into(), numeric_value(value, step))]);
            }
        }
    }
    fn boolean(&self, path: &str) -> bool {
        if path.is_empty() {
            return true;
        }
        self.value
            .pointer(path)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
    fn toggle_on(&self, path: &str, kind: Kind) -> bool {
        match kind {
            Kind::TextToggle { on, .. } => {
                self.value.pointer(path).and_then(Value::as_str) == Some(on)
            }
            _ => self.boolean(path),
        }
    }
    fn sync_search(&mut self) {
        if self.normalized_search.is_empty() != self.search.is_empty() {
            self.panel_scroll = 0.0;
        }
        self.normalized_search = self.search.to_lowercase();
        self.scroll.fill(0.0);
    }
    fn matches(&self, label: &'static str, path: &'static str) -> bool {
        self.normalized_search.is_empty()
            || self
                .search_index
                .get(&(label, path))
                .is_some_and(|text| text.contains(&self.normalized_search))
    }
    fn item(&self, p: usize, g: usize, i: usize) -> &settings_schema::Item {
        &self.panels[p].groups[g].items[i]
    }
    fn panel_path(&self, panel: usize) -> String {
        format!("/settings_panel_positions/{}", self.panels[panel].label)
    }

    fn panel_visible(&self, panel: usize) -> bool {
        self.normalized_search.is_empty()
            || (0..self.panels[panel].groups.len()).any(|group| self.group_visible(panel, group))
    }

    fn panel_position(&self, panel: usize) -> [f32; 2] {
        let w = self.size[0] / self.scale;
        let h = self.size[1] / self.scale;
        let pos = if let Some((_, pos)) = self.panel_preview.filter(|(p, _)| *p == panel) {
            pos
        } else {
            let path = self.panel_path(panel);
            if self.value.pointer(&path).is_none() || !self.normalized_search.is_empty() {
                let column = (0..panel).filter(|&p| self.panel_visible(p)).count();
                return [20.0 + column as f32 * 260.0 - self.panel_scroll, 100.0];
            }
            [
                number(&self.value, &format!("{path}/x"), 20.0),
                number(&self.value, &format!("{path}/y"), 100.0),
            ]
        };
        [
            pos[0].clamp(0.0, (w - WIDTH).max(0.0)),
            pos[1].clamp(0.0, (h - 90.0).max(0.0)),
        ]
    }
    fn hit(&mut self, rect: Rect, clip: Rect, target: Target) {
        self.hits.push(Hit { rect, clip, target });
    }
    fn hovered(&self, mouse: [f32; 2]) -> Option<Target> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(mouse) && h.clip.contains(mouse))
            .map(|h| h.target)
    }
    pub(super) fn mouse_pressed(
        &mut self,
        host: &dyn ClientHost,
        mouse: [f32; 2],
        button: i32,
    ) -> bool {
        if let Some(drt) = &mut self.drt {
            match drt.click(mouse, button) {
                crate::drt_ui::Action::Close => {
                    self.drt = None;
                    self.deferred_close = true;
                }
                crate::drt_ui::Action::Toggle(path) => {
                    self.commit(host, &[(path.to_owned(), Value::Bool(!self.boolean(path)))]);
                }
                crate::drt_ui::Action::Scale(step) => self.scale_drt(host, step),
                crate::drt_ui::Action::Preset(preset) => {
                    self.commit(
                        host,
                        &[("/drt/preset".to_owned(), json!(preset.display().0))],
                    );
                }
                crate::drt_ui::Action::ResetPosition => {
                    self.commit(
                        host,
                        &[
                            ("/drt/x".to_owned(), json!(10)),
                            ("/drt/y".to_owned(), json!(10)),
                            ("/drt/scale".to_owned(), json!(1.0)),
                        ],
                    );
                }
                crate::drt_ui::Action::Clear(floor) => {
                    drt.action_error = crate::drt::clear(host, floor).err();
                }
                crate::drt_ui::Action::Copy(text) => {
                    if !host.set_clipboard_text(&text) {
                        drt.action_error = Some("DRT could not access the clipboard".to_owned());
                    }
                }
                crate::drt_ui::Action::Move => {
                    self.drt = None;
                    self.editor = true;
                    self.editor_filter = Some("drt");
                    self.drt_move_return = true;
                    self.hits.clear();
                }
                crate::drt_ui::Action::None => {}
            }
            return true;
        }
        if let Some(profile) = &mut self.profile {
            profile.click(mouse, button);
            return true;
        }
        self.init(host);
        if self.inventory_editor {
            if crate::inventory_buttons::editor_click(host, mouse, button) {
                self.inventory_editor = false;
            }
            return true;
        }
        self.mouse = mouse;
        let units = if self.editor {
            mouse
        } else {
            [mouse[0] / self.scale, mouse[1] / self.scale]
        };
        let target = self.hovered(units);
        if !matches!(target, Some(Target::Number(..))) {
            self.finish_numeric(host);
        }
        self.select_all = false;
        self.search_focus = target == Some(Target::Search);
        match target {
            Some(Target::Panel(p)) if button == 0 => {
                let [x, y] = self.panel_position(p);
                self.panel_order.retain(|&panel| panel != p);
                self.panel_order.push(p);
                self.drag = Some(Drag {
                    target: Target::Panel(p),
                    offset: [units[0] - x, units[1] - y],
                    slider: None,
                });
            }
            Some(Target::Search) => {
                self.search_cursor = self.search.len();
            }
            Some(Target::Number(p, g, i)) if button == 0 => {
                self.finish_numeric(host);
                let text = format!("{:.2}", number(&self.value, self.item(p, g, i).path, 0.0));
                self.numeric = Some((p, g, i, text));
                self.select_all = true;
            }
            Some(Target::Editor) => {
                self.editor = true;
                self.editor_filter = None;
                self.drag = None;
                self.hits.clear();
            }
            Some(Target::Group(p, g)) => {
                let group = &self.panels[p].groups[g];
                if button == 1 || group.main.is_none() {
                    if !group.items.is_empty() {
                        *self.open.entry((p, g)).or_default() ^= true;
                    }
                } else if button == 0
                    && let Some(path) = group.main
                {
                    self.commit(host, &[(path.into(), Value::Bool(!self.boolean(path)))]);
                }
            }
            Some(Target::Item(p, g, i)) if button == 0 => {
                let item = self.item(p, g, i);
                match item.kind {
                    Kind::DrtPage(page) => {
                        self.drt = Some(crate::drt_ui::View::new(page));
                        self.hits.clear();
                    }
                    Kind::InventoryButtonsEditor => {
                        crate::inventory_buttons::open_editor(host);
                        self.inventory_editor = true;
                        self.hits.clear();
                    }
                    Kind::HudEditor(key) => {
                        self.editor = true;
                        self.editor_filter = Some(key);
                        self.drag = None;
                        self.hits.clear();
                    }
                    kind @ (Kind::Toggle | Kind::TextToggle { .. }) => {
                        let path = item.path;
                        let enable = !self.toggle_on(path, kind);
                        let value = match kind {
                            Kind::TextToggle { on, off } => {
                                Value::from(if enable { on } else { off })
                            }
                            _ => Value::Bool(enable),
                        };
                        self.commit(host, &[(path.into(), value)]);
                    }
                    Kind::Number { min, max, step } => {
                        let rect = self
                            .hits
                            .iter()
                            .find(|h| h.target == Target::Item(p, g, i))
                            .unwrap()
                            .rect;
                        // SliderUI input hit area is wider than the track itself.
                        let track = Rect(rect.0 + 4.0, rect.1 + 14.0, rect.2 - 8.0, 4.0);
                        self.drag = Some(Drag {
                            target: Target::Item(p, g, i),
                            offset: [0.0, 0.0],
                            slider: Some((track, min, max, step)),
                        });
                        self.mouse_dragged(mouse);
                    }
                }
            }
            Some(Target::Hud(i)) if button == 0 => {
                let r = self
                    .hits
                    .iter()
                    .find(|hit| hit.target == Target::Hud(i))
                    .map(|hit| hit.rect)
                    .unwrap_or_else(|| self.hud_rect(i));
                self.drag = Some(Drag {
                    target: Target::Hud(i),
                    offset: if HUDS[i].section == "drt" && self.editor_filter == Some("drt") {
                        [mouse[0] - (r.0 + 3.0), mouse[1] - (r.1 + 2.0)]
                    } else {
                        [mouse[0] - r.0, mouse[1] - r.1]
                    },
                    slider: None,
                });
            }
            _ => {}
        }
        true
    }
    fn hud_rect(&self, i: usize) -> Rect {
        let h = HUDS[i];
        if h.section == "drt" {
            let settings = crate::drt::Settings::load(&self.value["drt"]);
            let [x, y, scale] = crate::drt::hud_position(self.size, settings.pos);
            return Rect(x, y, h.size[0] * scale, h.size[1] * scale);
        }
        if h.section == "mask_hud" {
            let [x, y, w, height] = crate::mask_hud::rect(
                &crate::mask_hud::Settings::load(&self.value["mask_hud"]),
                self.size,
            );
            return Rect(x, y, w, height);
        }
        if let Some(key) = h.section.strip_prefix("skysoft_layout/") {
            let [x, y, w, height] = crate::skysoft_layout::editor_rect(key, &self.value, self.size);
            return Rect(x, y, w, height);
        }
        if let Some(timer) = crate::odin_tick_timers::TIMERS
            .iter()
            .find(|timer| timer.layout == h.section)
        {
            let [x, y, scale] = timer.position(&self.value["boss_overlays"]["odin_tick_timers"]);
            return Rect(x, y, h.size[0] * scale, h.size[1] * scale);
        }
        let x = number(
            &self.value,
            &format!("/{}/{}", h.section, h.x),
            h.fallback[0],
        );
        let y = number(
            &self.value,
            &format!("/{}/{}", h.section, h.y),
            h.fallback[1],
        );
        let s = number(
            &self.value,
            &format!("/{}/{}", h.section, h.scale),
            h.fallback[2],
        );
        Rect(x, y, h.size[0] * s, h.size[1] * s)
    }
    pub(super) fn mouse_dragged(&mut self, mouse: [f32; 2]) -> bool {
        if let Some(profile) = &mut self.profile {
            profile.mouse_dragged(mouse);
            return true;
        }
        if self.inventory_editor {
            crate::inventory_buttons::editor_drag(mouse);
            return true;
        }
        self.mouse = mouse;
        let Some(drag) = &self.drag else {
            return false;
        };
        let target = drag.target;
        let offset = drag.offset;
        let slider = drag.slider;
        match target {
            Target::Panel(p) => {
                self.panel_preview = Some((
                    p,
                    [
                        mouse[0] / self.scale - offset[0],
                        mouse[1] / self.scale - offset[1],
                    ],
                ));
            }
            Target::Hud(i) => {
                let h = HUDS[i];
                let r = self.hud_rect(i);
                let mut pos = [mouse[0] - offset[0], mouse[1] - offset[1]];
                self.guides.clear();
                if self.snapping {
                    let mut targets = vec![
                        (true, 0.0, 0.0),
                        (true, self.size[0] - r.2, self.size[0]),
                        (true, self.size[0] / 2.0 - r.2 / 2.0, self.size[0] / 2.0),
                        (false, 0.0, 0.0),
                        (false, self.size[1] - r.3, self.size[1]),
                        (false, self.size[1] / 2.0 - r.3 / 2.0, self.size[1] / 2.0),
                    ];
                    for j in 0..HUDS.len() {
                        if j == i || !self.boolean(HUDS[j].gate) {
                            continue;
                        }
                        let b = self.hud_rect(j);
                        targets.extend([
                            (true, b.0 + b.2, b.0 + b.2),
                            (true, b.0 - r.2, b.0),
                            (true, b.0 + b.2 / 2.0 - r.2 / 2.0, b.0 + b.2 / 2.0),
                            (false, b.1 + b.3, b.1 + b.3),
                            (false, b.1 - r.3, b.1),
                            (false, b.1 + b.3 / 2.0 - r.3 / 2.0, b.1 + b.3 / 2.0),
                        ]);
                    }
                    for (horizontal, target, guide) in targets {
                        let axis = if horizontal { 0 } else { 1 };
                        if (pos[axis] - target).abs() < 2.0 {
                            pos[axis] = target;
                            self.guides.push((horizontal, guide));
                        }
                    }
                }
                // Keep the entire element reachable after dragging/resizing.
                pos[0] = pos[0].clamp(0.0, (self.size[0] - r.2).max(0.0));
                pos[1] = pos[1].clamp(0.0, (self.size[1] - r.3).max(0.0));
                let _ = set(
                    &mut self.value,
                    &format!("/{}/{}", h.section, h.x),
                    json!(pos[0]),
                );
                let _ = set(
                    &mut self.value,
                    &format!("/{}/{}", h.section, h.y),
                    json!(pos[1]),
                );
                self.update = Some(self.value.clone());
            }
            Target::Item(p, g, i) => {
                if let Some((r, min, max, step)) = slider {
                    let x = mouse[0] / self.scale;
                    let value = ((min + (x - r.0).clamp(0.0, r.2) / r.2 * (max - min)) / step)
                        .round()
                        * step;
                    let path = self.item(p, g, i).path;
                    let _ = set(
                        &mut self.value,
                        path,
                        numeric_value(value.clamp(min, max), step),
                    );
                    self.update = Some(self.value.clone());
                }
            }
            _ => {}
        }
        true
    }
    pub(super) fn mouse_released(&mut self, host: &dyn ClientHost) {
        if let Some(profile) = &mut self.profile {
            profile.mouse_released();
            return;
        }
        if self.inventory_editor {
            crate::inventory_buttons::editor_release(host);
            return;
        }
        let Some(drag) = self.drag.take() else {
            return;
        };
        let changes = match drag.target {
            Target::Panel(p) => {
                let [x, y] = self.panel_position(p);
                self.panel_preview
                    .take()
                    .map(|_| vec![(self.panel_path(p), json!({ "x": x, "y": y }))])
                    .unwrap_or_default()
            }
            Target::Hud(i) => {
                let h = HUDS[i];
                [h.x, h.y]
                    .into_iter()
                    .map(|key| {
                        let path = format!("/{}/{}", h.section, key);
                        let next = self.value.pointer(&path).cloned().unwrap_or(Value::Null);
                        (path, next)
                    })
                    .collect()
            }
            Target::Item(p, g, i) => {
                let path = self.item(p, g, i).path;
                vec![(
                    path.into(),
                    self.value.pointer(path).cloned().unwrap_or(Value::Null),
                )]
            }
            _ => Vec::new(),
        };
        if !changes.is_empty() {
            self.commit(host, &changes);
        }
        self.guides.clear();
    }
    fn scale_drt(&mut self, host: &dyn ClientHost, step: f32) {
        let current = crate::drt::Settings::load(&self.value["drt"]).pos[2];
        let next = (((current + step) * 100.0).round() / 100.0)
            .clamp(crate::drt::HUD_SCALE[0], crate::drt::HUD_SCALE[1]);
        self.commit(host, &[("/drt/scale".to_owned(), json!(next))]);
    }

    pub(super) fn scroll(
        &mut self,
        host: &dyn ClientHost,
        mouse: [f32; 2],
        amount: f64,
        horizontal: f64,
    ) {
        if let Some(drt) = &mut self.drt {
            drt.scroll(mouse, amount);
            return;
        }
        if let Some(profile) = &mut self.profile {
            profile.scroll(mouse, amount);
            return;
        }
        if self.inventory_editor {
            crate::inventory_buttons::editor_scroll(host, mouse, amount);
            return;
        }
        if self.editor {
            if amount == 0.0 {
                return;
            }
            if self.editor_filter == Some("drt") {
                self.scale_drt(host, if amount > 0.0 { 0.1 } else { -0.1 });
                return;
            }
            if let Some(Target::Hud(i)) = self.hovered(mouse) {
                let h = HUDS[i];
                if h.section == "drt" {
                    self.scale_drt(host, if amount > 0.0 { 0.1 } else { -0.1 });
                    return;
                }
                if h.scale.is_empty() {
                    return;
                }
                let path = format!("/{}/{}", h.section, h.scale);
                let current_scale = self.hud_rect(i).2 / h.size[0];
                let default_scale = if h.section.starts_with("boss_overlays/odin_tick_timers/") {
                    current_scale
                } else {
                    h.fallback[2]
                };
                let s = (number(&self.value, &path, default_scale)
                    + if amount > 0.0 { 0.1 } else { -0.1 })
                .clamp(0.2, 5.0);
                self.commit(host, &[(path, json!(s))]);
            }
            return;
        }
        let mouse = [mouse[0] / self.scale, mouse[1] / self.scale];
        let horizontal = if horizontal == 0.0
            && (host.is_key_down("key.keyboard.left.shift")
                || host.is_key_down("key.keyboard.right.shift"))
        {
            amount
        } else {
            horizontal
        };
        if horizontal != 0.0 {
            let count = (0..self.panels.len())
                .filter(|&panel| self.panel_visible(panel))
                .count();
            let max = (count as f32 * 260.0 + 20.0 - self.size[0] / self.scale).max(0.0);
            self.panel_scroll = (self.panel_scroll - horizontal as f32 * 30.0).clamp(0.0, max);
        } else {
            for &p in self.panel_order.iter().rev() {
                if !self.panel_visible(p) {
                    continue;
                }
                let [x, y] = self.panel_position(p);
                let body_y = y + 40.0;
                let body_h = self.panel_height(p) + self.scroll[p] + 10.0;
                if Rect(x, body_y, WIDTH, body_h.max(0.0)).contains(mouse) {
                    let max = self.panel_height(p).max(0.0);
                    self.scroll[p] = (self.scroll[p] + amount as f32 * 30.0).clamp(-max, 0.0);
                    break;
                }
            }
        }
    }
    pub(super) fn key(&mut self, host: &dyn ClientHost, key: &str, modifiers: u32) -> bool {
        if host
            .mod_key("skyblock_core", "settings")
            .is_some_and(|(bound, mods)| bound == key && mods.bits == modifiers)
        {
            self.finish_numeric(host);
            self.mouse_released(host);
            self.deferred_close = true;
            return true;
        }
        if let Some(drt) = &mut self.drt {
            if drt.key(key) {
                self.drt = None;
                self.deferred_close = true;
            }
            return true;
        }
        if self.inventory_editor {
            if crate::inventory_buttons::editor_key(host, key, modifiers) {
                self.inventory_editor = false;
            }
            return true;
        }
        if let Some(profile) = &mut self.profile {
            return profile.key(key);
        }
        if self.numeric.is_some() {
            match key {
                "key.keyboard.enter" | "key.keyboard.tab" => self.finish_numeric(host),
                "key.keyboard.escape" => {
                    self.numeric = None;
                }
                "key.keyboard.backspace" => {
                    if let Some((_, _, _, text)) = &mut self.numeric {
                        if self.select_all {
                            text.clear();
                            self.select_all = false;
                        } else {
                            text.pop();
                        }
                    }
                }
                "key.keyboard.a" if modifiers & 2 != 0 => self.select_all = true,
                _ => {}
            }
            return true;
        }
        if self.editor {
            if self.editor_filter == Some("drt") {
                match key {
                    "key.keyboard.equal" | "key.keyboard.keypad.add" => self.scale_drt(host, 0.1),
                    "key.keyboard.minus" | "key.keyboard.keypad.subtract" => {
                        self.scale_drt(host, -0.1)
                    }
                    "key.keyboard.0" | "key.keyboard.keypad.0" => {
                        self.commit(host, &[("/drt/scale".to_owned(), json!(1.0))])
                    }
                    "key.keyboard.escape" | "key.keyboard.enter" | "key.keyboard.keypad.enter" => {
                        self.mouse_released(host);
                        self.editor = false;
                        self.editor_filter = None;
                        self.hits.clear();
                        if std::mem::take(&mut self.drt_move_return) {
                            self.drt = Some(crate::drt_ui::View::new(crate::drt_ui::Page::Overlay));
                        }
                    }
                    _ => {}
                }
                return true;
            }
            if key == "key.keyboard.s" {
                self.snapping ^= true;
                self.guides.clear();
            }
            if key == "key.keyboard.escape" {
                self.mouse_released(host);
                self.editor = false;
                self.hits.clear();
            }
            return true;
        }
        if key == "key.keyboard.escape" {
            return false;
        }
        if self.search_focus {
            let before_len = self.search.len();
            match key {
                "key.keyboard.backspace" if self.select_all => {
                    self.search.clear();
                    self.search_cursor = 0;
                    self.select_all = false;
                }
                "key.keyboard.delete" if self.select_all => {
                    self.search.clear();
                    self.search_cursor = 0;
                    self.select_all = false;
                }
                "key.keyboard.backspace" => {
                    if self.search_cursor > 0 {
                        let prev = self.search[..self.search_cursor]
                            .char_indices()
                            .last()
                            .map_or(0, |(i, _)| i);
                        self.search.replace_range(prev..self.search_cursor, "");
                        self.search_cursor = prev;
                    }
                }
                "key.keyboard.delete" => {
                    if self.search_cursor < self.search.len() {
                        let n = self.search[self.search_cursor..]
                            .chars()
                            .next()
                            .unwrap()
                            .len_utf8();
                        self.search
                            .replace_range(self.search_cursor..self.search_cursor + n, "");
                    }
                }
                "key.keyboard.left" => {
                    self.search_cursor = self.search[..self.search_cursor]
                        .char_indices()
                        .last()
                        .map_or(0, |(i, _)| i);
                }
                "key.keyboard.right" => {
                    if self.search_cursor < self.search.len() {
                        self.search_cursor += self.search[self.search_cursor..]
                            .chars()
                            .next()
                            .unwrap()
                            .len_utf8();
                    }
                }
                "key.keyboard.home" => self.search_cursor = 0,
                "key.keyboard.end" => self.search_cursor = self.search.len(),
                "key.keyboard.a" if modifiers & 2 != 0 => self.select_all = true,
                "key.keyboard.v" if modifiers & 2 != 0 => {
                    if let Some(text) = host.clipboard_text() {
                        for c in text.chars() {
                            self.char_typed(host, c);
                        }
                    }
                }
                _ => {}
            }
            if self.search.len() != before_len {
                self.sync_search();
            }
        }
        true
    }
    pub(super) fn char_typed(&mut self, host: &dyn ClientHost, c: char) {
        if let Some(drt) = &mut self.drt {
            drt.char_typed(c);
            return;
        }
        if let Some(profile) = &mut self.profile {
            profile.char_typed(c);
            return;
        }
        if self.inventory_editor {
            crate::inventory_buttons::editor_char(host, c);
            return;
        }
        if let Some((_, _, _, text)) = &mut self.numeric {
            if text.len() < 20 && (c.is_ascii_digit() || c == '.' || c == '-') {
                if self.select_all {
                    text.clear();
                    self.select_all = false;
                }
                text.push(c);
            }
            return;
        }
        if self.search_focus
            && (self.select_all || self.search.chars().count() < 32)
            && (c.is_alphanumeric() || c.is_whitespace())
        {
            if self.select_all {
                self.search.clear();
                self.search_cursor = 0;
                self.select_all = false;
            }
            self.search.insert(self.search_cursor, c);
            self.search_cursor += c.len_utf8();
            self.sync_search();
        }
    }
    fn group_visible(&self, p: usize, g: usize) -> bool {
        let group = &self.panels[p].groups[g];
        self.matches(group.label, "") || group.items.iter().any(|i| self.matches(i.label, i.path))
    }
    fn panel_height(&self, p: usize) -> f32 {
        self.panels[p]
            .groups
            .iter()
            .enumerate()
            .filter(|(g, _)| self.group_visible(p, *g))
            .map(|(g, group)| {
                ROW + if self.open.get(&(p, g)) == Some(&true) {
                    group
                        .items
                        .iter()
                        .filter(|i| self.matches(i.label, i.path) || self.matches(group.label, ""))
                        .map(|i| {
                            if matches!(i.kind, Kind::Number { .. }) {
                                60.0
                            } else {
                                ROW
                            }
                        })
                        .sum::<f32>()
                } else {
                    0.0
                }
            })
            .sum()
    }
    pub(super) fn render(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        mouse: [f32; 2],
        market: &crate::economy::Market,
    ) {
        self.init(host);
        if self.editor && self.editor_filter == Some("drt") {
            paint::clear();
            self.size = draw.size();
            self.mouse = mouse;
            let [x, y, w, h] =
                crate::drt::draw_move(draw, &crate::drt::Settings::load(&self.value["drt"]));
            self.hits.clear();
            if let Some(index) = HUDS.iter().position(|hud| hud.section == "drt") {
                self.hit(
                    Rect(x - 3.0, y - 2.0, w + 6.0, h + 4.0),
                    Rect(0.0, 0.0, self.size[0], self.size[1]),
                    Target::Hud(index),
                );
            }
            return;
        }
        if let Some(drt) = &mut self.drt {
            paint::clear();
            drt.draw(
                host,
                draw,
                mouse,
                market,
                &crate::drt::Settings::load(&self.value["drt"]),
            );
            return;
        }
        if let Some(profile) = &mut self.profile {
            paint::clear();
            let enchant_colors = self.value["inventory_features"]["enchant_colors"]
                .as_bool()
                .unwrap_or(true);
            profile.draw(host, draw, mouse, market, enchant_colors);
            return;
        }
        self.mouse = mouse;
        self.size = draw.size();
        if self.inventory_editor {
            paint::clear();
            crate::inventory_buttons::editor_render(host, draw, mouse);
            return;
        }
        let (metrics, scale, physical) = paint::viewport();
        self.scale = if metrics == self.size {
            scale
        } else {
            (self.size[0] / 1920.0).min(self.size[1] / 1080.0)
        };
        self.scale = self.scale.max(0.01);
        let mut paint = Paint::new(self.size, self.scale, physical);
        if self.editor {
            self.render_editor(&mut paint);
        } else {
            let dt = self.last_frame.elapsed().as_secs_f32() * 60.0;
            self.last_frame = Instant::now();
            let w = self.size[0] / self.scale;
            let h = self.size[1] / self.scale;
            self.reveal += (w - self.reveal) * (1.0 - (1.0_f32 - 0.0375).powf(2.0 * dt));
            let full = paint.clip;
            paint.clip = full.intersection(Rect((w - self.reveal) / 2.0, 0.0, self.reveal, h));
            let name = super::client_local_name(host).unwrap_or_default();
            self.render_config(&name, &mut paint, w, h);
        }
        if let Some(error) = &self.error {
            // Deliberately visible: failed saves must never look successful.
            paint.clip = Rect(
                0.0,
                0.0,
                self.size[0] / self.scale,
                self.size[1] / self.scale,
            );
            paint.text(error, 20.0, 5.0, 16.0, 0xfff38ba8);
        }
        paint::publish(paint);
    }
    fn render_config(&mut self, name: &str, paint: &mut Paint, w: f32, h: f32) {
        self.hits.clear();
        let head = Rect(w / 2.0 - 100.0, 20.0, 200.0, 60.0);
        paint.rect(head, 30.0, CRUST);
        paint.text(name, head.0 + 80.0, 30.0, 20.0, TEXT);
        paint.text("SkyCore user", head.0 + 80.0, 54.0, 16.0, SUBTEXT);
        paint.border(head, 30.0, true);
        // The real local head is submitted through the native bridge.
        paint.image(
            "skyblock_core:local_player_head",
            Rect(head.0 + 20.0, 25.0, 50.0, 50.0),
            [0.0, 0.0, 1.0, 1.0],
            0xffffffff,
        );
        for index in 0..self.panel_order.len() {
            let p = self.panel_order[index];
            if !self.panel_visible(p) {
                continue;
            }
            let [x, top] = self.panel_position(p);
            let body = self.panel_height(p);
            self.scroll[p] = self.scroll[p].clamp(-body.max(0.0), 0.0);
            let header = Rect(x, top, WIDTH, 40.0);
            paint.shape(header, [10.0, 10.0, 0.0, 0.0], 0.0, CRUST, CRUST, false);
            let label = self.panels[p].label;
            paint.text(
                label,
                x + WIDTH / 2.0 - paint::text_width(label, 20.0) / 2.0,
                top + 10.0,
                20.0,
                TEXT,
            );
            let outer = paint.clip;
            self.hit(header, outer, Target::Panel(p));
            let body_y = top + 40.0;
            paint.clip = outer.intersection(Rect(x, body_y, WIDTH, (h - body_y).max(0.0)));
            let panel_bottom = (body_y + body + self.scroll[p] + 10.0).max(body_y);
            // An empty area of the front panel still covers controls behind it.
            self.hit(
                Rect(x, body_y, WIDTH, panel_bottom - body_y),
                paint.clip,
                Target::PanelBody,
            );
            let mut y = body_y + self.scroll[p];
            for g in 0..self.panels[p].groups.len() {
                if !self.group_visible(p, g) {
                    continue;
                }
                let group = &self.panels[p].groups[g];
                let on = group.main.is_some_and(|path| self.boolean(path));
                let label = group.label;
                let has_children = !group.items.is_empty();
                paint.rect(Rect(x, y, WIDTH, ROW), 0.0, CRUST);
                paint.rect(
                    Rect(x + 4.0, y + 4.0, WIDTH - 8.0, 42.0),
                    10.0,
                    if on { PURPLE } else { MANTLE },
                );
                paint.text(
                    label,
                    x + 12.0,
                    y + 17.0,
                    16.0,
                    if on { MANTLE } else { TEXT },
                );
                if has_children {
                    let open = self.open.get(&(p, g)) == Some(&true);
                    // Same 20x20 SVG as the installed Stella, rotated when collapsed.
                    paint.image(
                        if open {
                            "skyblock_core:gui/stella_caret_down"
                        } else {
                            "skyblock_core:gui/stella_caret_right"
                        },
                        Rect(x + WIDTH - 30.0, y + 15.0, 20.0, 20.0),
                        [0.0, 0.0, 1.0, 1.0],
                        if on { MANTLE } else { TEXT },
                    );
                }
                self.hit(Rect(x, y, WIDTH, ROW), paint.clip, Target::Group(p, g));
                y += ROW;
                if self.open.get(&(p, g)) != Some(&true) {
                    continue;
                }
                let count = self.panels[p].groups[g].items.len();
                for i in 0..count {
                    let item = self.item(p, g, i);
                    if !(self.matches(item.label, item.path) || self.matches(label, "")) {
                        continue;
                    }
                    let (name, path, kind) = (item.label, item.path, item.kind);
                    let height = if matches!(kind, Kind::Number { .. }) {
                        60.0
                    } else {
                        ROW
                    };
                    paint.rect(Rect(x, y, WIDTH, height), 0.0, 0x9611111b);
                    paint.text(name, x + 12.0, y + 17.0, 16.0, TEXT);
                    match kind {
                        Kind::InventoryButtonsEditor => {
                            let rect = Rect(x + 8.0, y + 6.0, WIDTH - 16.0, ROW - 12.0);
                            paint.border(rect, 4.0, false);
                            self.hit(rect, paint.clip, Target::Item(p, g, i));
                        }
                        Kind::HudEditor(_) | Kind::DrtPage(_) => {
                            let rect = Rect(x + 8.0, y + 6.0, WIDTH - 16.0, ROW - 12.0);
                            paint.border(rect, 4.0, false);
                            self.hit(rect, paint.clip, Target::Item(p, g, i));
                        }
                        Kind::Toggle | Kind::TextToggle { .. } => {
                            let on = self.toggle_on(path, kind);
                            let track = Rect(x + WIDTH - 60.0, y + 14.0, 42.0, 22.0);
                            paint.rect(track, 11.0, if on { PURPLE } else { CRUST });
                            paint.rect(
                                Rect(
                                    track.0 + if on { 22.0 } else { 2.0 },
                                    track.1 + 2.0,
                                    18.0,
                                    18.0,
                                ),
                                9.0,
                                if on { 0xffffffff } else { 0x64865dd4 },
                            );
                            self.hit(track, paint.clip, Target::Item(p, g, i));
                        }
                        Kind::Number { min, max, .. } => {
                            let value = number(&self.value, path, min).clamp(min, max);
                            // Stella SliderUI places its control in the lower half.
                            let track = Rect(x + 16.0, y + 44.0, WIDTH - 32.0, 4.0);
                            paint.rect(track, 2.0, 0xff1e1e2e);
                            paint.rect(
                                Rect(track.0, track.1, track.2 * (value - min) / (max - min), 4.0),
                                2.0,
                                PURPLE,
                            );
                            paint.rect(
                                Rect(
                                    track.0 + track.2 * (value - min) / (max - min) - 6.0,
                                    track.1 - 4.0,
                                    12.0,
                                    12.0,
                                ),
                                6.0,
                                TEXT,
                            );
                            self.hit(
                                Rect(x + 12.0, y + 30.0, WIDTH - 24.0, 30.0),
                                paint.clip,
                                Target::Item(p, g, i),
                            );
                            let input = Rect(x + WIDTH - 68.0, y + 8.0, 56.0, 20.0);
                            paint.rect(input, 4.0, 0xff1e1e2e);
                            let s = self
                                .numeric
                                .as_ref()
                                .filter(|(a, b, c, _)| (*a, *b, *c) == (p, g, i))
                                .map_or_else(|| format!("{value:.2}"), |(_, _, _, s)| s.clone());
                            paint.text(&s, input.0 + 4.0, input.1 + 3.0, 14.0, TEXT);
                            self.hit(input, paint.clip, Target::Number(p, g, i));
                        }
                    }
                    y += height;
                }
            }
            paint.shape(
                Rect(x, y, WIDTH, 10.0),
                [0.0, 0.0, 10.0, 10.0],
                0.0,
                CRUST,
                CRUST,
                false,
            );
            paint.clip = outer;
            paint.border(Rect(x, top, WIDTH, (y - top + 10.0).max(40.0)), 10.0, true);
        }
        let search = Rect(w / 2.0 - 150.0, h - 100.0, 250.0, 40.0);
        paint.rect(search, 8.0, CRUST);
        paint.border(search, 8.0, false);
        self.hit(search, paint.clip, Target::Search);
        if self.search.is_empty() && !self.search_focus {
            paint.text(
                "Search settings...",
                search.0 + 10.0,
                search.1 + 11.0,
                18.0,
                OVERLAY,
            );
        } else {
            paint.text(&self.search, search.0 + 10.0, search.1 + 11.0, 18.0, TEXT);
            if self.search_focus && self.opened.elapsed().as_millis() % 1000 < 500 {
                let x =
                    search.0 + 10.0 + paint::text_width(&self.search[..self.search_cursor], 18.0);
                paint.rect(Rect(x, search.1 + 10.0, 1.0, 20.0), 0.0, TEXT);
            }
        }
        let edit = Rect(search.0 + 260.0, search.1, 40.0, 40.0);
        paint.rect(edit, 8.0, CRUST);
        paint.border(edit, 8.0, false);
        paint.image(
            "skyblock_core:gui/stella_edit_locations",
            Rect(edit.0 + 2.5, edit.1 + 2.5, 35.0, 35.0),
            [0.0, 0.0, 1.0, 1.0],
            TEXT,
        );
        self.hit(edit, paint.clip, Target::Editor);
    }
    fn render_editor(&mut self, paint: &mut Paint) {
        let move_only = self.editor_filter.is_some_and(|key| {
            matches!(
                key,
                crate::skysoft_layout::PARTY_DISPLAY | crate::skysoft_layout::PARTY_FINDER
            )
        });
        paint.scale = 1.0;
        paint.clip = Rect(0.0, 0.0, self.size[0], self.size[1]);
        self.hits.clear();
        paint.rect(paint.clip, 0.0, 0x90000000);
        for &(vertical, pos) in &self.guides {
            paint.rect(
                if vertical {
                    Rect(pos, 0.0, 1.0, self.size[1])
                } else {
                    Rect(0.0, pos, self.size[0], 1.0)
                },
                0.0,
                0xff55ffff,
            );
        }
        for i in 0..HUDS.len() {
            if self.editor_filter.is_some_and(|key| {
                HUDS[i].section != key
                    && HUDS[i].section.strip_prefix("skysoft_layout/") != Some(key)
            }) {
                continue;
            }
            if self.editor_filter.is_none() && !self.boolean(HUDS[i].gate) {
                continue;
            }
            let r = self.hud_rect(i);
            let hover = r.contains(self.mouse);
            paint.rect(r, 0.0, if hover { 0x8c1e232d } else { 0x5a1e232d });
            let c = if hover { 0xffffffff } else { 0xff646478 };
            for edge in [
                Rect(r.0, r.1, r.2, 1.0),
                Rect(r.0, r.1 + r.3 - 1.0, r.2, 1.0),
                Rect(r.0, r.1, 1.0, r.3),
                Rect(r.0 + r.2 - 1.0, r.1, 1.0, r.3),
            ] {
                paint.rect(edge, 0.0, c);
            }
            paint.native_text(HUDS[i].label, [r.0 + 2.0, r.1 + 3.0], 0xffffffff);
            self.hit(r, paint.clip, Target::Hud(i));
        }
        paint.native_text(
            if move_only {
                "Drag the HUD to move it. ESC to exit."
            } else {
                "Drag elements. Scroll to resize. ESC to exit."
            },
            [10.0, 10.0],
            0xffffffff,
        );
        paint.native_text("Press S to enable Snapping.", [10.0, 20.0], 0xffffffff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen() -> Screen {
        let mut s = Screen::default();
        s.value = serde_json::from_str(include_str!("../data/skyblock_core/config.json")).unwrap();
        s.loaded = true;
        s
    }
    fn frame(s: &mut Screen) -> Paint {
        let mut p = Paint::new([640.0, 360.0], 1.0 / 3.0, 3.0);
        s.render_config("TestPlayer", &mut p, 1920.0, 1080.0);
        p
    }
    #[test]
    fn stella_columns_have_source_positions_and_expansion_moves_click_targets() {
        let mut s = screen();
        let p = frame(&mut s);
        assert!(!p.commands.is_empty());
        assert_eq!(s.hovered([30.0, 150.0]), Some(Target::Group(0, 0)));
        assert_eq!(s.hovered([290.0, 150.0]), Some(Target::Group(1, 0)));
        assert_eq!(s.hovered([20.0, 101.0]), Some(Target::Panel(0)));
        s.open.insert((0, 2), true);
        frame(&mut s);
        assert_eq!(s.hovered([210.0, 305.0]), Some(Target::Item(0, 2, 0))); // 140+2*50+50+14
        assert_eq!(s.hovered([25.0, 305.0]), Some(Target::PanelBody));
        let next_group = 305.0 + ROW * s.panels[0].groups[2].items.len() as f32;
        assert_eq!(s.hovered([210.0, next_group]), Some(Target::Group(0, 3)));
    }
    #[test]
    fn search_filters_rows_and_clipped_rows_cannot_receive_clicks() {
        let mut s = screen();
        s.search = "Melody".into();
        s.sync_search();
        s.open.insert((0, 3), true);
        frame(&mut s);
        assert_eq!(s.hovered([210.0, 205.0]), Some(Target::Item(0, 3, 0)));
        assert_eq!(s.hovered([210.0, 255.0]), Some(Target::Number(0, 3, 4)));
        assert_eq!(s.hovered([210.0, 305.0]), Some(Target::PanelBody));
        s.scroll[0] = -100.0;
        frame(&mut s);
        assert_eq!(s.hovered([210.0, 105.0]), Some(Target::Panel(0)));
        assert_eq!(s.hovered([w_search_center(), 990.0]), Some(Target::Search));
    }
    #[test]
    fn search_brings_late_categories_onscreen_without_changing_saved_layout() {
        let mut s = screen();
        let panel = s
            .panels
            .iter()
            .position(|panel| panel.label == "Chat & Profiles")
            .unwrap();
        s.value["settings_panel_positions"]["Chat & Profiles"] =
            serde_json::json!({"x": 400, "y": 120});
        s.search = "Session History".into();
        s.sync_search();
        frame(&mut s);
        assert_eq!(s.hovered([20.0, 101.0]), Some(Target::Panel(panel)));
        s.search.clear();
        s.sync_search();
        assert_eq!(s.panel_position(panel), [400.0, 120.0]);
    }
    fn w_search_center() -> f32 {
        960.0
    }

    #[test]
    fn panel_drag_preserves_pointer_offset_and_moves_its_controls() {
        let mut s = screen();
        s.drag = Some(Drag {
            target: Target::Panel(0),
            offset: [10.0, 12.0],
            slider: None,
        });
        s.mouse_dragged([130.0 / 3.0, 212.0 / 3.0]);
        frame(&mut s);
        assert_eq!(s.hovered([130.0, 212.0]), Some(Target::Panel(0)));
        assert_eq!(s.hovered([130.0, 250.0]), Some(Target::Group(0, 0)));
        assert_eq!(s.hovered([30.0, 150.0]), None);
        let [x, y] = s.panel_position(0);
        let path = s.panel_path(0);
        set(&mut s.value, &path, json!({ "x": x, "y": y })).unwrap();
        s.panel_preview = None;
        s.panel_scroll = 90.0;
        assert_eq!(s.panel_position(0), [x, y]);
    }

    #[test]
    fn indexed_search_matches_label_and_path_with_the_same_normalization() {
        let mut s = screen();
        let (label, path) = s
            .panels
            .iter()
            .flat_map(|panel| &panel.groups)
            .flat_map(|group| &group.items)
            .find(|item| item.path != "" && item.label != item.path)
            .map(|item| (item.label, item.path))
            .unwrap();
        for query in [
            label.to_uppercase(),
            path.to_uppercase(),
            format!("{label} {path}"),
        ] {
            s.search = query.clone();
            s.sync_search();
            assert!(s.matches(label, path));
            assert_eq!(s.search, query);
        }
        s.search = "zz_no_matching_option_zz".into();
        s.sync_search();
        assert!(!s.matches(label, path));
        s.reset();
        assert!(s.matches(label, path));
    }
    #[test]
    fn config_edits_merge_defaults_preserve_unknown_fields_and_reject_bad_sections() {
        let mut v = json!({"future":{"untouched":[1,2]},"dungeon_hud":{"enabled":false}});
        let defaults: Value =
            serde_json::from_str(include_str!("../data/skyblock_core/config.json")).unwrap();
        let mut effective = defaults;
        merge(&mut effective, v.clone());
        assert_eq!(effective["dungeon_hud"]["score"], true);
        set(&mut effective, "/dungeon_hud/x", json!(43.0)).unwrap();
        assert_eq!(effective["future"]["untouched"], json!([1, 2]));
        assert_eq!(effective["dungeon_hud"]["enabled"], false);
        v["dungeon_hud"] = json!(7);
        assert!(set(&mut v, "/dungeon_hud/x", json!(0)).is_err());
        assert_eq!(v["dungeon_hud"], 7);
    }
    #[test]
    fn numeric_changes_are_consumed_by_live_config_and_old_snapshots_remain_valid() {
        let mut s = screen();
        let store = super::super::ConfigStore::default();
        let before = store.get_or_init(|| super::super::config_from_value(&s.value));
        assert_eq!(before.terminals.normal_size, 3);
        set(
            &mut s.value,
            "/terminals/normal_term_size",
            numeric_value(6.0, 1.0),
        )
        .unwrap();
        set(&mut s.value, "/dungeon_map/scale", numeric_value(1.7, 0.1)).unwrap();
        store.replace(super::super::config_from_value(&s.value));
        let after = store.get().unwrap();
        assert_eq!(after.terminals.normal_size, 6);
        assert!((after.map_style.scale - 1.7).abs() < 0.001);
        assert_eq!(before.terminals.normal_size, 3);
    }
    #[test]
    fn hud_drag_hitboxes_follow_scale_and_do_not_jump_to_pointer_origin() {
        let mut s = screen();
        s.size = [640.0, 360.0];
        s.editor = true;
        let r = s.hud_rect(1);
        assert_eq!(r, Rect(2.0, 2.0, 179.2, 179.2));
        s.drag = Some(Drag {
            target: Target::Hud(1),
            offset: [12.0, 9.0],
            slider: None,
        });
        s.mouse_dragged([212.0, 109.0]);
        assert_eq!(s.hud_rect(1), Rect(200.0, 100.0, 179.2, 179.2));
        assert!(s.update.is_some());
    }
    #[test]
    fn skysoft_editor_reuses_drag_offset_scaling_and_can_isolate_overlapping_elements() {
        let mut s = screen();
        s.size = [960.0, 540.0];
        s.editor = true;
        s.editor_filter = Some("hotbar");
        set(
            &mut s.value,
            "/skysoft_layout/hotbar",
            json!({"x":120,"y":240,"scale":1.5}),
        )
        .unwrap();
        let r = s.hud_rect(5);
        assert_eq!(r, Rect(120.0, 240.0, 249.0, 33.0));
        s.drag = Some(Drag {
            target: Target::Hud(5),
            offset: [12.0, 9.0],
            slider: None,
        });
        s.mouse_dragged([212.0, 109.0]);
        assert_eq!(s.hud_rect(5), Rect(200.0, 100.0, 249.0, 33.0));
        assert_eq!(s.value["dungeon_map"]["x"], 2);
        let mut paint = Paint::new(s.size, 1.0, 1.0);
        s.render_editor(&mut paint);
        assert_eq!(s.hits.len(), 1);
        assert_eq!(s.hovered([210.0, 110.0]), Some(Target::Hud(5)));
        s.editor_filter = None;
        s.render_editor(&mut paint);
        assert!(s.hits.iter().any(|h| h.target == Target::Hud(1))); // map retained
        assert!(s.hits.iter().any(|h| h.target == Target::Hud(12))); // pet retained
    }
}
