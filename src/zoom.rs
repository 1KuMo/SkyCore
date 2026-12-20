// SPDX-License-Identifier: GPL-3.0-only
//! Hold-to-zoom policy. Projection and smooth camera transitions stay in Horizon.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(true);
static FACTOR: AtomicU32 = AtomicU32::new(4.0_f32.to_bits());

pub fn configure(enabled: bool, factor: f32) {
    FACTOR.store(normalized(factor).to_bits(), Ordering::Relaxed);
    ENABLED.store(enabled, Ordering::Relaxed);
}

fn normalized(factor: f32) -> f32 {
    if factor.is_finite() {
        factor.clamp(1.5, 10.0)
    } else {
        4.0
    }
}

fn decide(enabled: bool, held: bool, factor: f32) -> Option<f32> {
    (enabled && held).then(|| normalized(factor))
}

pub fn factor(held: bool) -> Option<f32> {
    decide(
        ENABLED.load(Ordering::Relaxed),
        held,
        f32::from_bits(FACTOR.load(Ordering::Relaxed)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_only_applies_while_enabled_and_held() {
        assert_eq!(decide(true, true, 4.0), Some(4.0));
        assert_eq!(decide(true, false, 4.0), None);
        assert_eq!(decide(false, true, 4.0), None);
    }
    #[test]
    fn invalid_or_extreme_factors_cannot_break_projection() {
        assert_eq!(decide(true, true, f32::NAN), Some(4.0));
        assert_eq!(decide(true, true, f32::INFINITY), Some(4.0));
        assert_eq!(decide(true, true, -2.0), Some(1.5));
        assert_eq!(decide(true, true, 1000.0), Some(10.0));
    }
}
