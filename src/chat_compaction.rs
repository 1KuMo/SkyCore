//! Compact incoming chat by replacing the previous displayed occurrence.
//!
//! The renderer mixin keys entries by a canonical serialization of the
//! rendered text (styles, click/hover events and inline objects included, but
//! not provenance), so visually identical components merge even when their
//! source JSON key order or colour spelling differs. A repeat seen with at
//! most five intervening messages and within 60 seconds has its previous
//! displayed message removed from the chat history by identity; the incoming
//! line itself keeps its original styles, events, tag and signature, with only
//! a grey ` (N)` suffix appended, as Skysoft's ChatCompactor does.
//!
//! Divider blocks follow Skysoft's `trackDividerBlock`: a divider line starts
//! a block, subsequent messages join it, and a second divider within five
//! seconds attaches the opening divider to the first message of the block and
//! the closing divider to the last one. Those dividers are removed together
//! with the message they are attached to; dividers themselves never repeat or
//! count. Identity is the message's receive tick plus the addresses of its
//! rendered span buffer and retained source, so rebuilding the spans for the
//! ` (N)` suffix needs a final identity update after the append.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(60);
const MAX_INTERVENING: u64 = 5;
const MAX_ENTRIES: usize = 512;
const DIVIDER_TIMEOUT: Duration = Duration::from_millis(5000);

/// Identity of one displayed chat message inside the renderer history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineId {
    /// Receive tick (`Message.added`).
    pub added: u64,
    /// Heap address of the rendered span buffer.
    pub spans: usize,
    /// Heap address of the retained source component, or 0 when absent.
    pub source: usize,
}

/// What the chat mixin must do for an incoming repeated line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merge {
    /// The new repetition count, from 2 for the first replacement.
    pub count: u32,
    /// Displayed messages to remove: the previous occurrence and any divider
    /// lines attached to its entry.
    pub remove: Vec<LineId>,
}

/// Grey suffix Skysoft's ChatCompactor appends to a repeated message.
pub fn counter(count: u32) -> String {
    format!(" ({count})")
}

/// Canonical serialization of a JSON-encoded component tree built by the chat
/// mixin. Parsing on the mod side keeps the renderer's `serde_json` crate
/// identity out of the dylib boundary.
pub fn canonical_key_json(json: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(value) => canonical_key(&value),
        // Every value produced by the mixin is serializable; keep a distinct
        // fallback for malformed input rather than merging unrelated lines.
        Err(_) => {
            let mut out = String::from("!");
            out.push_str(&json.len().to_string());
            out.push(':');
            out.push_str(json);
            out
        }
    }
}

/// Canonical serialization of the component tree built by the chat mixin.
/// Object keys are sorted recursively so JSON key order never changes the
/// merge key.
pub fn canonical_key(value: &serde_json::Value) -> String {
    fn write_string(out: &mut String, value: &str) {
        out.push('s');
        out.push_str(&value.len().to_string());
        out.push(':');
        out.push_str(value);
    }
    fn write_value(out: &mut String, value: &serde_json::Value) {
        match value {
            serde_json::Value::Null => out.push('n'),
            serde_json::Value::Bool(true) => out.push_str("t;"),
            serde_json::Value::Bool(false) => out.push_str("f;"),
            serde_json::Value::Number(number) => {
                out.push('#');
                out.push_str(&number.to_string());
                out.push(';');
            }
            serde_json::Value::String(text) => write_string(out, text),
            serde_json::Value::Array(items) => {
                out.push('a');
                out.push_str(&items.len().to_string());
                out.push(':');
                for item in items {
                    write_value(out, item);
                }
                out.push(';');
            }
            serde_json::Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                out.push('o');
                out.push_str(&keys.len().to_string());
                out.push(':');
                for key in keys {
                    write_string(out, key);
                    write_value(out, &map[key]);
                }
                out.push(';');
            }
        }
    }
    let mut out = String::new();
    write_value(&mut out, value);
    out
}

#[derive(Default)]
pub struct Compactor {
    line: u64,
    next_token: u64,
    entries: HashMap<String, Entry>,
    divider_block: Option<DividerBlock>,
}

struct Entry {
    last_line: u64,
    last_at: Instant,
    count: u32,
    token: u64,
    id: LineId,
    dividers: Vec<LineId>,
}

struct DividerBlock {
    opened: Instant,
    members: Vec<BlockMember>,
}

enum BlockMember {
    Divider(LineId),
    Message { key: String, token: u64 },
}

impl Compactor {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn lock_entries(&mut self, now: Instant) -> u64 {
        self.line = self.line.saturating_add(1);
        let line = self.line;
        self.entries.retain(|_, entry| {
            now.saturating_duration_since(entry.last_at) <= WINDOW
                && line.saturating_sub(entry.last_line).saturating_sub(1) <= MAX_INTERVENING
        });
        line
    }

    fn new_token(&mut self) -> u64 {
        self.next_token = self.next_token.wrapping_add(1);
        if self.next_token == 0 {
            self.next_token = 1;
        }
        self.next_token
    }

    fn expire_divider_block(&mut self, now: Instant) {
        if let Some(block) = &self.divider_block
            && now.saturating_duration_since(block.opened) >= DIVIDER_TIMEOUT
        {
            self.divider_block = None;
        }
    }

    fn attach_divider(&mut self, member: &BlockMember, divider: LineId) {
        if let BlockMember::Message { key, token } = member
            && let Some(entry) = self.entries.get_mut(key)
            && entry.token == *token
        {
            entry.dividers.push(divider);
        }
    }

    fn track_divider_block(
        &mut self,
        key: &str,
        token: u64,
        id: LineId,
        is_divider: bool,
        now: Instant,
    ) {
        self.expire_divider_block(now);
        if is_divider {
            if self.divider_block.is_none() {
                self.divider_block = Some(DividerBlock {
                    opened: now,
                    members: vec![BlockMember::Divider(id)],
                });
                return;
            }
            let block = self.divider_block.take().unwrap();
            if block.members.len() >= 2 {
                if let Some(BlockMember::Divider(opening)) = block.members.first() {
                    self.attach_divider(&block.members[1], *opening);
                }
                if let Some(last) = block.members.last() {
                    self.attach_divider(last, id);
                }
            }
            return;
        }
        if let Some(block) = &mut self.divider_block {
            block.members.push(BlockMember::Message {
                key: key.to_owned(),
                token,
            });
        }
    }

    /// Record one visible incoming message. Dividers never merge and return
    /// `None`; a non-divider leaf stores its final identity immediately, while
    /// a repeat expects `identify` after the mixin appends the grey suffix.
    pub fn receive(
        &mut self,
        key: &str,
        id: LineId,
        is_divider: bool,
        now: Instant,
    ) -> Option<Merge> {
        let line = self.lock_entries(now);
        if is_divider {
            self.track_divider_block("", 0, id, true, now);
            return None;
        }
        if !self.entries.contains_key(key) {
            if self.entries.len() >= MAX_ENTRIES
                && let Some(oldest) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.last_line)
                    .map(|(key, _)| key.clone())
            {
                self.entries.remove(&oldest);
            }
            let token = self.new_token();
            self.entries.insert(
                key.into(),
                Entry {
                    last_line: line,
                    last_at: now,
                    count: 0,
                    token,
                    id,
                    dividers: Vec::new(),
                },
            );
        }
        let token = self.entries.get(key).unwrap().token;
        self.track_divider_block(key, token, id, false, now);
        let entry = self.entries.get_mut(key).unwrap();
        entry.count = entry.count.saturating_add(1);
        entry.last_line = line;
        entry.last_at = now;
        if entry.count == 1 {
            entry.id = id;
            return None;
        }
        let mut remove = vec![entry.id];
        remove.extend(entry.dividers.drain(..));
        entry.id = id;
        Some(Merge {
            count: entry.count,
            remove,
        })
    }

    /// Store the final identity of the current entry after the mixin rebuilt
    /// the incoming message's spans by appending the count suffix.
    pub fn identify(&mut self, key: &str, id: LineId) {
        if let Some(entry) = self.entries.get_mut(key)
            && entry.id.added == id.added
        {
            entry.id = id;
        }
    }
}

static COMPACTOR: OnceLock<Mutex<Compactor>> = OnceLock::new();

fn shared() -> &'static Mutex<Compactor> {
    COMPACTOR.get_or_init(|| Mutex::new(Compactor::default()))
}

/// Record a displayed chat component key and report whether it replaces an
/// earlier display of the same component.
pub fn compact(key: &str, id: LineId, is_divider: bool) -> Option<Merge> {
    shared()
        .lock()
        .unwrap()
        .receive(key, id, is_divider, Instant::now())
}

/// Record the final identity of the incoming display after the counter suffix
/// has been appended to its text.
pub fn identify(key: &str, id: LineId) {
    shared().lock().unwrap().identify(key, id);
}

/// Reset repeat tracking, for example when the client enters another world.
pub fn clear() {
    shared().lock().unwrap().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(added: u64, tag: usize) -> LineId {
        LineId {
            added,
            spans: tag,
            source: tag * 2,
        }
    }

    fn final_id(id: LineId) -> LineId {
        LineId {
            added: id.added,
            spans: id.spans + 100_000,
            source: id.source + 100_000,
        }
    }

    fn receive(c: &mut Compactor, key: &str, id: LineId, now: Instant) -> Option<Merge> {
        let merge = c.receive(key, id, false, now);
        if merge.is_some() {
            c.identify(key, final_id(id));
        }
        merge
    }

    #[test]
    fn counter_matches_skysoft_gray_suffix_without_horizon_x() {
        assert_eq!(counter(2), " (2)");
        assert_eq!(counter(3), " (3)");
        assert_eq!(counter(12), " (12)");
    }

    #[test]
    fn canonical_key_json_parses_and_sorts_keys_without_sharing_json_types() {
        assert_eq!(
            canonical_key_json(r#"{"b":[{"y":1,"x":"text"}],"a":true}"#),
            canonical_key(&serde_json::json!({"a": true, "b": [{"x": "text", "y": 1}]}))
        );
        assert!(canonical_key_json("not json").starts_with('!'));
        assert_eq!(
            canonical_key_json(r#"{"text":"A","style":{"bold":true}}"#),
            canonical_key_json(r#"{"style":{"bold":true},"text":"A"}"#)
        );
    }

    #[test]
    fn canonical_key_sorts_nested_object_keys_and_keeps_types_apart() {
        let a = serde_json::json!({
            "b": [{"y": 1, "x": "text"}],
            "a": true,
        });
        let b = serde_json::json!({
            "a": true,
            "b": [{"x": "text", "y": 1}],
        });
        assert_eq!(canonical_key(&a), canonical_key(&b));
        assert_ne!(
            canonical_key(&serde_json::json!(1)),
            canonical_key(&serde_json::json!("1"))
        );
        assert_ne!(
            canonical_key(&serde_json::json!([1, 2])),
            canonical_key(&serde_json::json!([12]))
        );
    }

    #[test]
    fn counters_increment_and_five_intervening_messages_are_still_accepted() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let a1 = id(10, 1);
        let a2 = id(20, 2);
        assert_eq!(receive(&mut c, "A", a1, now), None);
        assert_eq!(
            receive(&mut c, "A", a2, now),
            Some(Merge {
                count: 2,
                remove: vec![a1],
            })
        );
        for i in 0..5 {
            assert_eq!(
                receive(
                    &mut c,
                    &format!("other-{i}"),
                    id(30 + i, 10 + i as usize),
                    now
                ),
                None
            );
        }
        let a3 = id(40, 3);
        assert_eq!(
            receive(&mut c, "A", a3, now),
            Some(Merge {
                count: 3,
                remove: vec![final_id(a2)],
            })
        );
        for i in 0..6 {
            receive(
                &mut c,
                &format!("fresh-{i}"),
                id(50 + i, 20 + i as usize),
                now,
            );
        }
        assert_eq!(receive(&mut c, "A", id(70, 4), now), None);
        let a5 = id(71, 5);
        assert_eq!(
            receive(&mut c, "A", a5, now),
            Some(Merge {
                count: 2,
                remove: vec![id(70, 4)],
            })
        );
    }

    #[test]
    fn timeout_is_since_last_occurrence_and_resets_only_past_sixty_seconds() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let a1 = id(10, 1);
        let a2 = id(20, 2);
        receive(&mut c, "A", a1, now);
        assert_eq!(
            receive(&mut c, "A", a2, now + Duration::from_secs(60)),
            Some(Merge {
                count: 2,
                remove: vec![a1],
            })
        );
        let a3 = id(30, 3);
        assert_eq!(
            receive(&mut c, "A", a3, now + Duration::from_secs(120)),
            Some(Merge {
                count: 3,
                remove: vec![final_id(a2)],
            })
        );
        assert_eq!(
            receive(&mut c, "A", id(40, 4), now + Duration::from_millis(180_001)),
            None
        );
        c.clear();
        assert_eq!(
            receive(&mut c, "A", id(50, 5), now + Duration::from_secs(181)),
            None
        );
    }

    #[test]
    fn component_keys_keep_different_styles_and_events_separate() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let plain = r#"{"text":"A"}"#;
        let bold = r#"{"text":"A","bold":true}"#;
        let click = r#"{"text":"A","click_event":{"action":"run_command","command":"/x"}}"#;
        assert_eq!(receive(&mut c, plain, id(1, 1), now), None);
        assert_eq!(receive(&mut c, bold, id(2, 2), now), None);
        assert_eq!(receive(&mut c, click, id(3, 3), now), None);
        assert_eq!(
            receive(&mut c, bold, id(4, 4), now),
            Some(Merge {
                count: 2,
                remove: vec![id(2, 2)],
            })
        );
        assert_eq!(
            receive(&mut c, plain, id(5, 5), now),
            Some(Merge {
                count: 2,
                remove: vec![id(1, 1)],
            })
        );
        assert_eq!(
            receive(&mut c, click, id(6, 6), now),
            Some(Merge {
                count: 2,
                remove: vec![id(3, 3)],
            })
        );
    }

    #[test]
    fn previous_display_tracks_each_replacement_independent_of_other_lines() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let a1 = id(1, 1);
        let a3 = id(3, 3);
        assert_eq!(receive(&mut c, "A", a1, now), None);
        assert_eq!(receive(&mut c, "B", id(2, 2), now), None);
        assert_eq!(
            receive(&mut c, "A", a3, now),
            Some(Merge {
                count: 2,
                remove: vec![a1],
            })
        );
        let a4 = id(4, 4);
        assert_eq!(
            receive(&mut c, "A", a4, now),
            Some(Merge {
                count: 3,
                remove: vec![final_id(a3)],
            })
        );
        assert_eq!(
            receive(&mut c, "B", id(5, 5), now),
            Some(Merge {
                count: 2,
                remove: vec![id(2, 2)],
            })
        );
        for i in 0..6 {
            receive(
                &mut c,
                &format!("gap-{i}"),
                id(10 + i, 10 + i as usize),
                now,
            );
        }
        assert_eq!(receive(&mut c, "A", id(20, 20), now), None);
        assert_eq!(
            receive(&mut c, "A", id(21, 21), now),
            Some(Merge {
                count: 2,
                remove: vec![id(20, 20)],
            })
        );
    }

    #[test]
    fn divider_block_attaches_open_and_close_dividers_to_the_block_message() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let d1 = id(1, 1);
        let m1 = id(2, 2);
        let d2 = id(3, 3);
        assert_eq!(c.receive("divider", d1, true, now), None);
        assert_eq!(receive(&mut c, "M", m1, now), None);
        assert_eq!(c.receive("divider", d2, true, now), None);
        let merged = receive(&mut c, "M", id(4, 4), now).unwrap();
        assert_eq!(merged.count, 2);
        assert!(merged.remove.contains(&m1));
        assert!(merged.remove.contains(&d1));
        assert!(merged.remove.contains(&d2));
        assert_eq!(merged.remove.len(), 3);
    }

    #[test]
    fn divider_block_requires_a_message_between_and_times_out_after_five_seconds() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let d1 = id(1, 1);
        let d2 = id(2, 2);
        let m1 = id(3, 3);
        assert_eq!(c.receive("divider", d1, true, now), None);
        assert_eq!(c.receive("divider", d2, true, now), None);
        assert_eq!(receive(&mut c, "M", m1, now), None);
        let merged = receive(&mut c, "M", id(4, 4), now).unwrap();
        assert_eq!(merged.remove, vec![m1]);

        let mut c = Compactor::default();
        let d1 = id(1, 1);
        let m1 = id(2, 2);
        let d2 = id(3, 3);
        assert_eq!(c.receive("divider", d1, true, now), None);
        assert_eq!(receive(&mut c, "M", m1, now), None);
        assert_eq!(
            c.receive("divider", d2, true, now + Duration::from_millis(5000)),
            None
        );
        let merged = receive(&mut c, "M", id(4, 4), now + Duration::from_millis(5000)).unwrap();
        assert_eq!(merged.remove, vec![m1]);
    }

    #[test]
    fn divider_block_attaches_edges_separately_and_keeps_repeat_members() {
        let now = Instant::now();
        let mut c = Compactor::default();
        let d1 = id(1, 1);
        let m1 = id(2, 2);
        let m2 = id(3, 3);
        let d2 = id(4, 4);
        assert_eq!(c.receive("divider", d1, true, now), None);
        assert_eq!(receive(&mut c, "M1", m1, now), None);
        assert_eq!(receive(&mut c, "M2", m2, now), None);
        assert_eq!(c.receive("divider", d2, true, now), None);
        let merged = receive(&mut c, "M1", id(5, 5), now).unwrap();
        assert_eq!(merged.remove, vec![m1, d1]);
        let merged = receive(&mut c, "M2", id(6, 6), now).unwrap();
        assert_eq!(merged.remove, vec![m2, d2]);

        // A message repeated while its block is open is appended to the block
        // again; both dividers attach to the same entry.
        let mut c = Compactor::default();
        let d1 = id(1, 1);
        let m1 = id(2, 2);
        let m1_repeat = id(3, 3);
        let d2 = id(4, 4);
        assert_eq!(c.receive("divider", d1, true, now), None);
        assert_eq!(receive(&mut c, "M", m1, now), None);
        let merged = receive(&mut c, "M", m1_repeat, now).unwrap();
        assert_eq!(merged.remove, vec![m1]);
        assert_eq!(c.receive("divider", d2, true, now), None);
        let merged = receive(&mut c, "M", id(5, 5), now).unwrap();
        assert_eq!(merged.remove, vec![final_id(m1_repeat), d1, d2]);
    }

    #[test]
    fn divider_never_repeats_and_stale_entry_tokens_do_not_receive_dividers() {
        let now = Instant::now();
        let mut c = Compactor::default();
        for n in 0..2u64 {
            assert_eq!(
                c.receive("divider", id(n + 1, n as usize + 1), true, now),
                None
            );
        }
        assert!(c.entries.is_empty());
        assert!(c.divider_block.is_none());

        let d1 = id(1, 1);
        let old_m1 = id(2, 2);
        assert_eq!(c.receive("divider", d1, true, now), None);
        assert_eq!(receive(&mut c, "M1", old_m1, now), None);
        // Six intervening messages prune the old M1 entry while the divider
        // block still holds its old token.
        for i in 0..6u64 {
            assert_eq!(
                receive(
                    &mut c,
                    &format!("gap-{i}"),
                    id(10 + i, 10 + i as usize),
                    now
                ),
                None
            );
        }
        let new_m1 = id(30, 30);
        assert_eq!(receive(&mut c, "M1", new_m1, now), None);
        let d2 = id(31, 31);
        assert_eq!(c.receive("divider", d2, true, now), None);
        let merged = receive(&mut c, "M1", id(32, 32), now).unwrap();
        assert_eq!(merged.count, 2);
        assert_eq!(merged.remove, vec![new_m1, d2]);
    }
}
