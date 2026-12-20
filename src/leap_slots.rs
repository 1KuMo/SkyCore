// SPDX-License-Identifier: GPL-3.0-only
//! Stable name assignments from the known party roster, not the live menu.
//! Roles use Archer/Berserker/Healer/Mage/Tank indices 0..5.
pub fn assign(roles: [usize; 4], roster: &[(String, usize)]) -> [Option<String>; 4] {
    let mut result = std::array::from_fn(|_| None);
    let mut players = roster.iter().collect::<Vec<_>>();
    players.sort_by_key(|(name, _)| name.to_ascii_lowercase());
    if players.len() > 4
        || players
            .iter()
            .any(|(name, role)| name.is_empty() || *role >= 5)
        || players
            .windows(2)
            .any(|pair| pair[0].0.eq_ignore_ascii_case(&pair[1].0))
    {
        return result;
    }
    // Reserve each played class's normal position before placing duplicates.
    for (index, role) in roles.into_iter().enumerate() {
        if let Some(player) = players.iter().position(|(_, class)| *class == role) {
            result[index] = Some(players.remove(player).0.clone());
        }
    }
    for (empty, player) in result.iter_mut().filter(|slot| slot.is_none()).zip(players) {
        *empty = Some(player.0.clone());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn roster(rows: &[(&str, usize)]) -> Vec<(String, usize)> {
        rows.iter()
            .map(|(name, role)| (name.to_string(), *role))
            .collect()
    }
    #[test]
    fn duplicate_class_uses_the_unplayed_role_without_stealing_other_classes() {
        let players = roster(&[("Zulu", 3), ("Alpha", 3), ("Tank", 4), ("Archer", 0)]);
        assert_eq!(
            assign([0, 1, 3, 4], &players),
            [
                Some("Archer".into()),
                Some("Zulu".into()),
                Some("Alpha".into()),
                Some("Tank".into())
            ]
        );
        let expected = assign([0, 1, 3, 4], &players);
        let mut reversed = players;
        reversed.reverse();
        assert_eq!(assign([0, 1, 3, 4], &reversed), expected);
    }
    #[test]
    fn teammates_playing_the_local_class_also_get_a_free_position() {
        assert_eq!(
            assign(
                [0, 1, 2, 4],
                &roster(&[("Mage", 3), ("Bers", 1), ("Tank", 4), ("Archer", 0)])
            ),
            [
                Some("Archer".into()),
                Some("Bers".into()),
                Some("Mage".into()),
                Some("Tank".into())
            ]
        );
    }
    #[test]
    fn multiple_duplicates_use_all_four_buttons_and_ambiguous_names_fail_closed() {
        let players = roster(&[("A", 3), ("B", 3), ("C", 3), ("D", 3)]);
        let slots = assign([0, 1, 3, 4], &players);
        assert_eq!(
            slots,
            [
                Some("B".into()),
                Some("C".into()),
                Some("A".into()),
                Some("D".into())
            ]
        );
        assert_eq!(
            assign([0, 1, 3, 4], &roster(&[("A", 3), ("a", 3)])),
            [None, None, None, None]
        );
    }
}
