// SPDX-License-Identifier: BSD-3-Clause
//! Bounded decoding of publicly returned Hypixel item NBT, not local profiles.
use base64::{Engine as _, engine::general_purpose::STANDARD};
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
    pub legacy_material: Option<i64>,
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
            .map(|item| {
                if item.as_object()?.is_empty() {
                    return None;
                }
                let tag = &item["tag"];
                let display = &tag["display"];
                Some(Item {
                    id: tag["ExtraAttributes"]["id"].as_str()?.to_owned(),
                    name: display["Name"].as_str()?.to_owned(),
                    lore: display["Lore"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                    material: item["id"].as_str().map(str::to_owned),
                    legacy_material: item["id"].as_i64(),
                })
            })
            .collect(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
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
