// SPDX-License-Identifier: LGPL-3.0-or-later
//! Stella 1.0.7 LuminaShapeRenderer/LuminaFont geometry, adapted to Horizon.
//! Native bridge retains vertex colours, fractional positions and linear font
//! sampling; DrawContext::fill cannot express these meshes faithfully.
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const PURPLE: u32 = 0xff865dd4;
pub const MAUVE: u32 = 0xffcba6f7;
pub const CRUST: u32 = 0xff11111b;
pub const MANTLE: u32 = 0xff181825;
pub const TEXT: u32 = 0xffcdd6f4;
pub const SUBTEXT: u32 = 0xffbac2de;
pub const OVERLAY: u32 = 0xff6c7086;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect(pub f32, pub f32, pub f32, pub f32);
impl Rect {
    pub fn contains(self, p: [f32; 2]) -> bool {
        p[0] >= self.0 && p[0] <= self.0 + self.2 && p[1] >= self.1 && p[1] <= self.1 + self.3
    }
    pub fn intersection(self, b: Self) -> Self {
        let x = self.0.max(b.0);
        let y = self.1.max(b.1);
        Self(
            x,
            y,
            (self.0 + self.2).min(b.0 + b.2).sub(x).max(0.0),
            (self.1 + self.3).min(b.1 + b.3).sub(y).max(0.0),
        )
    }
    pub fn array(self) -> [f32; 4] {
        [self.0, self.1, self.2, self.3]
    }
}
use std::ops::Sub;

pub enum Command {
    Mesh {
        points: [[f32; 2]; 4],
        colors: [u32; 4],
        clip: Rect,
    },
    Image {
        name: &'static str,
        dest: Rect,
        uv: [f32; 4],
        color: u32,
        clip: Rect,
    },
    VanillaText {
        text: String,
        at: [f32; 2],
        color: u32,
        clip: Rect,
    },
}
pub struct Frame {
    pub gui: [f32; 2],
    pub commands: Vec<Command>,
    at: Instant,
}
static FRAME: Mutex<Option<Frame>> = Mutex::new(None);
static METRICS: Mutex<([u32; 2], [f32; 2])> = Mutex::new(([1920, 1080], [640.0, 360.0]));
pub fn metrics(raw: [u32; 2], gui: [f32; 2]) {
    *METRICS.lock().unwrap() = (raw, gui);
}
pub fn viewport() -> ([f32; 2], f32, f32) {
    let (raw, gui) = *METRICS.lock().unwrap();
    let gui_scale = raw[0] as f32 / gui[0].max(1.0);
    let ui_scale = (raw[0] as f32 / 1920.0)
        .min(raw[1] as f32 / 1080.0)
        .max(0.5);
    (gui, ui_scale / gui_scale, gui_scale)
}
pub fn publish(p: Paint) {
    *FRAME.lock().unwrap() = Some(Frame {
        gui: p.gui,
        commands: p.commands,
        at: Instant::now(),
    });
}
pub fn clear() {
    *FRAME.lock().unwrap() = None;
}
pub fn take(gui: [f32; 2]) -> Option<Frame> {
    FRAME
        .lock()
        .unwrap()
        .take()
        .filter(|f| f.gui == gui && f.at.elapsed() < Duration::from_millis(250))
}

pub struct Paint {
    gui: [f32; 2],
    pub scale: f32,
    pub physical_scale: f32,
    pub commands: Vec<Command>,
    pub clip: Rect,
}
impl Paint {
    pub fn new(gui: [f32; 2], scale: f32, physical_scale: f32) -> Self {
        Self {
            gui,
            scale,
            physical_scale,
            commands: Vec::new(),
            clip: Rect(0.0, 0.0, gui[0] / scale, gui[1] / scale),
        }
    }
    fn screen_rect(&self, r: Rect) -> Rect {
        Rect(
            r.0 * self.scale,
            r.1 * self.scale,
            r.2 * self.scale,
            r.3 * self.scale,
        )
    }
    pub fn native_text(&mut self, text: &str, at: [f32; 2], color: u32) {
        self.commands.push(Command::VanillaText {
            text: text.into(),
            at,
            color,
            clip: self.screen_rect(self.clip),
        });
    }
    fn tri(&mut self, p: [[f32; 2]; 3], c: [u32; 3]) {
        self.commands.push(Command::Mesh {
            points: [p[0], p[1], p[2], p[2]].map(|p| [p[0] * self.scale, p[1] * self.scale]),
            colors: [c[0], c[1], c[2], c[2]],
            clip: self.screen_rect(self.clip),
        });
    }
    pub fn image(&mut self, name: &'static str, r: Rect, uv: [f32; 4], color: u32) {
        self.commands.push(Command::Image {
            name,
            dest: self.screen_rect(r),
            uv,
            color,
            clip: self.screen_rect(self.clip),
        });
    }
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: u32) {
        let font = font();
        let scale = size / 48.0;
        let mut cursor = 0.0;
        for ch in text.chars() {
            let Some(g) = font.glyphs.get((ch as usize).wrapping_sub(32)) else {
                continue;
            };
            self.image(
                "skyblock_core:gui/stella_font",
                Rect(
                    x + (cursor + g[0]) * scale,
                    y + g[1] * scale,
                    (g[2] - g[0]) * scale,
                    (g[3] - g[1]) * scale,
                ),
                [g[4], g[5], g[6], g[7]],
                color,
            );
            cursor += g[8];
        }
    }
    pub fn shape(
        &mut self,
        r: Rect,
        radii: [f32; 4],
        border: f32,
        c1: u32,
        c2: u32,
        diagonal: bool,
    ) {
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return;
        }
        let radii = clamp_radii(radii, r.2, r.3);
        let outer = outline(r, radii, None);
        let normals = edge_normals(&outer);
        let half = 0.5 / (self.scale * self.physical_scale).max(0.0001);
        let color = |p: [f32; 2]| {
            let u = ((p[0] - r.0) / r.2).clamp(0.0, 1.0);
            let v = ((p[1] - r.1) / r.3).clamp(0.0, 1.0);
            mix(c1, c2, if diagonal { (u + v) / 2.0 } else { u })
        };
        if border <= 0.0 {
            let center = [r.0 + r.2 / 2.0, r.1 + r.3 / 2.0];
            for i in 0..outer.len() {
                let j = (i + 1) % outer.len();
                self.tri(
                    [
                        center,
                        inset(outer[i], normals[i], half),
                        inset(outer[j], normals[j], half),
                    ],
                    [color(center), color(outer[i]), color(outer[j])],
                );
            }
        } else {
            let inner_r = radii.map(|v| (v - border).max(0.0));
            let inner_r = clamp_radii(
                inner_r,
                (r.2 - 2.0 * border).max(0.0),
                (r.3 - 2.0 * border).max(0.0),
            );
            let inner = outline(
                Rect(
                    r.0 + border,
                    r.1 + border,
                    r.2 - 2.0 * border,
                    r.3 - 2.0 * border,
                ),
                inner_r,
                Some(radii),
            );
            let ni = edge_normals(&inner);
            let h = half.min(border / 2.0);
            for i in 0..outer.len() {
                let j = (i + 1) % outer.len();
                let a = inset(outer[i], normals[i], h);
                let b = inset(inner[i], ni[i], -h);
                let c = inset(outer[j], normals[j], h);
                let d = inset(inner[j], ni[j], -h);
                self.tri(
                    [a, b, d],
                    [color(outer[i]), color(outer[i]), color(outer[j])],
                );
                self.tri(
                    [d, c, a],
                    [color(outer[j]), color(outer[j]), color(outer[i])],
                );
            }
            self.fringe(&inner, &ni, -1.0, half, border, &color);
        }
        self.fringe(&outer, &normals, 1.0, half, border, &color);
    }
    fn fringe(
        &mut self,
        p: &[[f32; 2]],
        n: &[[f32; 2]],
        direction: f32,
        half: f32,
        border: f32,
        color: &impl Fn([f32; 2]) -> u32,
    ) {
        let clamped = if border > 0.0 {
            half.min(border) * direction
        } else {
            half * direction
        };
        for i in 0..p.len() {
            let j = (i + 1) % p.len();
            let a = inset(p[i], n[i], clamped);
            let b = inset(p[i], n[i], -half * direction);
            let c = inset(p[j], n[j], clamped);
            let d = inset(p[j], n[j], -half * direction);
            let ci = color(p[i]);
            let cj = color(p[j]);
            self.tri([a, b, c], [ci, ci & 0xffffff, cj]);
            self.tri([c, b, d], [cj, ci & 0xffffff, cj & 0xffffff]);
        }
    }
    pub fn rect(&mut self, r: Rect, radius: f32, color: u32) {
        self.shape(r, [radius; 4], 0.0, color, color, false);
    }
    pub fn border(&mut self, r: Rect, radius: f32, diagonal: bool) {
        self.shape(r, [radius; 4], 2.0, PURPLE, MAUVE, diagonal);
    }
}

fn inset(p: [f32; 2], n: [f32; 2], amount: f32) -> [f32; 2] {
    [p[0] - n[0] * amount, p[1] - n[1] * amount]
}
pub fn clamp_radii(mut r: [f32; 4], w: f32, h: f32) -> [f32; 4] {
    let mut factor = 1.0_f32;
    for (a, b, edge) in [(0, 1, w), (2, 3, w), (3, 0, h), (1, 2, h)] {
        let sum = r[a] + r[b];
        if sum > 0.0 {
            factor = factor.min(edge / sum);
        }
    }
    for v in &mut r {
        *v *= factor;
    }
    r
}
pub fn outline(r: Rect, radii: [f32; 4], outer: Option<[f32; 4]>) -> Vec<[f32; 2]> {
    let mut points = Vec::new();
    let centers = [
        [r.0 + radii[0], r.1 + radii[0]],
        [r.0 + r.2 - radii[1], r.1 + radii[1]],
        [r.0 + r.2 - radii[2], r.1 + r.3 - radii[2]],
        [r.0 + radii[3], r.1 + r.3 - radii[3]],
    ];
    for corner in 0..4 {
        if radii[corner] < 0.001 && outer.is_none_or(|v| v[corner] < 0.001) {
            points.push(centers[corner]);
            continue;
        }
        let start = [std::f32::consts::PI, 4.712389, 0.0, 1.5707964][corner];
        for i in 0..9 {
            let angle = start + 1.5707964 * i as f32 / 8.0;
            points.push([
                centers[corner][0] + angle.cos() * radii[corner],
                centers[corner][1] + angle.sin() * radii[corner],
            ]);
        }
    }
    points
}
fn edge_normals(p: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let perp = |a: [f32; 2], b: [f32; 2]| {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-6 {
            [0.0, 0.0]
        } else {
            [dy / len, -dx / len]
        }
    };
    (0..p.len())
        .map(|i| {
            let a = perp(p[(i + p.len() - 1) % p.len()], p[i]);
            let b = perp(p[i], p[(i + 1) % p.len()]);
            let v = [a[0] + b[0], a[1] + b[1]];
            let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
            if len > 1e-6 {
                [v[0] / len, v[1] / len]
            } else {
                v
            }
        })
        .collect()
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let a = a.to_be_bytes();
    let b = b.to_be_bytes();
    u32::from_be_bytes(std::array::from_fn(|i| {
        (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8
    }))
}
struct Font {
    glyphs: Vec<[f32; 9]>,
}
fn font() -> &'static Font {
    static FONT: std::sync::OnceLock<Font> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../data/skyblock_core/stella_font.json")).unwrap();
        Font {
            glyphs: v["glyphs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|g| std::array::from_fn(|i| g[i].as_f64().unwrap() as f32))
                .collect(),
        }
    })
}
pub fn text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .filter_map(|ch| font().glyphs.get((ch as usize).wrapping_sub(32)))
        .map(|g| g[8])
        .sum::<f32>()
        * size
        / 48.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires installed Stella JAR oracle; see docs/STELLA_UI_PARITY.md"]
    fn geometry_matches_installed_stella_jar() {
        let path = std::path::PathBuf::from(
            std::env::var_os("STELLA_SHAPE_ORACLE").expect("STELLA_SHAPE_ORACLE JSON path"),
        );
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        for case in value["cases"].as_array().unwrap() {
            let input: [f32; 8] =
                std::array::from_fn(|i| case["input"][i].as_f64().unwrap() as f32);
            let r = Rect(input[0], input[1], input[2], input[3]);
            let radii = clamp_radii([input[4], input[5], input[6], input[7]], r.2, r.3);
            for (i, actual) in radii.iter().enumerate() {
                assert!((*actual - case["radii"][i].as_f64().unwrap() as f32).abs() < 0.0001);
            }
            let points = outline(r, radii, None);
            let normals = edge_normals(&points);
            for (key, actual) in [("points", points), ("normals", normals)] {
                let expected = case[key].as_array().unwrap();
                assert_eq!(actual.len(), expected.len());
                for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
                    for axis in 0..2 {
                        assert!(
                            (a[axis] - e[axis].as_f64().unwrap() as f32).abs() < 0.0001,
                            "{key}[{i}][{axis}]: actual {}, expected {}",
                            a[axis],
                            e[axis]
                        );
                    }
                }
            }
        }
        assert_eq!(
            mix(PURPLE, MAUVE, 0.5) as u64,
            value["midpoint"].as_u64().unwrap()
        );
    }
    #[test]
    fn source_outline_uses_nine_samples_per_round_corner_and_keeps_inner_alignment() {
        let r = Rect(0.0, 0.0, 42.0, 22.0);
        let points = outline(r, [11.0; 4], None);
        assert_eq!(points.len(), 36);
        assert!((points[0][0] - 0.0).abs() < 0.0001);
        assert!((points[0][1] - 11.0).abs() < 0.0001);
        assert!((points[8][0] - 11.0).abs() < 0.0001);
        assert!((points[8][1] - 0.0).abs() < 0.0001);
        assert_eq!(
            outline(Rect(2.0, 2.0, 38.0, 18.0), [0.0; 4], Some([11.0; 4])).len(),
            36
        );
        assert_eq!(clamp_radii([30.0; 4], 40.0, 20.0), [10.0; 4]);
    }
    #[test]
    fn fractional_font_geometry_preserves_original_stb_advance_and_not_minecraft_font() {
        let mut p = Paint::new([640.0, 360.0], 1.0 / 3.0, 3.0);
        p.text("ABC", 12.0, 17.0, 16.0, TEXT);
        assert_eq!(p.commands.len(), 3);
        let width = text_width("ABC", 16.0);
        assert!(width > 25.0 && width < 45.0);
        if let Command::Image { dest, uv, .. } = &p.commands[0] {
            assert!(dest.0 >= 3.0 && dest.0 < 6.0);
            assert!(dest.1 >= 5.0 && dest.1 < 10.0);
            assert!(uv[0] < uv[2] && uv[1] < uv[3]);
        } else {
            panic!("Font glyph is not an image");
        }
    }
    #[test]
    fn mesh_contains_one_physical_pixel_antialias_fringe_without_invalid_vertices() {
        let mut p = Paint::new([640.0, 360.0], 1.0 / 3.0, 3.0);
        p.rect(Rect(0.0, 0.0, 42.0, 22.0), 11.0, PURPLE);
        let mut transparent = 0;
        for command in p.commands {
            if let Command::Mesh { points, colors, .. } = command {
                assert!(points.iter().flatten().all(|v| v.is_finite()));
                transparent += colors.iter().filter(|c| **c >> 24 == 0).count();
            }
        }
        assert!(transparent > 0);
        assert_eq!(mix(PURPLE, MAUVE, 0.5), 0xffa982e6);
    }
}
