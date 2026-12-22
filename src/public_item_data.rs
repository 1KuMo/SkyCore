// SPDX-License-Identifier: BSD-3-Clause
//! Bounded decoding of publicly returned Hypixel item NBT, not local profiles.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use serde_json::{Value, json};
use std::io::Read;

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    nodes: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let value = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(value)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn string(&mut self) -> Option<String> {
        let n = u16::from_be_bytes(self.take(2)?.try_into().ok()?) as usize;
        std::str::from_utf8(self.take(n)?).ok().map(str::to_owned)
    }
    fn count(&mut self) -> Option<usize> {
        let n = i32::from_be_bytes(self.take(4)?.try_into().ok()?);
        usize::try_from(n).ok().filter(|n| *n <= 100_000)
    }
    fn tag(&mut self, kind: u8, depth: usize) -> Option<Value> {
        if depth > 64 || self.nodes >= 100_000 {
            return None;
        }
        self.nodes += 1;
        Some(match kind {
            1 => json!(self.byte()? as i8),
            2 => json!(i16::from_be_bytes(self.take(2)?.try_into().ok()?)),
            3 => json!(i32::from_be_bytes(self.take(4)?.try_into().ok()?)),
            4 => json!(i64::from_be_bytes(self.take(8)?.try_into().ok()?)),
            5 => json!(f32::from_bits(u32::from_be_bytes(
                self.take(4)?.try_into().ok()?
            ))),
            6 => json!(f64::from_bits(u64::from_be_bytes(
                self.take(8)?.try_into().ok()?
            ))),
            7 | 11 | 12 => {
                let count = self.count()?;
                let width = match kind {
                    7 => 1,
                    11 => 4,
                    _ => 8,
                };
                self.take(count.checked_mul(width)?)?;
                Value::Null
            }
            8 => json!(self.string()?),
            9 => {
                let kind = self.byte()?;
                let count = self.count()?;
                if kind == 0 && count != 0 {
                    return None;
                }
                let mut values = Vec::with_capacity(count.min(256));
                for _ in 0..count {
                    values.push(self.tag(kind, depth + 1)?);
                }
                Value::Array(values)
            }
            10 => {
                let mut map = serde_json::Map::new();
                loop {
                    let kind = self.byte()?;
                    if kind == 0 {
                        break;
                    }
                    let name = self.string()?;
                    if map.contains_key(&name) {
                        return None;
                    }
                    map.insert(name, self.tag(kind, depth + 1)?);
                }
                Value::Object(map)
            }
            _ => return None,
        })
    }
}
#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub lore: Vec<String>,
    pub material: Option<String>,
    pub item_model: Option<String>,
    pub legacy_material: Option<i64>,
    pub damage: Option<u16>,
    pub count: u32,
    pub attributes: Value,
    pub head_texture: Option<String>,
    pub dyed_color: Option<i32>,
    pub glint: Option<bool>,
}

/// Keep only a texture hash; never pass a URL from an inventory to the client.
pub fn texture_hash(property: &str) -> Option<String> {
    if property.len() > 8_192 {
        return None;
    }
    let decoded = STANDARD
        .decode(property)
        .or_else(|_| STANDARD_NO_PAD.decode(property))
        .ok()?;
    let textures: Value = serde_json::from_slice(&decoded).ok()?;
    let url = textures["textures"]["SKIN"]["url"].as_str()?;
    let path = url
        .strip_prefix("https://textures.minecraft.net/texture/")
        .or_else(|| url.strip_prefix("http://textures.minecraft.net/texture/"))?;
    (!path.is_empty() && path.len() <= 64 && path.bytes().all(|c| c.is_ascii_hexdigit()))
        .then(|| path.to_owned())
}
/// Skysoft StoragePreviews' bounded gzip-NBT `i` container payload.
/// Keep raw public/server item fields for renderer-only icon reconstruction.
pub fn container_items(compressed: &[u8]) -> Option<Vec<Value>> {
    if compressed.len() > 1_000_000 {
        return None;
    }
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(compressed)
        .take(1_000_001)
        .read_to_end(&mut raw)
        .ok()?;
    if raw.len() > 1_000_000 {
        return None;
    }
    let mut reader = Reader {
        bytes: &raw,
        at: 0,
        nodes: 0,
    };
    if reader.byte()? != 10 {
        return None;
    }
    reader.string()?;
    let root = reader.tag(10, 0)?;
    if reader.at != raw.len() {
        return None;
    }
    let items = root["i"].as_array()?;
    (items.len() <= 54 && items.iter().all(Value::is_object)).then(|| items.clone())
}
pub fn decode(contents: &Value) -> Option<Vec<Option<Item>>> {
    decode_items(contents, false)
}

fn rgb(color: &Value) -> Option<i32> {
    let value = color.as_i64().or_else(|| color["rgb"].as_i64())?;
    (0..=0xffffff).contains(&value).then_some(value as i32)
}

fn legacy_rgb(color: &str) -> Option<i32> {
    let (red, tail) = color.split_once(':')?;
    let (green, blue) = tail.split_once(':')?;
    let (red, green, blue) = (
        red.parse::<u8>().ok()?,
        green.parse::<u8>().ok()?,
        blue.parse::<u8>().ok()?,
    );
    Some(i32::from(red) << 16 | i32::from(green) << 8 | i32::from(blue))
}

fn component_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Object(_) | Value::Array(_) => Some(value.to_string()),
        _ => None,
    }
}

fn viewer_item(item: &Value, include_vanilla: bool) -> Option<Item> {
    if item.as_object()?.is_empty() {
        return None;
    }
    let tag = &item["tag"];
    let display = &tag["display"];
    let components = &item["components"];
    let attributes = if tag["ExtraAttributes"].is_object() {
        &tag["ExtraAttributes"]
    } else {
        &components["minecraft:custom_data"]
    };
    let id = attributes["id"].as_str().unwrap_or_default();
    let material = item["id"].as_str().filter(|id| *id != "minecraft:air");
    let legacy_material = item["id"].as_i64();
    if !include_vanilla && (id.is_empty() || display["Name"].as_str().is_none()) {
        return None;
    }
    if id.is_empty() && material.is_none() && legacy_material.unwrap_or_default() <= 0 {
        return None;
    }
    let lore = display["Lore"]
        .as_array()
        .or_else(|| components["minecraft:lore"].as_array());
    let head_texture = tag["SkullOwner"]["Properties"]["textures"][0]["Value"]
        .as_str()
        .and_then(texture_hash)
        .or_else(|| {
            components["minecraft:profile"]["properties"]
                .as_array()?
                .iter()
                .find(|property| property["name"].as_str() == Some("textures"))?["value"]
                .as_str()
                .and_then(texture_hash)
        });
    Some(Item {
        id: id.to_owned(),
        name: display["Name"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| component_text(&components["minecraft:custom_name"]))
            .or_else(|| material.map(str::to_owned))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                if id.is_empty() {
                    "Unknown item".into()
                } else {
                    id.to_owned()
                }
            }),
        lore: lore
            .into_iter()
            .flatten()
            .filter_map(component_text)
            .collect(),
        material: material.map(str::to_owned),
        item_model: components["minecraft:item_model"]
            .as_str()
            .or_else(|| tag["ItemModel"].as_str())
            .filter(|model| model.len() < 128)
            .map(str::to_owned),
        legacy_material,
        damage: item["Damage"]
            .as_u64()
            .and_then(|damage| u16::try_from(damage).ok()),
        count: item["Count"]
            .as_u64()
            .or_else(|| item["count"].as_u64())
            .and_then(|count| u32::try_from(count).ok())
            .filter(|&count| count > 0)
            .unwrap_or(1),
        attributes: attributes.clone(),
        head_texture,
        dyed_color: rgb(&components["minecraft:dyed_color"])
            .or_else(|| rgb(&display["color"]))
            .or_else(|| attributes["color"].as_str().and_then(legacy_rgb)),
        glint: components["minecraft:enchantment_glint_override"]
            .as_bool()
            .or_else(|| tag["ench"].as_array().map(|_| true)),
    })
}

pub fn decode_for_viewer(contents: &Value) -> Option<Vec<Option<Item>>> {
    decode_items(contents, true)
}

fn decode_items(contents: &Value, include_vanilla: bool) -> Option<Vec<Option<Item>>> {
    let data = contents["data"].as_str()?;
    if data.is_empty() {
        return Some(Vec::new());
    }
    if data.len() > 12 * 1024 * 1024 {
        return None;
    }
    let compressed = STANDARD.decode(data).ok()?;
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(compressed.as_slice())
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut raw)
        .ok()?;
    if raw.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mut reader = Reader {
        bytes: &raw,
        at: 0,
        nodes: 0,
    };
    if reader.byte()? != 10 {
        return None;
    }
    reader.string()?;
    let root = reader.tag(10, 0)?;
    if reader.at != raw.len() {
        return None;
    }
    let items = root["i"].as_array()?;
    Some(
        items
            .iter()
            .map(|item| viewer_item(item, include_vanilla))
            .collect(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dyed_equipment_keeps_exact_color_and_render_components() {
        let legacy = json!({
            "id": 299, "Damage": 0, "Count": 1, "tag": {
                "display": {"Name": "§6Tinted Chestplate", "color": 14834198},
                "ExtraAttributes": {"id": "TINTED_CHESTPLATE", "color": "1:2:3"},
                "ench": []
            }
        });
        let decoded = viewer_item(&legacy, true).unwrap();
        assert_eq!(decoded.dyed_color, Some(14834198));
        assert_eq!(decoded.glint, Some(true));
        assert_eq!(decoded.legacy_material, Some(299));
        let modern = json!({
            "id":"minecraft:leather_chestplate", "count":1, "components":{
                "minecraft:custom_name":{"text":"Black", "color":"gray"},
                "minecraft:dyed_color":0, "minecraft:item_model":"minecraft:leather_chestplate",
                "minecraft:enchantment_glint_override":false
            }
        });
        let decoded = viewer_item(&modern, true).unwrap();
        assert_eq!(decoded.dyed_color, Some(0));
        assert_eq!(decoded.glint, Some(false));
        assert_eq!(
            decoded.item_model.as_deref(),
            Some("minecraft:leather_chestplate")
        );
        assert_eq!(legacy_rgb("1:2:3"), Some(0x010203));
        assert_eq!(legacy_rgb("253:256:0"), None);
    }

    #[test]
    fn public_head_properties_only_resolve_minecraft_texture_hashes() {
        let property =
            |url| STANDARD.encode(json!({"textures": {"SKIN": {"url": url}}}).to_string());
        assert_eq!(
            texture_hash(&property("http://textures.minecraft.net/texture/abc123")).as_deref(),
            Some("abc123")
        );
        assert!(texture_hash(&property("https://example.com/texture/abc123")).is_none());
        assert!(
            texture_hash(&property(
                "https://textures.minecraft.net/texture/abc?query"
            ))
            .is_none()
        );
    }

    #[test]
    fn nbt_reader_preserves_strings_and_rejects_bad_lengths_and_depth() {
        let bytes = b"\x08\x00\x02id\x00\x0aBONZO_MASK\x00";
        let mut reader = Reader {
            bytes,
            at: 0,
            nodes: 0,
        };
        assert_eq!(reader.tag(10, 0), Some(json!({"id":"BONZO_MASK"})));
        let mut reader = Reader {
            bytes: b"\x09\xff\xff\xff\xff",
            at: 0,
            nodes: 0,
        };
        assert_eq!(reader.tag(9, 0), None);
        let mut reader = Reader {
            bytes: b"\x00",
            at: 0,
            nodes: 0,
        };
        assert_eq!(reader.tag(10, 65), None);
    }
}
