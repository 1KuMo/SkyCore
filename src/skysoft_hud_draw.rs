//! Adapt SkySoft's persistent local pose to DrawContext's per-call poses.
use mod_api::client::hud_layout::PoseOp;
use mod_api::{
    DrawContext, GuiDraw, GuiEntityLook, GuiEntityView, GuiPlayerProfile, GuiPlayerProfileError,
    ItemStack, Text,
};

pub struct HudDraw<'a> {
    inner: &'a mut dyn DrawContext,
    at: [f32; 2],
    scale: f32,
    stack: Vec<([f32; 2], f32)>,
}
impl<'a> HudDraw<'a> {
    pub fn new(inner: &'a mut dyn DrawContext) -> Self {
        Self {
            inner,
            at: [0.0; 2],
            scale: 1.0,
            stack: Vec::new(),
        }
    }
    fn point(&self, p: [f32; 2]) -> [f32; 2] {
        [
            self.at[0] + p[0] * self.scale,
            self.at[1] + p[1] * self.scale,
        ]
    }
}
impl DrawContext for HudDraw<'_> {
    fn size(&self) -> [f32; 2] {
        self.inner.size()
    }
    fn text_width(&self, text: &str) -> f32 {
        self.inner.text_width(text)
    }
    fn fill(&mut self, r: [f32; 4], argb: u32) {
        let p = self.point([r[0], r[1]]);
        self.inner
            .fill([p[0], p[1], r[2] * self.scale, r[3] * self.scale], argb);
    }
    fn item_stack(&mut self, item: &ItemStack, at: [f32; 2], size: f32) -> bool {
        self.inner
            .item_stack(item, self.point(at), size * self.scale)
    }
    fn gui_nine_slice(&mut self, sprite: &str, [x, y, w, h]: [f32; 4], color: u32) {
        let [x, y] = self.point([x, y]);
        self.inner
            .gui_nine_slice(sprite, [x, y, w * self.scale, h * self.scale], color);
    }
    fn push_clip(&mut self, [x, y, w, h]: [f32; 4]) -> Result<(), mod_api::GuiClipRefusal> {
        let [x, y] = self.point([x, y]);
        self.inner.push_clip([x, y, w * self.scale, h * self.scale])
    }
    fn pop_clip(&mut self) -> Result<(), mod_api::GuiClipRefusal> {
        self.inner.pop_clip()
    }
    fn player_profile(
        &mut self,
        profile: &GuiPlayerProfile,
        mut view: GuiEntityView,
    ) -> Result<(), GuiPlayerProfileError> {
        let [x0, y0, x1, y1] = view.rect;
        let [x0, y0] = self.point([x0, y0]);
        let [x1, y1] = self.point([x1, y1]);
        view.rect = [x0, y0, x1, y1];
        view.size *= self.scale;
        if let GuiEntityLook::At(point) = &mut view.look {
            *point = self.point(*point);
        }
        self.inner.player_profile(profile, view)
    }
    fn text(&mut self, text: &str, at: [f32; 2], color: u32, shadow: bool) {
        let _ = self.gui_paint(&[GuiDraw::Text {
            text: Text::literal(text),
            x: at[0].round() as i32,
            y: at[1].round() as i32,
            color,
            shadow,
        }]);
    }
    fn gui_paint(&mut self, draws: &[GuiDraw]) -> Result<(), mod_api::text::TextFormError> {
        if let [GuiDraw::Push(ops)] = draws {
            self.stack.push((self.at, self.scale));
            for op in ops {
                match *op {
                    PoseOp::Translate(x, y) => self.at = self.point([x, y]),
                    PoseOp::Scale(x, y) => {
                        debug_assert_eq!(x, y, "SkySoft HUD uses uniform scaling");
                        self.scale *= x;
                    }
                    _ => unreachable!("SkySoft HUD only translates and uniformly scales"),
                }
            }
            return Ok(());
        }
        if let [GuiDraw::Pop] = draws {
            (self.at, self.scale) = self.stack.pop().expect("balanced SkySoft HUD pose");
            return Ok(());
        }
        let mut commands = Vec::with_capacity(draws.len() + 2);
        commands.push(GuiDraw::Push(vec![
            PoseOp::Translate(self.at[0], self.at[1]),
            PoseOp::Scale(self.scale, self.scale),
        ]));
        commands.extend_from_slice(draws);
        commands.push(GuiDraw::Pop);
        self.inner.gui_paint(&commands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Capture {
        rects: Vec<[f32; 4]>,
        paints: Vec<Vec<GuiDraw>>,
    }
    impl DrawContext for Capture {
        fn fill(&mut self, r: [f32; 4], _: u32) {
            self.rects.push(r);
        }
        fn gui_paint(&mut self, calls: &[GuiDraw]) -> Result<(), mod_api::text::TextFormError> {
            self.paints.push(calls.to_vec());
            Ok(())
        }
    }
    #[test]
    fn pose_applies_to_rectangles_and_each_extraction_buffer_and_restores() {
        let mut capture = Capture::default();
        {
            let mut draw = HudDraw::new(&mut capture);
            crate::skysoft_hud::push(&mut draw, [80.0, 40.0], 2.0);
            draw.fill([1.0, 2.0, 3.0, 4.0], 0);
            draw.text("test", [0.0; 2], 0xffffffff, true);
            crate::skysoft_hud::push(&mut draw, [5.0, 6.0], 0.5);
            draw.fill([1.0, 2.0, 3.0, 4.0], 0);
            crate::skysoft_hud::pop(&mut draw);
            crate::skysoft_hud::pop(&mut draw);
            draw.fill([1.0, 2.0, 3.0, 4.0], 0);
        }
        assert_eq!(
            capture.rects,
            vec![
                [82.0, 44.0, 6.0, 8.0],
                [91.0, 54.0, 3.0, 4.0],
                [1.0, 2.0, 3.0, 4.0]
            ]
        );
        assert!(matches!(&capture.paints[0][0], GuiDraw::Push(ops)
            if matches!(ops[0], PoseOp::Translate(80.0,40.0)) && matches!(ops[1], PoseOp::Scale(2.0,2.0))));
        assert!(matches!(capture.paints[0].last(), Some(GuiDraw::Pop)));
    }
}
