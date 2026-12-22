//! Focused menus, inventory and other screens run without the frame limiter.
//! 260 is Horizon's "unlimited" framerate-limit sentinel.
use std::sync::atomic::{AtomicBool, Ordering};
const UNLIMITED: i32 = 260;
static ENABLED: AtomicBool = AtomicBool::new(true);
pub fn configure(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}
pub fn override_limit(
    focused: bool,
    menu: bool,
    is_minimized: impl FnOnce() -> bool,
) -> Option<i32> {
    decide(ENABLED.load(Ordering::Relaxed), focused, menu, is_minimized)
}
fn decide(
    enabled: bool,
    focused: bool,
    menu: bool,
    is_minimized: impl FnOnce() -> bool,
) -> Option<i32> {
    (enabled && focused && menu && !is_minimized()).then_some(UNLIMITED)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focused_menus_are_unlimited_but_background_and_gameplay_are_untouched() {
        assert_eq!(decide(true, true, true, || false), Some(260));
        assert_eq!(decide(true, true, true, || true), None);
        let no_query = || panic!("native window query for an ineligible frame");
        assert_eq!(decide(true, true, false, no_query), None);
        assert_eq!(decide(true, false, true, no_query), None);
        assert_eq!(decide(false, true, true, no_query), None);
    }
}
