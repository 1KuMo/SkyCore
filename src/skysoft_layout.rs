//! SkySoft elements share the existing F8 HUD editor and config transaction.
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub(super) const PARTY_DISPLAY: &str = "party_display";
pub(super) const PARTY_FINDER: &str = "party_finder_helper";

#[derive(Clone, Copy)]
struct Geometry {
    at: [f32; 2],
    size: [f32; 2],
    scale: f32,
    screen: [f32; 2],
}
#[derive(Default)]
struct Layout {
    settings: Value,
    geometry: HashMap<String, Geometry>,
}
fn state() -> &'static Mutex<Layout> {
    static STATE: OnceLock<Mutex<Layout>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Layout::default()))
}
pub fn configure(settings: &Value) {
    let mut layout = state().lock().unwrap();
    if layout.settings != *settings {
        layout.settings = settings.clone();
    }
}
pub(super) fn enabled(key: &str, fallback: bool) -> bool {
    state().lock().unwrap().settings[key]["enabled"]
        .as_bool()
        .unwrap_or(fallback)
}
fn number(c: &Value, key: &str, fallback: f32) -> f32 {
    c[key]
        .as_f64()
        .filter(|n| n.is_finite())
        .map_or(fallback, |n| n as f32)
}
fn resolve(c: &Value, g: Geometry) -> ([f32; 2], f32) {
    (
        [number(c, "x", g.at[0]), number(c, "y", g.at[1])],
        g.scale * number(c, "scale", 1.0).clamp(0.2, 5.0),
    )
}
fn fixed_position(c: &Value, g: Geometry) -> [f32; 2] {
    let (at, _) = resolve(c, g);
    std::array::from_fn(|axis| at[axis].clamp(0.0, (g.screen[axis] - g.size[axis]).max(0.0)))
}

pub(super) fn place_fixed(
    key: &'static str,
    screen: [f32; 2],
    size: [f32; 2],
    at: [f32; 2],
) -> [f32; 2] {
    let mut layout = state().lock().unwrap();
    let geometry = Geometry {
        at,
        size,
        scale: 1.0,
        screen,
    };
    remember(&mut layout, key, geometry);
    fixed_position(&layout.settings[key], geometry)
}

fn remember(layout: &mut Layout, key: &str, geometry: Geometry) {
    if let Some(previous) = layout.geometry.get_mut(key) {
        *previous = geometry;
    } else {
        layout.geometry.insert(key.into(), geometry);
    }
}
/// Called after SkySoft's anchor/bottom-reservation corrections, so an edited
/// position means precisely the same top-left point in the renderer and editor.
pub fn place(
    key: &str,
    screen: [f32; 2],
    size: [f32; 2],
    at: [f32; 2],
    scale: f32,
) -> ([f32; 2], f32) {
    apply(key, screen, size, at, scale, true)
}
pub fn place_untracked(
    key: &str,
    screen: [f32; 2],
    size: [f32; 2],
    at: [f32; 2],
    scale: f32,
) -> ([f32; 2], f32) {
    apply(key, screen, size, at, scale, false)
}
pub fn scale(key: &str) -> f32 {
    number(&state().lock().unwrap().settings[key], "scale", 1.0).clamp(0.2, 5.0)
}
fn apply(
    key: &str,
    screen: [f32; 2],
    size: [f32; 2],
    at: [f32; 2],
    scale: f32,
    track: bool,
) -> ([f32; 2], f32) {
    let mut layout = state().lock().unwrap();
    let geometry = Geometry {
        at,
        size,
        scale,
        screen,
    };
    if track {
        remember(&mut layout, key, geometry);
    }
    resolve(&layout.settings[key], geometry)
}
pub fn editor_rect(key: &str, value: &Value, screen: [f32; 2]) -> [f32; 4] {
    let fixed = match key {
        PARTY_DISPLAY => {
            let settings = crate::party_helper::Settings::load(&value["party_helper"]);
            let padding = if settings.roster_background {
                10.0
            } else {
                0.0
            };
            Some((
                [114.0 + padding, 45.0 + padding],
                settings.roster_offset_x,
                settings.roster_offset_y,
            ))
        }
        PARTY_FINDER => {
            let settings = crate::party_finder::Settings::load(&value["party_finder"]);
            Some(([132.0, 41.0], settings.helper_right, settings.helper_top))
        }
        _ => None,
    };
    let (at, size, scale) = fixed.map_or_else(
        || crate::skysoft_hud::layout_default(key, screen),
        |(size, right, top)| ([screen[0] - right - size[0], top], size, 1.0),
    );
    let fallback = Geometry {
        at,
        size,
        scale,
        screen,
    };
    let layout = state().lock().unwrap();
    let geometry = layout
        .geometry
        .get(key)
        .copied()
        .filter(|g| g.screen == screen)
        .unwrap_or(fallback);
    let settings = &value["skysoft_layout"][key];
    let (at, scale) = if fixed.is_some() {
        (fixed_position(settings, geometry), 1.0)
    } else {
        resolve(settings, geometry)
    };
    [
        at[0],
        at[1],
        geometry.size[0] * scale,
        geometry.size[1] * scale,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overrides_are_absolute_and_scale_is_relative_to_imported_scale() {
        let g = Geometry {
            at: [200.0, 300.0],
            size: [166.0, 22.0],
            scale: 2.0,
            screen: [960.0, 540.0],
        };
        assert_eq!(resolve(&Value::Null, g), (g.at, 2.0));
        assert_eq!(
            resolve(&serde_json::json!({"x": 40, "y": 70, "scale": 1.5}), g),
            ([40.0, 70.0], 3.0)
        );
        assert_eq!(resolve(&serde_json::json!({"scale": -4}), g).1, 0.4);
    }
}
