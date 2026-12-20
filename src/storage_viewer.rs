// SPDX-License-Identifier: LGPL-3.0-or-later
//! Read-only Skyblocker-style Ender Chest/backpack hover previews.
//! Only opened pages are captured. Cache lives in instance data, never assets.
use crate::storage_pages::Page;
use mod_api::{ClientHost, DrawContext, ItemStack, LevelRef, MenuSlotKind, Tag};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const FILE: &str = "skyblock_core/storage_previews.json";

#[derive(Default)]
pub struct Viewer {
    level: Option<LevelRef>,
    namespace: Option<String>,
    pages: BTreeMap<Page, Vec<Option<ItemStack>>>,
    document: Value,
    loaded: bool,
    dirty: bool,
    next: Option<Instant>,
}

fn namespace(host: &dyn ClientHost) -> Option<String> {
    let account = crate::client_local_name(host)?;
    let tab = crate::tab_zone(host);
    let profile = tab.lines().find_map(|line| {
        let profile = line.trim().strip_prefix("Profile: ")?.trim();
        (!profile.is_empty()
            && profile
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(profile.to_owned())
    })?;
    Some(format!("{account}/{profile}"))
}

impl Viewer {
    pub fn sync(&mut self, host: &dyn ClientHost) {
        let level = host.local_player().and_then(|p| p.level(host));
        let namespace = namespace(host);
        // Never mix accounts/profiles. Without a verified profile, keep only
        // the current world's in-memory observations and do not persist them.
        if self.namespace != namespace || (namespace.is_none() && self.level != level) {
            self.save(host);
            self.pages.clear();
            self.namespace = namespace;
            self.next = None;
            self.loaded = false;
        }
        self.level = level;
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.document =
            crate::inventory::load_json(host, FILE, "skyblock_core:storage_previews.json");
        let Some(namespace) = &self.namespace else {
            return;
        };
        for page in (0..9).map(Page::Ender).chain((0..18).map(Page::Backpack)) {
            let Some(items) = self.document["profiles"][namespace][page.key()].as_array() else {
                continue;
            };
            if items.is_empty() || items.len() > 45 || items.len() % 9 != 0 {
                continue;
            }
            let decoded: Option<Vec<_>> = items
                .iter()
                .map(|value| {
                    if value.is_null() {
                        Some(None)
                    } else {
                        host.item_from_snbt(value.as_str()?).map(Some)
                    }
                })
                .collect();
            if let Some(items) = decoded {
                self.pages.insert(page, items);
            }
        }
    }

    pub fn observe(&mut self, host: &dyn ClientHost, force: bool) {
        self.sync(host);
        if !force && self.next.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.next = Some(Instant::now() + Duration::from_millis(250));
        let Some(page) = host
            .screen_title()
            .and_then(|t| Page::from_title(&crate::clean_zone_text(&t)))
        else {
            return;
        };
        let Some(menu) = host.screen_menu() else {
            return;
        };
        let kinds = menu.slot_kinds(host).unwrap_or_default();
        let slots: Vec<_> = kinds
            .iter()
            .enumerate()
            .filter_map(|(i, k)| (!matches!(k, MenuSlotKind::Player(_))).then_some(i))
            .collect();
        if slots.len() < 18 || slots.len() > 54 || slots.len() % 9 != 0 {
            return;
        }
        // Skyblocker's storage pages reserve the first row for navigation.
        let Some(items): Option<Vec<_>> = slots[9..].iter().map(|&i| menu.slot(host, i)).collect()
        else {
            return;
        };
        self.pages.insert(page, items.clone());
        if let Some(namespace) = &self.namespace {
            let serialized: Option<Vec<_>> = items
                .iter()
                .map(|item| match item {
                    None => Some(Value::Null),
                    Some(item) => encode(host, item).map(Value::String),
                })
                .collect();
            if let Some(items) = serialized {
                let next = json!(items);
                let key = page.key();
                if self.document["profiles"][namespace][&key] != next {
                    if !self.document.is_object() {
                        self.document = json!({});
                    }
                    if !self.document["profiles"].is_object() {
                        self.document["profiles"] = json!({});
                    }
                    if !self.document["profiles"][namespace].is_object() {
                        self.document["profiles"][namespace] = json!({});
                    }
                    self.document["profiles"][namespace][key] = next;
                    self.dirty = true;
                }
            }
        }
    }

    pub fn save(&mut self, host: &dyn ClientHost) {
        if !self.dirty || self.namespace.is_none() {
            return;
        }
        let Some(path) = mod_api::ConfigPath::new(FILE).ok() else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec(&self.document) else {
            return;
        };
        if host.data_files().write(&path, &bytes).is_ok() {
            self.dirty = false;
        }
    }

    fn hovered(&self, host: &dyn ClientHost, mouse: [f32; 2]) -> Option<Page> {
        if host
            .screen_title()
            .is_none_or(|t| crate::clean_zone_text(&t).trim() != "Storage")
        {
            return None;
        }
        let menu = host.screen_menu()?;
        let slot = menu
            .slot_boxes(host)?
            .iter()
            .position(|r| r.is_some_and(|r| crate::leap::hit(r, mouse)))?;
        let stack = menu.slot(host, slot)??;
        if stack.item().id(host) == "minecraft:red_stained_glass_pane" {
            return None;
        }
        let page = Page::from_slot(slot)?;
        self.pages.contains_key(&page).then_some(page)
    }

    pub fn suppress_tooltip(&self, host: &dyn ClientHost, mouse: [f32; 2]) -> bool {
        self.hovered(host, mouse).is_some()
    }

    pub fn render(&self, host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
        let Some(page) = self.hovered(host, mouse) else {
            return;
        };
        let Some(items) = self.pages.get(&page) else {
            return;
        };
        let screen = draw.size();
        let size = [176.0, 24.0 + (items.len() / 9) as f32 * 18.0];
        let scale = ((screen[0] - 8.0) / size[0])
            .min((screen[1] - 8.0) / size[1])
            .clamp(0.1, 1.0);
        let x = if mouse[0] + size[0] * scale + 8.0 > screen[0] {
            (mouse[0] - size[0] * scale - 8.0).max(4.0)
        } else {
            mouse[0] + 8.0
        };
        let y = (mouse[1] - 16.0).clamp(4.0, (screen[1] - size[1] * scale - 4.0).max(4.0));
        let _ = draw.gui_paint(&[mod_api::GuiDraw::Push(vec![
            mod_api::client::hud_layout::PoseOp::Translate(x, y),
            mod_api::client::hud_layout::PoseOp::Scale(scale, scale),
        ])]);
        draw.fill([0.0, 0.0, size[0], size[1]], 0xf0181824);
        draw.text(
            &format!("{} · last seen", page.key().replace('_', " ")),
            [6.0, 5.0],
            0xffffffff,
            true,
        );
        for (i, item) in items.iter().enumerate() {
            let at = [7.0 + (i % 9) as f32 * 18.0, 19.0 + (i / 9) as f32 * 18.0];
            draw.fill([at[0], at[1], 17.0, 17.0], 0xff30303c);
            if let Some(item) = item {
                let _ = draw.gui_draw_item_with(item, at, None);
            }
        }
        let _ = draw.gui_paint(&[mod_api::GuiDraw::Pop]);
    }
}

fn encode(host: &dyn ClientHost, stack: &ItemStack) -> Option<String> {
    let id = serde_json::to_string(&stack.item().id(host)).ok()?;
    let components = stack
        .components()
        .map(|c| Tag::Compound(c.as_nbt().clone()))
        .unwrap_or_else(|| Tag::Compound(Default::default()));
    Some(format!(
        "{{id:{id},count:{},components:{}}}",
        stack.count(),
        snbt(&components, 0)?
    ))
}

fn snbt(tag: &Tag, depth: usize) -> Option<String> {
    if depth > 64 {
        return None;
    }
    Some(match tag {
        Tag::Byte(v) => format!("{v}b"),
        Tag::Short(v) => format!("{v}s"),
        Tag::Int(v) => v.to_string(),
        Tag::Long(v) => format!("{v}L"),
        Tag::Float(v) => format!("{}f", f32::from_bits(*v)),
        Tag::Double(v) => format!("{}d", f64::from_bits(*v)),
        Tag::String(v) => serde_json::to_string(&v.to_string_lossy()).ok()?,
        Tag::List(v) => format!(
            "[{}]",
            v.iter()
                .map(|v| snbt(v, depth + 1))
                .collect::<Option<Vec<_>>>()?
                .join(",")
        ),
        Tag::Compound(v) => format!(
            "{{{}}}",
            v.iter()
                .map(|(k, v)| {
                    Some(format!(
                        "{}:{}",
                        serde_json::to_string(&k.to_string_lossy()).ok()?,
                        snbt(v, depth + 1)?
                    ))
                })
                .collect::<Option<Vec<_>>>()?
                .join(",")
        ),
        Tag::ByteArray(v) => format!(
            "[B;{}]",
            v.iter()
                .map(|v| format!("{v}b"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Tag::IntArray(v) => format!(
            "[I;{}]",
            v.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Tag::LongArray(v) => format!(
            "[L;{}]",
            v.iter()
                .map(|v| format!("{v}L"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_components_keep_nbt_numeric_types_and_escaped_strings() {
        let tag = Tag::Compound(
            [
                ("byte".into(), Tag::Byte(1)),
                ("float".into(), Tag::Float(1.25f32.to_bits())),
                ("longs".into(), Tag::LongArray(vec![1, -2])),
                ("text".into(), Tag::String("quote: \"ok\"".into())),
            ]
            .into(),
        );
        assert_eq!(
            snbt(&tag, 0).unwrap(),
            r#"{"byte":1b,"float":1.25f,"longs":[L;1L,-2L],"text":"quote: \"ok\""}"#
        );
    }
}
