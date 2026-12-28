// SPDX-License-Identifier: LGPL-3.0-only
//! SkySoft's percentage scale for GUI player heads.
use std::sync::atomic::{AtomicU32, Ordering};

static PERCENT: AtomicU32 = AtomicU32::new(110);

pub fn configure(value: &serde_json::Value) {
    let percent = value["percent"].as_u64().unwrap_or(110).clamp(50, 200);
    let enabled = value["enabled"].as_bool().unwrap_or(true);
    PERCENT.store(
        if enabled { percent as u32 } else { 100 },
        Ordering::Relaxed,
    );
}

pub fn scale() -> f32 {
    PERCENT.load(Ordering::Relaxed) as f32 / 100.0
}
