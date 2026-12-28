//! The user's current EntityCrosshair 2.5.0 canvas, shared by both target modes.
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(true);

pub(super) fn configure(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

// Half-open runs of opaque white pixels from the 15×15 canvas. The reference
// centers the 80%-scaled canvas at (-6,-6) relative to the GUI midpoint.
pub fn runs() -> impl Iterator<Item = [f32; 4]> {
    [
        (7, 3, 1),
        (4, 4, 2),
        (7, 4, 1),
        (9, 4, 2),
        (4, 5, 1),
        (7, 5, 1),
        (10, 5, 1),
        (3, 7, 3),
        (7, 7, 1),
        (9, 7, 3),
        (4, 9, 1),
        (7, 9, 1),
        (10, 9, 1),
        (4, 10, 2),
        (7, 10, 1),
        (9, 10, 2),
        (7, 11, 1),
    ]
    .into_iter()
    .map(|(x, y, w)| {
        [
            x as f32 * 0.8 - 6.0,
            y as f32 * 0.8 - 6.0,
            w as f32 * 0.8,
            0.8,
        ]
    })
}
