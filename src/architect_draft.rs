// SPDX-License-Identifier: GPL-3.0-only
//! Passive failure detection from NoammAddons ArchitectDraft.
use mod_api::{ClientHost, LevelRef, Text, text::TextClick};
use std::time::{Duration, Instant};

const WITHDRAW: &str = "/gfs ARCHITECT_FIRST_DRAFT 1";
const PREFIX: &str = "[SkyCore] Puzzle raté. ";
const BUTTON: &str = "[Récupérer 1 Architect's First Draft du Dungeon Sack]";

pub(super) fn is_chat_prompt(line: &str) -> bool {
    line.strip_prefix(PREFIX) == Some(BUTTON)
}

fn prompt() -> Text {
    let mut button = Text::literal(BUTTON);
    button.style.color = Some("green".into());
    button.style.underlined = Some(true);
    button.style.click = Some(TextClick::RunCommand(WITHDRAW.into()));
    Text::literal(PREFIX).append(button)
}

#[derive(Default)]
pub(super) struct Reminder(Option<(LevelRef, String, Instant)>);

fn failed(line: &str) -> bool {
    let player = line
        .strip_prefix("PUZZLE FAIL! ")
        .and_then(|line| line.split_once(' '))
        .filter(|(_, detail)| !detail.is_empty())
        .map(|(player, _)| player)
        .or_else(|| {
            line.strip_prefix("[STATUE] Oruo the Omniscient: ")?
                .strip_suffix(
                    " chose the wrong answer! I shall never forget this moment of misrememberance.",
                )
        });
    player.is_some_and(|name| {
        (1..=16).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}

impl Reminder {
    pub(super) fn observe(&mut self, host: &mut dyn ClientHost, level: LevelRef, line: &str) {
        let line = line.trim();
        if !failed(line)
            || self.0.as_ref().is_some_and(|(scope, last, at)| {
                *scope == level && last == line && at.elapsed() < Duration::from_secs(2)
            })
        {
            return;
        }
        self.0 = Some((level, line.to_owned(), Instant::now()));
        let _ = host.chat_line(prompt());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_server_failure_formats_offer_a_draft() {
        assert!(failed("PUZZLE FAIL! Alex failed the puzzle!"));
        assert!(failed(
            "[STATUE] Oruo the Omniscient: Alex chose the wrong answer! I shall never forget this moment of misrememberance."
        ));
        assert!(!failed(
            "Party > Alex: PUZZLE FAIL! Alex failed the puzzle!"
        ));
        assert!(!failed("PUZZLE FAIL! Alex"));
    }

    #[test]
    fn prompt_runs_exactly_one_draft_with_a_click() {
        let text = prompt();
        assert!(is_chat_prompt(&text.plain()));
        assert!(text.style.click.is_none());
        assert_eq!(
            text.children[0].style.click,
            Some(TextClick::RunCommand(WITHDRAW.into()))
        );
    }
}
