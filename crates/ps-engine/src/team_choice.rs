//! Reading a side's choice at team preview: which Pokémon to bring, leads first.
//!
//! As in Showdown, a player can name fewer than they bring, and the rest are filled in
//! from the start of the team, in order. Naming more drops the extra ones. Showdown's
//! automatic choice brings the first ones in the team.

use crate::{SideChoice, SideId, SlotChoice, StepError};

/// The places in the team, from 0, of the Pokémon a side brings, leads first.
pub(crate) fn read(
    side: SideId,
    choice: Option<&SideChoice>,
    team_size: usize,
    bring: u8,
) -> Result<Vec<u8>, StepError> {
    let invalid = |why: String| Err(StepError::InvalidChoice(format!("{side}: {why}")));
    let bring = team_size.min(usize::from(bring));
    let mut places: Vec<u8> = match choice {
        None => return invalid("it has to choose its team".to_owned()),
        Some(SideChoice::Slots(slots)) if slots[..] == [SlotChoice::Default] => Vec::new(),
        Some(SideChoice::Slots(_)) => {
            return invalid("at team preview, it can only choose its team".to_owned());
        }
        Some(SideChoice::Team(places)) => places.clone(),
    };
    places.truncate(bring);
    // Showdown fills in from the first `bring` places, which is always enough.
    for place in (0..).take(bring) {
        if places.len() >= bring {
            break;
        }
        if !places.contains(&place) {
            places.push(place);
        }
    }
    if places.len() != bring {
        return invalid(format!("it has to bring exactly {bring}"));
    }
    for (i, place) in places.iter().enumerate() {
        if usize::from(*place) >= team_size {
            return invalid(format!("it has no Pokémon in place {}", place + 1));
        }
        if places[..i].contains(place) {
            return invalid(format!(
                "the Pokémon in place {} is chosen twice",
                place + 1
            ));
        }
    }
    Ok(places)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(choice: &SideChoice, size: usize) -> Result<Vec<u8>, StepError> {
        super::read(SideId::P1, Some(choice), size, 4)
    }

    #[test]
    fn leads_alone_are_filled_in_from_the_start() {
        assert_eq!(read(&SideChoice::Team(vec![4, 5]), 6), Ok(vec![4, 5, 0, 1]));
        assert_eq!(read(&SideChoice::Team(vec![0]), 2), Ok(vec![0, 1]));
        assert_eq!(
            read(&SideChoice::Team(vec![3, 0, 5, 1, 2]), 6),
            Ok(vec![3, 0, 5, 1])
        );
    }

    #[test]
    fn the_automatic_choice_brings_the_first_ones() {
        let default = SideChoice::Slots(vec![SlotChoice::Default]);
        assert_eq!(read(&default, 6), Ok(vec![0, 1, 2, 3]));
    }

    #[test]
    fn singles_brings_three() {
        let choice = SideChoice::Team(vec![5]);
        assert_eq!(
            super::read(SideId::P1, Some(&choice), 6, 3),
            Ok(vec![5, 0, 1])
        );
    }

    #[test]
    fn mistakes_are_invalid() {
        for choice in [
            SideChoice::Team(vec![6]),
            SideChoice::Team(vec![1, 1]),
            SideChoice::Slots(vec![SlotChoice::Pass]),
        ] {
            assert!(matches!(read(&choice, 6), Err(StepError::InvalidChoice(_))));
        }
        assert!(super::read(SideId::P2, None, 6, 4).is_err());
    }
}
