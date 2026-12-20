//! Remove duplicate server resource stats without dropping other action-bar text.
use mod_api::{Text, text::TextContent};
use regex::Regex;
use std::ops::Range;
use std::sync::OnceLock;

pub fn filter(message: &Text) -> Option<Text> {
    // Server stat messages are literal trees. Leave dynamic components intact
    // rather than flattening translations, objects or context-dependent values.
    let mut pending = vec![message];
    while let Some(node) = pending.pop() {
        if !matches!(node.content, TextContent::Literal(_)) {
            return None;
        }
        pending.extend(&node.children);
    }
    let raw = message.plain();
    let visible = crate::clean_zone_text(&raw);
    static STATS: OnceLock<Regex> = OnceLock::new();
    let regex = STATS.get_or_init(|| Regex::new(
        r"(?i)[+\-]?[0-9][0-9,.]*(?:/[0-9][0-9,.]*)?\s*(?:[❤❈❁✎ʬ♨\u{e010}\u{e008}\u{e027}\u{e003}\u{e017}\u{e028}])(?:\s*(?:Health|HP|Defense|True Defense|Mana|Vitality)\b)?"
    ).unwrap());
    let mut removed: Vec<Range<usize>> = regex.find_iter(&visible).map(|m| m.range()).collect();
    if removed.is_empty() {
        return None;
    }
    // Trim only the outer whitespace after removal. Keep internal spacing and
    // all component styles/metadata on the surviving ability/skill/secret text.
    let kept: Vec<_> = visible
        .char_indices()
        .filter(|(at, c)| !c.is_whitespace() && !removed.iter().any(|r| r.contains(at)))
        .map(|(at, c)| (at, at + c.len_utf8()))
        .collect();
    if kept.is_empty() {
        return Some(Text::literal(""));
    }
    removed.push(0..kept[0].0);
    removed.push(kept.last().unwrap().1..visible.len());
    let mut output = message.clone();
    let mut at = 0;
    let mut formatting = false;
    fn trim(node: &mut Text, at: &mut usize, formatting: &mut bool, removed: &[Range<usize>]) {
        if let TextContent::Literal(s) = &mut node.content {
            *s = s
                .chars()
                .filter(|c| {
                    if *formatting {
                        *formatting = false;
                        return true;
                    }
                    if *c == '§' {
                        *formatting = true;
                        return true;
                    }
                    let keep = !removed.iter().any(|r| r.contains(at));
                    *at += c.len_utf8();
                    keep
                })
                .collect();
        }
        for child in &mut node.children {
            trim(child, at, formatting, removed);
        }
    }
    trim(&mut output, &mut at, &mut formatting, &removed);
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stats_disappear_but_other_messages_keep_their_styles_and_text() {
        let stats = "1,234/5,000❤   1,000❈ Defense   300/900✎ Mana   100♨ Vitality   20ʬ";
        assert_eq!(filter(&Text::literal(stats)).unwrap().plain(), "");
        assert_eq!(
            filter(&Text::literal("§c123/456❤ §a500❈ Defense §b23/100✎ Mana"))
                .unwrap()
                .plain(),
            ""
        );
        let mut msg = Text::literal("1,234/5,000");
        msg.children.push(Text::literal("❤   "));
        let mut useful = Text::literal("Secrets: 3/5");
        useful.style.color = Some("gold".into());
        useful.style.bold = Some(true);
        msg.children.push(useful.clone());
        msg.children.push(Text::literal("   300/900✎ Mana"));
        let result = filter(&msg).unwrap();
        assert_eq!(result.plain(), "Secrets: 3/5");
        assert_eq!(result.children[1], useful);
        assert!(filter(&Text::literal("Used Wither Impact!")).is_none());
        assert_eq!(
            filter(&Text::literal(
                "100/200\u{e010}  30\u{e008}  20/100\u{e003}  5\u{e028}"
            ))
            .unwrap()
            .plain(),
            ""
        );
    }
}
