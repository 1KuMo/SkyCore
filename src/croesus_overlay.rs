// SPDX-License-Identifier: MPL-2.0
//! Passive Croesus run status and SkyHanni-style green used-Kismet checkmark.
use mod_api::{ClientHost, DrawContext, MenuSlotKind, Text, text::TextContent};

fn struck_text(text: &Text, inherited: bool, out: &mut String) {
    let mut struck = text.style.strikethrough.unwrap_or(inherited);
    if let TextContent::Literal(s) = &text.content {
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '§' {
                if let Some(code) = chars.next() {
                    match code.to_ascii_lowercase() {
                        'm' => struck = true,
                        'r' | '0'..='9' | 'a'..='f' => struck = false,
                        _ => {}
                    }
                }
            } else if struck {
                out.push(c);
            }
        }
    }
    for child in &text.children {
        struck_text(child, struck, out);
    }
}

fn used_kismet(line: &Text) -> bool {
    if crate::clean_zone_text(&line.plain()).trim() != "Kismet Feather" {
        return false;
    }
    let mut struck = String::new();
    struck_text(line, false, &mut struck);
    struck.trim() == "Kismet Feather"
}

pub fn render_runs(host: &dyn ClientHost, draw: &mut dyn DrawContext, background: bool) {
    if !host
        .screen_title()
        .is_some_and(|t| crate::croesus_runs::title(crate::clean_zone_text(&t).trim()))
    {
        return;
    }
    let Some(menu) = host.screen_menu() else {
        return;
    };
    let kinds = menu.slot_kinds(host).unwrap_or_default();
    let boxes = menu.slot_boxes(host).unwrap_or_default();
    for (slot, kind) in kinds.iter().enumerate() {
        if matches!(kind, MenuSlotKind::Player(_)) {
            continue;
        }
        let Some(stack) = menu.slot(host, slot).flatten() else {
            continue;
        };
        let Some(Some([x, y, w, h])) = boxes.get(slot) else {
            continue;
        };
        let lore = stack.lore(host);
        if background {
            let plain: Vec<_> = lore
                .iter()
                .map(|line| crate::clean_zone_text(&line.plain()))
                .collect();
            let lines = || plain.iter().map(String::as_str);
            if crate::croesus_runs::run_slot(slot)
                && let Some(color) = crate::croesus_runs::opened(lines())
                    .and_then(crate::croesus_runs::Opened::tracker_color)
            {
                draw.fill([*x, *y, *w, *h], color);
            }
            if let Some(color) = crate::croesus_runs::helper_color(lines()) {
                draw.fill([*x, *y, *w, *h], color);
            }
        } else if crate::croesus_runs::run_slot(slot) && lore.iter().any(used_kismet) {
            let check = "✔";
            draw.text(
                check,
                [*x + *w - draw.text_width(check) - 8.0, *y + *h - 8.0],
                0xff55ff55,
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_crossed_out_kismet_cost_gets_the_used_checkmark() {
        assert!(!used_kismet(&Text::literal(" Kismet Feather")));
        assert!(used_kismet(&Text::literal(" §mKismet Feather")));
        let mut structured = Text::literal("");
        structured.style.strikethrough = Some(true);
        structured.children.push(Text::literal(" Kismet Feather"));
        assert!(used_kismet(&structured));
        structured.children[0].style.strikethrough = Some(false);
        assert!(!used_kismet(&structured));
        assert!(!used_kismet(&Text::literal(
            "Reroll with a Kismet Feather!"
        )));
    }
}
