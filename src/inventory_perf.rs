//! Derived slot state and opt-in CPU timings for inventory render passes.

use crate::{economy, valuation};
use mod_api::{ItemStack, Text};
use std::{cell::RefCell, sync::OnceLock, time::Instant};

pub(super) struct Slots<T, S = ItemStack>(Vec<Option<(S, T)>>);

impl<T, S> Default for Slots<T, S> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T, S: PartialEq> Slots<T, S> {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn observe(
        &mut self,
        index: usize,
        stack: Option<S>,
        derive: impl FnOnce(&S) -> T,
    ) -> Option<&T> {
        if self.0.len() <= index {
            self.0.resize_with(index + 1, || None);
        }
        let cached = &mut self.0[index];
        if cached.as_ref().map(|(previous, _)| previous) != stack.as_ref() {
            *cached = stack.map(|stack| {
                let derived = derive(&stack);
                (stack, derived)
            });
        }
        cached.as_ref().map(|(_, derived)| derived)
    }
}

#[derive(Default)]
pub(super) struct HoverPrices {
    stack: Option<ItemStack>,
    market: (u64, [bool; 3]),
    options: [bool; 3],
    lines: Vec<(Text, u32)>,
}

impl HoverPrices {
    pub(super) fn lines(
        &mut self,
        stack: &ItemStack,
        market: &economy::Market,
        settings: &economy::Settings,
    ) -> &[(Text, u32)] {
        let stamp = market.price_stamp();
        let options = [settings.npc, settings.bazaar_sell, settings.bazaar_buy];
        if self.stack.as_ref() == Some(stack) && self.market == stamp && self.options == options {
            return &self.lines;
        }
        self.stack = Some(stack.clone());
        self.market = stamp;
        self.options = options;
        self.lines.clear();
        let data = economy::custom_data(stack);
        let Some(id) = economy::api_id_json(&data) else {
            return &self.lines;
        };
        let mut lines = market.price_lines(&id, stack.count(), settings);
        if !market.bazaar.contains_key(&id) {
            let estimate = valuation::estimate(market, &data, stack.count());
            if estimate.total > 0.0 {
                let suffix = if estimate.missing.is_empty() {
                    ""
                } else {
                    " (partial)"
                };
                lines.push(format!(
                    "§6Est. Item Value: §e{} Coins{suffix}",
                    economy::coins(estimate.total)
                ));
            }
        }
        if !lines.is_empty() {
            self.lines.push((Text::literal(""), u32::MAX));
            self.lines.extend(
                lines
                    .into_iter()
                    .map(|line| (Text::literal(line), u32::MAX)),
            );
        }
        &self.lines
    }
}

#[derive(Clone, Copy)]
pub(super) enum Pass {
    Pre,
    Foreground,
    Post,
    Slots,
    Storage,
    Economy,
    EconomyTooltip,
    Catalogue,
    Tooltip,
    Hud,
}

const LABELS: [&str; 10] = [
    "pre",
    "foreground",
    "post",
    "slots",
    "storage",
    "economy",
    "price_tooltip",
    "item_list",
    "tooltip",
    "hud",
];
const WINDOW: u64 = 240;

#[derive(Default)]
struct Measurements {
    frames: u64,
    total_ns: [u64; LABELS.len()],
    max_ns: [u64; LABELS.len()],
    current_ns: [u64; LABELS.len()],
}

thread_local! {
    static MEASUREMENTS: RefCell<Measurements> = RefCell::new(Measurements::default());
}

pub(super) struct Sample(Pass, Option<Instant>);

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SKYCORE_INVENTORY_PROFILE").is_some_and(|v| v == "1"))
}

impl Sample {
    pub(super) fn start(pass: Pass, inventory: bool) -> Self {
        Self(pass, (inventory && enabled()).then(Instant::now))
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        let Some(started) = self.1 else { return };
        let ns = started.elapsed().as_nanos() as u64;
        MEASUREMENTS.with(|measurements| {
            let mut m = measurements.borrow_mut();
            m.current_ns[self.0 as usize] += ns;
            if matches!(self.0, Pass::Post) {
                for i in 0..LABELS.len() {
                    m.total_ns[i] += m.current_ns[i];
                    m.max_ns[i] = m.max_ns[i].max(m.current_ns[i]);
                }
                m.current_ns.fill(0);
                m.frames += 1;
                if m.frames == WINDOW {
                    use std::fmt::Write as _;
                    let mut line = String::new();
                    for (i, label) in LABELS.iter().enumerate() {
                        let _ = write!(
                            line,
                            " {label}={:.1}/{:.1}",
                            m.total_ns[i] as f64 / (1000.0 * WINDOW as f64),
                            m.max_ns[i] as f64 / 1000.0
                        );
                    }
                    eprintln!(
                        "skycore inventory {WINDOW} frames CPU µs/frame avg/max (nested):{line}"
                    );
                    *m = Measurements::default();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_recomputes_only_after_change_clear_or_removal() {
        let stack = ("minecraft:stone", 1);
        let mut slots = Slots::default();
        assert_eq!(slots.observe(2, Some(stack), |_| true), Some(&true));
        assert_eq!(
            slots.observe(2, Some(stack), |_| panic!("cache miss")),
            Some(&true)
        );
        let changed = ("minecraft:stone", 2);
        assert_eq!(slots.observe(2, Some(changed), |_| false), Some(&false));
        assert_eq!(slots.observe(2, None, |_| unreachable!()), None);
        assert_eq!(slots.observe(2, Some(stack), |_| false), Some(&false));
        slots.clear();
        assert_eq!(slots.observe(2, Some(stack), |_| true), Some(&true));
    }
}
