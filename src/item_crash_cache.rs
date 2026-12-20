// SPDX-License-Identifier: GPL-3.0-only
//! Bounded diagnostic-text cache for immutable, copy-on-write item components.
//! Keep the Arc, not just its address: allocation reuse must never return another
//! item's crash details. Callers must not use this with interior-mutable values.
use std::{collections::VecDeque, fmt::Debug, sync::Arc};

const MAX_ENTRIES: usize = 128;
const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;

struct Entry<T> {
    value: Arc<T>,
    text: String,
}

pub struct ComponentDebugCache<T> {
    entries: VecDeque<Entry<T>>,
    text_bytes: usize,
    max_entries: usize,
    max_text_bytes: usize,
}

impl<T> Default for ComponentDebugCache<T> {
    fn default() -> Self {
        Self::with_limits(MAX_ENTRIES, MAX_TEXT_BYTES)
    }
}

impl<T> ComponentDebugCache<T> {
    fn with_limits(max_entries: usize, max_text_bytes: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            text_bytes: 0,
            max_entries,
            max_text_bytes,
        }
    }
}

impl<T: Debug> ComponentDebugCache<T> {
    pub fn format(&mut self, value: &Arc<T>) -> String {
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| Arc::ptr_eq(&entry.value, value))
        {
            let entry = self.entries.remove(index).unwrap();
            let text = entry.text.clone();
            self.entries.push_back(entry);
            return text;
        }
        let text = format!("{value:?}");
        if self.max_entries == 0 || text.len() > self.max_text_bytes {
            return text;
        }
        let cached = text.clone();
        let bytes = cached.capacity();
        // Oversized objects still get their complete diagnostic, not truncation.
        if self.max_entries == 0 || bytes > self.max_text_bytes {
            return text;
        }
        while self.entries.len() >= self.max_entries
            || self.text_bytes > self.max_text_bytes - bytes
        {
            let Some(entry) = self.entries.pop_front() else {
                break;
            };
            self.text_bytes -= entry.text.capacity();
        }
        self.text_bytes += bytes;
        self.entries.push_back(Entry {
            value: Arc::clone(value),
            text: cached,
        });
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fmt::{self, Formatter},
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Counted(Arc<AtomicUsize>);
    impl Debug for Counted {
        fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
            self.0.fetch_add(1, Ordering::Relaxed);
            out.write_str("components")
        }
    }

    #[test]
    fn repeated_draws_reuse_the_complete_diagnostic() {
        let calls = Arc::new(AtomicUsize::new(0));
        let value = Arc::new(Counted(Arc::clone(&calls)));
        let mut cache = ComponentDebugCache::default();
        assert_eq!(cache.format(&value), "components");
        assert_eq!(cache.format(&value), "components");
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn copy_on_write_and_replacement_do_not_reuse_stale_details() {
        let mut value = Arc::new(vec![1, 2]);
        let mut cache = ComponentDebugCache::default();
        assert_eq!(cache.format(&value), "[1, 2]");
        Arc::make_mut(&mut value).push(3);
        assert_eq!(cache.format(&value), "[1, 2, 3]");
        let replacement = Arc::new(vec![9]);
        assert_eq!(cache.format(&replacement), "[9]");
    }

    #[test]
    fn eviction_releases_old_components_and_keeps_recent_ones() {
        let a = Arc::new(vec![1]);
        let b = Arc::new(vec![2]);
        let c = Arc::new(vec![3]);
        let mut cache = ComponentDebugCache::with_limits(2, 1024);
        cache.format(&a);
        cache.format(&b);
        cache.format(&a);
        cache.format(&c);
        assert_eq!(Arc::strong_count(&a), 2);
        assert_eq!(Arc::strong_count(&b), 1);
        assert_eq!(Arc::strong_count(&c), 2);
    }

    #[test]
    fn text_budget_evicts_and_oversized_details_are_not_retained() {
        let a = Arc::new("aaaa".to_owned());
        let b = Arc::new("bbbb".to_owned());
        let large = Arc::new("x".repeat(100));
        let mut cache = ComponentDebugCache::with_limits(128, 10);
        assert_eq!(cache.format(&a), "\"aaaa\"");
        assert_eq!(cache.format(&b), "\"bbbb\"");
        assert_eq!(Arc::strong_count(&a), 1);
        assert_eq!(cache.format(&large), format!("{large:?}"));
        assert_eq!(Arc::strong_count(&large), 1);
        assert!(cache.text_bytes <= 10);
    }
}
