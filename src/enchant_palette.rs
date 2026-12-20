// SPDX-License-Identifier: MPL-2.0
//! Native adaptation of SkyHanni 9.8.0 Enchant.getStyle/checkExceptions.
//! Public threshold data is separately MIT-licensed; see licenses/skyhanni/.
use std::sync::OnceLock;

pub struct Enchant {
    pub id: &'static str,
    pub name: &'static str,
    pub good: u32,
    pub maximum: u32,
    pub ultimate: bool,
}

pub fn catalogue() -> &'static [Enchant] {
    static DATA: OnceLock<Vec<Enchant>> = OnceLock::new();
    DATA.get_or_init(|| {
        include_str!("../data/skyblock_core/enchant_palette.tsv")
            .lines()
            .filter(|s| !s.starts_with('#') && !s.is_empty())
            .map(|s| {
                let columns: Vec<_> = s.split('\t').collect();
                Enchant {
                    id: columns[1],
                    name: columns[2],
                    good: columns[3].parse().expect("public good level"),
                    maximum: columns[4].parse().expect("public maximum level"),
                    ultimate: columns[0] == "ULTIMATE",
                }
            })
            .collect()
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Poor,
    Good,
    Great,
    Perfect,
    Ultimate,
}

pub fn tier(enchant: &Enchant, level: u32, item: &str, mining_tool: bool) -> Tier {
    if enchant.ultimate {
        return Tier::Ultimate;
    }
    if enchant.id == "efficiency"
        && (item == "STONK_PICKAXE" || (level == 5 && !mining_tool && item != "PROMISING_SPADE"))
    {
        return Tier::Perfect;
    }
    if level >= enchant.maximum {
        Tier::Perfect
    } else if level > enchant.good {
        Tier::Great
    } else if level == enchant.good {
        Tier::Good
    } else {
        Tier::Poor
    }
}

pub struct Segment<'a> {
    pub text: &'a str,
    pub enchant: &'static Enchant,
    pub level: u32,
}

fn level(s: &str) -> Option<u32> {
    if let Ok(value) = s.parse::<u32>() {
        return (value > 0).then_some(value);
    }
    let mut total = 0;
    let mut previous = 0;
    for c in s.chars().rev() {
        let value = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            _ => return None,
        };
        if value < previous {
            total -= value;
        } else {
            total += value;
            previous = value;
        }
    }
    (total > 0).then_some(total)
}

/// Only complete enchant-only lines, never ability descriptions mentioning an
/// enchant. Unknown text is left untouched instead of guessing its meaning.
pub fn parse(line: &str) -> Option<Vec<Segment<'_>>> {
    line.split(',')
        .map(|text| {
            let (name, value) = text.trim().rsplit_once(' ')?;
            let enchant = catalogue().iter().find(|e| e.name == name)?;
            Some(Segment {
                text,
                enchant,
                level: level(value)?,
            })
        })
        .collect()
}

/// SkyHanni's smooth HSB shader curve, sampled per native glyph rather than
/// per fragment. Saturation is the user's enabled preset, 0.75.
pub fn chroma(hue: f32) -> u32 {
    let hue = hue.rem_euclid(1.0);
    let channels = [0.0, 4.0, 2.0].map(|phase| {
        let value = (((hue * 6.0 + phase) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        let smooth = value * value * (3.0 - 2.0 * value);
        ((0.25 + 0.75 * smooth) * 255.0).round() as u32
    });
    channels[0] << 16 | channels[1] << 8 | channels[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enchant(id: &str) -> &'static Enchant {
        catalogue().iter().find(|e| e.id == id).unwrap()
    }

    #[test]
    fn skyhanni_thresholds_use_perfect_great_good_and_poor_levels() {
        let sharpness = enchant("sharpness");
        for (level, expected) in [
            (4, Tier::Poor),
            (5, Tier::Good),
            (6, Tier::Great),
            (7, Tier::Perfect),
        ] {
            assert_eq!(tier(sharpness, level, "", false), expected);
        }
        assert_eq!(tier(enchant("ultimate_wise"), 5, "", false), Tier::Ultimate);
        assert_eq!(tier(enchant("expertise"), 10, "", false), Tier::Perfect);
    }

    #[test]
    fn efficiency_keeps_skyhanni_tool_exceptions() {
        let e = enchant("efficiency");
        assert_eq!(tier(e, 6, "STONK_PICKAXE", true), Tier::Perfect);
        assert_eq!(tier(e, 5, "SWORD", false), Tier::Perfect);
        assert_eq!(tier(e, 5, "PICKAXE", true), Tier::Good);
        assert_eq!(tier(e, 5, "PROMISING_SPADE", false), Tier::Good);
        assert_eq!(tier(e, 10, "DRILL", true), Tier::Perfect);
    }

    #[test]
    fn only_known_complete_enchant_lines_are_recolored() {
        let line = parse("Sharpness VII, Critical VI, Ultimate Wise V").unwrap();
        assert_eq!(line.len(), 3);
        assert_eq!(line[0].level, 7);
        assert_eq!(line[1].enchant.id, "critical");
        assert!(parse("Gain Sharpness VII for 5 seconds").is_none());
        assert!(parse("Unknown Enchant V").is_none());
        assert!(parse("Sharpness not-a-level").is_none());
        assert_eq!(parse("Sharpness 7").unwrap()[0].level, 7);
    }

    #[test]
    fn chroma_animates_without_changing_brightness_or_alpha() {
        assert_eq!(chroma(0.0), 0xff4040);
        assert_eq!(chroma(1.0 / 3.0), 0x40ff40);
        assert_eq!(chroma(2.0 / 3.0), 0x4040ff);
        assert_eq!(chroma(1.0), chroma(0.0));
    }
}
