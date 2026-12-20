//! Focused menus, inventory and other screens run without the frame limiter.
//! 260 is Horizon's "unlimited" framerate-limit sentinel.
use std::sync::atomic::{AtomicBool, Ordering};
const UNLIMITED: i32 = 260;
static ENABLED: AtomicBool = AtomicBool::new(true);
pub fn configure(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}
pub fn override_limit(focused: bool, minimized: bool, menu: bool) -> Option<i32> {
    decide(ENABLED.load(Ordering::Relaxed), focused, minimized, menu)
}
fn decide(enabled: bool, focused: bool, minimized: bool, menu: bool) -> Option<i32> {
    (enabled && focused && !minimized && menu).then_some(UNLIMITED)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focused_menus_are_unlimited_but_background_and_gameplay_are_untouched() {
        assert_eq!(decide(true, true, false, true), Some(260));
        assert_eq!(decide(true, true, false, false), None);
        assert_eq!(decide(true, false, false, true), None);
        assert_eq!(decide(true, true, true, true), None);
        assert_eq!(decide(false, true, false, true), None);
    }
}
