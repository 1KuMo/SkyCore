//! Skysoft SlotBindingGraph: anchors may have several partners, partners are exclusive.
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair(pub u32, pub u32);

impl Pair {
    pub fn contains(self, slot: u32) -> bool {
        self.0 == slot || self.1 == slot
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Addition {
    Invalid,
    AlreadyBound,
    Conflict,
    Add(Pair),
}

pub fn valid(a: u32, b: u32) -> bool {
    a != b && a <= 39 && b <= 39 && (a <= 8 || b <= 8)
}

fn overlaps(pairs: &[Pair], pair: Pair) -> bool {
    pairs.iter().any(|p| p.1 == pair.0 || p.contains(pair.1))
}

pub fn repair(pairs: &mut Vec<Pair>) {
    let mut repaired = Vec::new();
    for &Pair(a, b) in pairs.iter() {
        if !valid(a, b) {
            continue;
        }
        let pair = if a <= 8 { Pair(a, b) } else { Pair(b, a) };
        if !repaired.contains(&pair) && !overlaps(&repaired, pair) {
            repaired.push(pair);
        }
    }
    *pairs = repaired;
}

pub fn addition(pairs: &[Pair], a: u32, b: u32) -> Addition {
    if !valid(a, b) {
        return Addition::Invalid;
    }
    if pairs.iter().any(|p| p.contains(a) && p.contains(b)) {
        return Addition::AlreadyBound;
    }
    let anchor = if pairs.iter().any(|p| p.0 == a) {
        a
    } else if pairs.iter().any(|p| p.0 == b) {
        b
    } else if a <= 8 {
        a
    } else {
        b
    };
    let pair = Pair(anchor, if anchor == a { b } else { a });
    if overlaps(pairs, pair) {
        Addition::Conflict
    } else {
        Addition::Add(pair)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ShiftClick {
    Unbound,
    Ambiguous,
    Swap(Pair),
}

pub fn shift_click(pairs: &[Pair], slot: u32) -> ShiftClick {
    let mut matching = pairs.iter().copied().filter(|p| p.contains(slot));
    match (matching.next(), matching.next()) {
        (None, _) => ShiftClick::Unbound,
        (Some(pair), None) => ShiftClick::Swap(pair),
        _ => ShiftClick::Ambiguous,
    }
}

pub fn release_drag(
    pairs: &mut Vec<Pair>,
    source: u32,
    originally_bound: bool,
    target: Option<u32>,
) {
    let Some(target) = target else {
        return;
    };
    if source == target && originally_bound {
        pairs.retain(|p| !p.contains(source));
    } else if let Addition::Add(pair) = addition(pairs, source, target) {
        pairs.push(pair);
    }
}

pub fn load(value: &Value) -> Vec<Pair> {
    let mut pairs = value
        .get("slotBindings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some(Pair(
                u32::try_from(p.get("firstSlot")?.as_u64()?).ok()?,
                u32::try_from(p.get("secondSlot")?.as_u64()?).ok()?,
            ))
        })
        .collect();
    repair(&mut pairs);
    pairs
}

pub fn store(value: &mut Value, pairs: &[Pair]) {
    value["slotBindings"] = pairs
        .iter()
        .map(|p| json!({"firstSlot":p.0,"secondSlot":p.1}))
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_like_skysoft_without_losing_shared_anchors() {
        let mut pairs = vec![
            Pair(28, 1),
            Pair(1, 28),
            Pair(1, 29),
            Pair(2, 29),
            Pair(28, 3),
            Pair(9, 10),
            Pair(0, 40),
            Pair(4, 4),
            Pair(5, 6),
            Pair(6, 7),
        ];
        repair(&mut pairs);
        assert_eq!(pairs, vec![Pair(1, 28), Pair(1, 29), Pair(5, 6)]);
    }

    #[test]
    fn additions_prefer_existing_anchors_and_reject_partner_overlap() {
        let pairs = vec![Pair(1, 28), Pair(1, 29), Pair(4, 5)];
        assert_eq!(addition(&pairs, 28, 1), Addition::AlreadyBound);
        assert_eq!(addition(&pairs, 30, 1), Addition::Add(Pair(1, 30)));
        assert_eq!(addition(&pairs, 0, 1), Addition::Add(Pair(1, 0)));
        assert_eq!(addition(&pairs, 28, 2), Addition::Conflict);
        assert_eq!(addition(&pairs, 4, 1), Addition::Conflict);
        assert_eq!(addition(&pairs, 9, 10), Addition::Invalid);
        assert_eq!(addition(&pairs, 0, 40), Addition::Invalid);
    }

    #[test]
    fn persistence_preserves_unrelated_profile_fields() {
        let mut value = json!({"profile":"test","other":[1,2],"slotBindings":[]});
        store(&mut value, &[Pair(1, 28)]);
        assert_eq!(value["other"], json!([1, 2]));
        assert_eq!(load(&value), vec![Pair(1, 28)]);
    }

    #[test]
    fn shift_click_swaps_partners_but_consumes_ambiguous_anchor() {
        let pairs = [Pair(1, 28), Pair(1, 29), Pair(4, 31)];
        assert_eq!(shift_click(&pairs, 28), ShiftClick::Swap(Pair(1, 28)));
        assert_eq!(shift_click(&pairs, 31), ShiftClick::Swap(Pair(4, 31)));
        assert_eq!(shift_click(&pairs, 1), ShiftClick::Ambiguous);
        assert_eq!(shift_click(&pairs, 2), ShiftClick::Unbound);
    }

    #[test]
    fn drag_adds_pairs_and_release_on_source_unbinds_only_original_binding() {
        let mut pairs = vec![Pair(1, 28), Pair(1, 29), Pair(4, 31)];
        release_drag(&mut pairs, 2, false, Some(30));
        release_drag(&mut pairs, 3, false, None);
        release_drag(&mut pairs, 9, false, Some(10));
        release_drag(&mut pairs, 0, false, Some(28));
        assert_eq!(
            pairs,
            vec![Pair(1, 28), Pair(1, 29), Pair(4, 31), Pair(2, 30)]
        );
        release_drag(&mut pairs, 1, true, Some(1));
        assert_eq!(pairs, vec![Pair(4, 31), Pair(2, 30)]);
        release_drag(&mut pairs, 4, false, Some(4));
        assert_eq!(pairs, vec![Pair(4, 31), Pair(2, 30)]);
    }
}
