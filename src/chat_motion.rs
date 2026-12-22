//! SkySoft ChatMotionProfile and its monotonic arrival clock.
use std::{
    sync::{Mutex, OnceLock},
    time::Instant,
};

#[derive(Clone, Copy)]
pub struct Settings {
    pub messages: bool,
    pub input: bool,
    pub hide_indicator: bool,
    pub message_ms: i32,
    pub input_ms: i32,
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();
static ARRIVAL: Mutex<Option<Instant>> = Mutex::new(None);
static INPUT_FRAME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_input_frame(offset: f32) {
    INPUT_FRAME.store(offset.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn input_frame() -> f32 {
    f32::from_bits(INPUT_FRAME.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn configure(config: &serde_json::Value) {
    let c = &config["chat"]["smoothChat"];
    SETTINGS.get_or_init(|| Settings {
        messages: c["animateMessages"].as_bool().unwrap_or(false),
        input: c["animateChatOpen"].as_bool().unwrap_or(false),
        hide_indicator: c["details"]["hideMessageIndicator"]
            .as_bool()
            .unwrap_or(false),
        message_ms: c["settings"]["messageAnimationDuration"]
            .as_i64()
            .unwrap_or(150)
            .clamp(10, 300) as i32,
        input_ms: c["settings"]["chatOpenAnimationDuration"]
            .as_i64()
            .unwrap_or(170)
            .clamp(10, 700) as i32,
    });
}

pub fn settings() -> Option<Settings> {
    SETTINGS
        .get()
        .copied()
        .filter(|_| crate::skysoft_hud::chat_tools(crate::skysoft_hud::CHAT_MOTION))
}

pub fn arrived() {
    *ARRIVAL.lock().unwrap() = Some(Instant::now());
}

fn settle(progress: f32, response: f64) -> f64 {
    let t = f64::from(progress.clamp(0.0, 1.0));
    if t == 0.0 {
        return 1.0;
    }
    if t == 1.0 {
        return 0.0;
    }
    let end = (1.0 + response) * (-response).exp();
    (((1.0 + response * t) * (-response * t).exp() - end) / (1.0 - end)).clamp(0.0, 1.0)
}

pub fn message_displacement(line_height: i32, progress: f32) -> f32 {
    (f64::from(line_height) * 0.72 * settle(progress, 7.25)) as f32
}

pub fn input_displacement(height: i32, progress: f32) -> f32 {
    ((f64::from(height) * 0.018).clamp(5.0, 9.0) * settle(progress, 6.0)) as f32
}

pub fn message_offset(line_height: i32, scrolled: bool) -> f32 {
    let Some(s) = settings().filter(|s| s.messages && !scrolled) else {
        return 0.0;
    };
    let Some(at) = *ARRIVAL.lock().unwrap() else {
        return 0.0;
    };
    let progress = at.elapsed().as_nanos() as f32 / (s.message_ms as f32 * 1_000_000.0);
    message_displacement(line_height, progress)
}

pub fn input_offset(height: i32, elapsed_ms: f32) -> f32 {
    let Some(s) = settings().filter(|s| s.input) else {
        return 0.0;
    };
    input_displacement(height, elapsed_ms / s.input_ms as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn critically_damped_travel_matches_skysoft_endpoints_and_reference_samples() {
        assert_eq!(message_displacement(9, 0.0), 6.48);
        assert_eq!(message_displacement(9, 1.0), 0.0);
        // tools/SkysoftChatMotionOracle.java, installed SkySoft 0.1.33.
        for (t, message, input) in [
            (0.25, 2.954493761, 4.950158596),
            (0.5, 0.765190721, 1.665064096),
            (0.75, 0.144354507, 0.400686353),
        ] {
            assert!((message_displacement(9, t) - message).abs() < 0.00001);
            assert!((input_displacement(500, t) - input).abs() < 0.00001);
        }
        assert_eq!(input_displacement(240, 0.0), 5.0);
        assert_eq!(input_displacement(1080, 0.0), 9.0);
        assert_eq!(input_displacement(240, 2.0), 0.0);
    }
}
