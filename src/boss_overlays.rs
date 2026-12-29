//! Passive dungeon boss entity overlays.
use super::*;
use std::fmt::Write as _;

#[derive(Clone, Debug)]
pub(super) struct Settings {
    pub enabled: bool,
    pub boxes: bool,
    pub titles: bool,
    pub health: bool,
    pub tracers: bool,
    pub hud: boss_hud::Settings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            boxes: true,
            titles: true,
            health: true,
            tracers: false,
            hud: boss_hud::Settings::default(),
        }
    }
}

impl Settings {
    pub(super) fn load(value: &serde_json::Value) -> Self {
        let mut settings = Self::default();
        let Some(object) = value.as_object() else {
            return settings;
        };
        let boolean = |key: &str, default: bool| {
            object
                .get(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(default)
        };
        settings.enabled = boolean("enabled", settings.enabled);
        settings.boxes = boolean("boxes", settings.boxes);
        settings.titles = boolean("titles", settings.titles);
        settings.health = boolean("health", settings.health);
        settings.tracers = boolean("tracers", settings.tracers);
        settings.hud = boss_hud::Settings::load(value);
        settings
    }
}

fn boss_info(name: &str) -> Option<(&'static str, u32)> {
    [
        ("the professor", "Professor", 0xffaa55ff),
        ("professor", "Professor", 0xffaa55ff),
        ("livid", "Livid", 0xffff55ff),
        ("maxor", "Maxor", 0xffff5555),
        ("storm", "Storm", 0xff5555ff),
        ("goldor", "Goldor", 0xffffaa00),
        ("necron", "Necron", 0xffff5555),
        ("wither king", "Wither King", 0xff55ffff),
    ]
    .into_iter()
    .find_map(|(needle, label, color)| {
        name.as_bytes()
            .windows(needle.len())
            .any(|candidate| candidate.eq_ignore_ascii_case(needle.as_bytes()))
            .then_some((label, color))
    })
}

#[derive(Default)]
pub(super) struct Candidates {
    level: Option<mod_api::LevelRef>,
    ids: Vec<u32>,
    checked_at: Option<Instant>,
}

impl Candidates {
    pub(super) fn entities<'a>(
        &'a self,
        host: &'a dyn ClientHost,
        level: mod_api::LevelRef,
    ) -> impl Iterator<Item = mod_api::EntityRef> + 'a {
        self.ids.iter().filter_map(move |id| {
            let entity = host.entity(*id)?;
            (self.level == Some(level) && entity.level(host) == Some(level)).then_some(entity)
        })
    }

    pub(super) fn refresh(&mut self, host: &dyn ClientHost, level: Option<mod_api::LevelRef>) {
        if self.level != level {
            self.checked_at = None;
            self.ids.clear();
        }
        self.level = level;
        let Some(level) = level else { return };
        let now = Instant::now();
        if self
            .checked_at
            .is_some_and(|at| now.duration_since(at) < Duration::from_millis(200))
        {
            return;
        }
        self.checked_at = Some(now);
        self.ids.clear();
        if let Some(entities) =
            level.entities_in(host, [-500.0, 0.0, -500.0], [500.0, 256.0, 500.0])
        {
            self.ids.extend(entities.into_iter().filter_map(|entity| {
                let name = entity.name(host)?;
                boss_info(&hud_parsing::borrow_clean_zone_text(&name)).map(|_| entity.id())
            }));
        }
    }
}

pub(super) fn render(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    floor: u8,
    candidates: &Candidates,
    player: [f64; 3],
    settings: &Settings,
    lines: &mut Vec<WorldLine>,
    quads: &mut Vec<WorldQuad>,
    draw: &mut dyn mod_api::WorldDrawContext,
) {
    if !settings.enabled || floor == 0 || candidates.level != Some(level) {
        return;
    }
    for entity in candidates.entities(host, level) {
        let Some(raw_name) = entity.name(host) else {
            continue;
        };
        let Some((label, color)) = boss_info(&hud_parsing::borrow_clean_zone_text(&raw_name))
        else {
            continue;
        };
        if label == "Livid" && settings.hud.livid.enabled {
            continue;
        }
        let Some(position) = entity.position(host) else {
            continue;
        };
        let bounds = entity.bounding_box(host).or_else(|| {
            Some([
                [position[0] - 0.75, position[1], position[2] - 0.75],
                [position[0] + 0.75, position[1] + 2.5, position[2] + 0.75],
            ])
        });
        let Some([min, max]) = bounds else {
            continue;
        };
        if settings.boxes {
            add_box(lines, quads, min, max, color, WorldDepth::ThroughWalls);
        }
        if settings.tracers {
            lines.push(WorldLine::new(
                [player[0], player[1] + 1.0, player[2]],
                [position[0], position[1] + 1.0, position[2]],
                color,
                2.0,
                WorldDepth::ThroughWalls,
            ));
        }
        if settings.titles {
            let mut title = label.to_owned();
            if settings.health
                && let Some(living) = host.living(entity)
                && let (Some(health), Some(max_health)) =
                    (living.health(host), living.max_health(host))
            {
                let _ = write!(title, " {health:.0}/{max_health:.0}");
            }
            let _ = draw.text(&WorldText::new(
                [position[0], max[1] + 0.35, position[2]],
                title,
                color,
                WorldDepth::ThroughWalls,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_boss_names_case_insensitively() {
        assert_eq!(
            boss_info("§cThe Professor"),
            Some(("Professor", 0xffaa55ff))
        );
        assert_eq!(boss_info("§dLIVID"), Some(("Livid", 0xffff55ff)));
        assert_eq!(boss_info("Goldor"), Some(("Goldor", 0xffffaa00)));
    }

    #[test]
    fn ignores_unrelated_entity_names() {
        assert_eq!(boss_info("Shadow Assassin"), None);
    }
}
