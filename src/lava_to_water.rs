//! Visual-only lava surface policy. No world, fluid or collision state changes.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU64 = AtomicU64::new(0);
const OPAQUE_LAYER: u16 = 1 << 15;
const FLUID_BIT: u32 = 0x0800_0000;
const TIER_BITS: u32 = 0x0700_0000;

pub fn configure(enabled: bool) {
    if ENABLED.swap(enabled, Ordering::Relaxed) != enabled {
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

#[derive(Clone, Copy)]
pub struct Sprites {
    pub lava: [u16; 2],
    pub water: [u16; 2],
}

impl Sprites {
    /// Only actual fluid vertices in the solid stream, not models borrowing
    /// lava sprites. Sprite IDs are obtained from the current resource tables.
    pub fn replacement(self, layer: u16, color: u32) -> Option<u16> {
        if color & FLUID_BIT != 0 {
            return None;
        }
        let index = self
            .lava
            .iter()
            .position(|&lava| lava == layer & !OPAQUE_LAYER)?;
        Some(self.water[index] & !OPAQUE_LAYER)
    }
}

/// Vertex colors are 0xAABBGGRR, biome water tints are 0xRRGGBB.
/// Preserve fluid/light-level flags; remove lava's incandescent HDR tier.
pub fn water_color(original: u32, tint: u32) -> u32 {
    let r = (original & 255) * (tint >> 16 & 255) / 255;
    let g = (original >> 8 & 255) * (tint >> 8 & 255) / 255;
    let b = (original >> 16 & 255) * (tint & 255) / 255;
    (original & 0xff00_0000) | TIER_BITS | r | g << 8 | b << 16
}

#[cfg(test)]
mod tests {
    use super::*;
    const SPRITES: Sprites = Sprites {
        lava: [11, 12],
        water: [21, 22],
    };

    #[test]
    fn fluid_sprites_switch_to_water_and_drop_forced_opaque_flags() {
        assert_eq!(
            SPRITES.replacement(11 | OPAQUE_LAYER, 0x00ff_ffff),
            Some(21)
        );
        assert_eq!(SPRITES.replacement(12, 0x00ff_ffff), Some(22));
        assert_eq!(SPRITES.replacement(21, 0x00ff_ffff), None);
        assert_eq!(SPRITES.replacement(99, 0x00ff_ffff), None);
        assert_eq!(SPRITES.replacement(11, 0xffff_ffff), None);
    }

    #[test]
    fn water_tint_uses_vertex_channel_order_without_changing_lava_light_level() {
        assert_eq!(water_color(0x02ff_ffff, 0x3f76e4), 0x07e4_763f);
        assert_eq!(water_color(0x0280_8080, 0x3f76e4), 0x0772_3b1f);
        assert_eq!(
            water_color(0xa2ff_ffff, 0x3f76e4) & 0xf000_0000,
            0xa000_0000
        );
        assert_eq!(water_color(0x02ff_ffff, 0x3f76e4) & FLUID_BIT, 0);
    }
}
