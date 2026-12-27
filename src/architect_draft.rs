// SPDX-License-Identifier: GPL-3.0-only
//! Passive failure detection from NoammAddons ArchitectDraft.
use mod_api::{ClientHost, LevelRef, Text, text::TextClick};
use std::time::{Duration, Instant};

const WITHDRAW: &str = "/gfs ARCHITECT_FIRST_DRAFT 1";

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
        let mut button = Text::literal("[Prendre 1 Draft depuis les sacks]");
        button.style.color = Some("green".into());
        button.style.underlined = Some(true);
        button.style.click = Some(TextClick::RunCommand(WITHDRAW.into()));
        let _ = host.chat_line(Text::literal("[SkyCore] Puzzle raté. ").append(button));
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
}
