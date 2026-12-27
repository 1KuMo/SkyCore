// SPDX-License-Identifier: GPL-3.0-only
//! Passive chat solver adapted from NoammAddons QuizSolver.kt (011e552f2a43).
use super::*;
use std::collections::BTreeMap;

const STATUE: &str = "[STATUE] Oruo the Omniscient: ";
const NPC: &str = "[NPC] Oruo the Omniscient: ";
const MARKERS: [char; 3] = ['ⓐ', 'ⓑ', 'ⓒ'];
const ANSWER_WINDOW: Duration = Duration::from_secs(15);

#[derive(Default)]
pub(super) struct QuizState {
    level: Option<mod_api::LevelRef>,
    round: Round,
}

#[derive(Default)]
struct Round {
    solutions: Vec<String>,
    options: [Option<String>; 3],
    started: Option<Instant>,
}

impl QuizState {
    pub(super) fn observe(&mut self, level: mod_api::LevelRef, message: &str) {
        if self.level != Some(level) {
            self.level = Some(level);
            self.round = Round::default();
        }
        self.round.observe(message, SystemTime::now());
    }

    pub(super) fn answer(&self, level: mod_api::LevelRef) -> Option<(usize, &str)> {
        if self.level != Some(level)
            || self
                .round
                .started
                .is_none_or(|at| at.elapsed() >= ANSWER_WINDOW)
        {
            return None;
        }
        self.round.answer()
    }
}

impl Round {
    fn observe(&mut self, message: &str, now: SystemTime) {
        for line in message.lines().map(str::trim) {
            let statue = line.strip_prefix(STATUE).or_else(|| line.strip_prefix(NPC));
            if statue.is_some_and(|text| {
                text.contains("I am Oruo the Omniscient. I have lived many lives.")
                    || text
                        .contains("2 questions left... Then you will have proven your worth to me!")
                    || text.contains("One more question!")
                    || (text.contains("answered the final question")
                        && text.ends_with("correctly!"))
            }) {
                *self = Self::default();
                continue;
            }
            let line = statue.unwrap_or(line).trim();
            let mut markers = line.match_indices(MARKERS).peekable();
            let prompt = markers
                .peek()
                .map_or(line, |&(start, _)| &line[..start])
                .trim();
            if !prompt.is_empty() {
                if prompt.contains(':')
                    || !["What ", "How ", "Which "]
                        .iter()
                        .any(|&prefix| prompt.starts_with(prefix))
                {
                    continue;
                }
                let prompt = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
                let solutions = solution_answers(&prompt, now);
                if solutions.is_empty() && !prompt.ends_with('?') {
                    continue;
                }
                *self = Self {
                    solutions,
                    started: Some(Instant::now()),
                    ..Self::default()
                };
            } else if self.started.is_none_or(|at| at.elapsed() >= ANSWER_WINDOW) {
                continue;
            }
            while let Some((start, marker)) = markers.next() {
                let index = MARKERS
                    .iter()
                    .position(|&ch| marker.starts_with(ch))
                    .unwrap();
                let end = markers.peek().map_or(line.len(), |&(next, _)| next);
                let option = line[start + marker.len()..end].trim();
                self.options[index] = (!option.is_empty()).then(|| option.to_owned());
            }
        }
    }

    fn answer(&self) -> Option<(usize, &str)> {
        let mut matches = self
            .options
            .iter()
            .enumerate()
            .filter_map(|(index, option)| {
                let option = option.as_deref()?;
                self.solutions
                    .iter()
                    .any(|answer| option.trim_end_matches('.').eq_ignore_ascii_case(answer))
                    .then_some((index, option))
            });
        let answer = matches.next()?;
        matches.next().is_none().then_some(answer)
    }
}

fn solution_answers(question: &str, now: SystemTime) -> Vec<String> {
    if question == "What SkyBlock year is it?" {
        // Noamm's SkyBlock calendar: year 1 began 2019-06-11 18:00 UTC.
        return now
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| elapsed.as_secs().checked_sub(1_560_276_000))
            .map_or_else(Vec::new, |elapsed| {
                vec![format!("Year {}", elapsed / 446_400 + 1)]
            });
    }
    static SOLUTIONS: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    SOLUTIONS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../data/skyblock_core/quiz_solutions.json"))
                .expect("bundled Noamm quiz answers")
        })
        .iter()
        .filter(|(key, _)| question.contains(key.as_str()))
        .max_by_key(|(key, _)| key.len())
        .map_or_else(Vec::new, |(_, answers)| answers.clone())
}

pub(super) fn quiz_choice_positions(projection: &RoomProjection) -> Option<[[i32; 3]; 3]> {
    if projection.room != "Quiz"
        || !projection.terracotta_found
        || projection.width != 32
        || projection.height != 32
    {
        return None;
    }
    // Noamm uses the room center; SkyCore's origin is the corner (+15, +15).
    let positions =
        [[20, 70, 6], [15, 70, 9], [10, 70, 6]].map(|local| project_room_block(projection, local));
    positions
        .iter()
        .all(|&[x, y, z]| {
            point_in_room_bounds([x as f64 + 0.5, y as f64, z as f64 + 0.5], projection)
        })
        .then_some(positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_solves_before_room_detection_and_rejects_partial_or_ambiguous_choices() {
        let mut quiz = Round::default();
        let now = UNIX_EPOCH + Duration::from_secs(1_560_276_000 + 446_400 * 125);
        quiz.observe("What SkyBlock year is it?", now);
        quiz.observe("ⓐ Year 12\nⓑ Year 1260", now);
        assert_eq!(quiz.answer(), None);
        quiz.observe("ⓒ Year 126", now);
        assert_eq!(quiz.answer(), Some((2, "Year 126")));
        quiz.observe("Party > Alice: What SkyBlock year is it? ⓐ Year 126", now);
        assert_eq!(quiz.answer(), Some((2, "Year 126")));
        quiz.observe("ⓐ Year 126", now);
        assert_eq!(quiz.answer(), None);
    }

    #[test]
    fn round_transitions_clear_the_old_answer_and_noamm_question_fragments_match() {
        let mut quiz = Round::default();
        let now = SystemTime::now();
        quiz.observe(
            "What is the name of the vendor in the Hub who sells stained glass?\nⓐ Wool Weaver.",
            now,
        );
        assert_eq!(quiz.answer(), Some((0, "Wool Weaver.")));
        quiz.observe("[STATUE] Oruo the Omniscient: One more question!", now);
        quiz.observe("ⓐ Wool Weaver", now);
        assert_eq!(quiz.answer(), None);
        quiz.observe(
            "How many Fairy Souls are there in Deep Caverns? ⓐ 21 Fairy Souls ⓑ 22 Fairy Souls",
            now,
        );
        assert_eq!(quiz.answer(), Some((1, "22 Fairy Souls")));
        quiz.observe(
            "[STATUE] Oruo the Omniscient: Alice answered the final question correctly!",
            now,
        );
        assert_eq!(quiz.answer(), None);
    }
}
