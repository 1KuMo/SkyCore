// SPDX-License-Identifier: LGPL-3.0-only
//! Native adaptation of Skysoft 0.1.33 TooltipPanSession/TooltipPanFrame.
#[derive(Default)]
pub struct Pan {
    key: Option<u64>,
    target: [f32; 2],
    current: [f32; 2],
    low: [f32; 2],
    high: [f32; 2],
}

pub fn translated_box(origin: [f32; 2], size: [f32; 2], offset: [f32; 2]) -> [f32; 4] {
    [
        origin[0] + offset[0].round(),
        origin[1] + offset[1].round(),
        size[0],
        size[1],
    ]
}

impl Pan {
    pub fn observe(&mut self, key: u64, origin: [f32; 2], size: [f32; 2], screen: [f32; 2]) {
        let fresh = self.key != Some(key);
        for axis in 0..2 {
            let a = 4.0 - origin[axis];
            let b = screen[axis] - 4.0 - size[axis] - origin[axis];
            self.low[axis] = a.min(b);
            self.high[axis] = a.max(b);
        }
        if fresh {
            self.key = Some(key);
            self.target = [0.0; 2];
            self.current = [0.0; 2];
            if size[1] > screen[1] - 8.0 {
                self.target[1] = 4.0 - origin[1];
                self.current[1] = self.target[1];
            }
        }
        self.clamp();
    }

    fn clamp(&mut self) {
        for axis in 0..2 {
            self.target[axis] = self.target[axis].clamp(self.low[axis], self.high[axis]);
            self.current[axis] = self.current[axis].clamp(self.low[axis], self.high[axis]);
        }
    }

    pub fn scroll(&mut self, scroll: [f32; 2], horizontal: bool) {
        let delta = if horizontal {
            [scroll[0] + scroll[1], 0.0]
        } else {
            scroll
        };
        for (axis, delta) in delta.into_iter().enumerate() {
            if delta.is_finite() {
                self.target[axis] += delta * 10.0;
            }
        }
        self.clamp();
    }

    pub fn advance(&mut self, dt: f32) -> [f32; 2] {
        let amount = 1.0 - (-dt.clamp(0.0, 0.1) / 0.05).exp();
        for axis in 0..2 {
            self.current[axis] += (self.target[axis] - self.current[axis]) * amount;
            if (self.target[axis] - self.current[axis]).abs() < 0.05 {
                self.current[axis] = self.target[axis];
            }
        }
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_translates_the_whole_block_without_reclamping_it() {
        assert_eq!(
            translated_box([20.0, -103.0], [100.0, 300.0], [0.0, 107.0]),
            [20.0, 4.0, 100.0, 300.0]
        );
        assert_eq!(
            translated_box([20.0, -103.0], [100.0, 300.0], [0.0, 57.0]),
            [20.0, -46.0, 100.0, 300.0]
        );
    }

    #[test]
    fn tall_tooltips_start_at_top_and_scroll_to_bottom_with_bounds() {
        let mut pan = Pan::default();
        pan.observe(1, [50.0, -103.0], [100.0, 300.0], [400.0, 200.0]);
        assert_eq!(pan.advance(0.1)[1], 107.0);
        pan.scroll([0.0, -100.0], false);
        for _ in 0..20 {
            pan.advance(0.1);
        }
        assert_eq!(pan.advance(0.1)[1], -1.0);
        pan.scroll([0.0, 100.0], false);
        for _ in 0..20 {
            pan.advance(0.1);
        }
        assert_eq!(pan.advance(0.1)[1], 107.0);
    }

    #[test]
    fn changing_items_resets_scroll_and_same_item_preserves_it() {
        let mut pan = Pan::default();
        let observe =
            |p: &mut Pan, key| p.observe(key, [50.0, -103.0], [100.0, 300.0], [400.0, 200.0]);
        observe(&mut pan, 1);
        pan.scroll([0.0, -5.0], false);
        for _ in 0..20 {
            pan.advance(0.1);
        }
        observe(&mut pan, 1);
        assert_eq!(pan.advance(0.1)[1], 57.0);
        observe(&mut pan, 2);
        assert_eq!(pan.advance(0.1)[1], 107.0);
    }
}
