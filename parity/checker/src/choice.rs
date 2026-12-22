//! Reads choices in Showdown's syntax: `move 1 +2 mega, switch 3`.
//!
//! A switch can name the Pokémon instead, by its name or species, as Showdown allows:
//! `switch Alakazam`. Which one that is depends on the battle, so the caller says.

use ps_engine::{Position, SideChoice, SideId, Slot, SlotChoice};

/// Finds a Pokémon by name for a switch: its place among the side's Pokémon, from 0.
pub type Names<'a> = &'a dyn Fn(&str) -> Option<u8>;

/// Reads one side's choice.
///
/// # Errors
///
/// If it isn't a choice in the form the harness writes. Showdown also accepts moves by
/// name, such as `move Protect`, but those aren't needed here.
pub fn parse(side: SideId, text: &str, names: Names<'_>) -> Result<SideChoice, String> {
    let error = || format!("can't read the choice {text:?}");
    if let Some(order) = text.strip_prefix("team ") {
        return team(order).map(SideChoice::Team).ok_or_else(error);
    }
    text.split(',')
        .map(|part| parse_slot(side, part.trim(), names))
        .collect::<Option<_>>()
        .map(SideChoice::Slots)
        .ok_or_else(error)
}

/// The places in a team choice, from 0: one digit each, or separated by commas, or a list
/// in brackets, such as `[1, 2, 3, 4]`.
fn team(order: &str) -> Option<Vec<u8>> {
    let order = bracketed(order).unwrap_or(order);
    if order.contains(',') {
        order
            .split(',')
            .map(|place| from_one(place.trim().parse().ok()?))
            .collect()
    } else {
        order.chars().map(|c| from_one(c.to_digit(10)?)).collect()
    }
}

/// What's inside a team choice in brackets. Showdown doesn't drop the extra Pokémon from
/// one of these, as it does from other team choices, so the caller has to check its
/// length.
#[must_use]
pub fn bracketed(order: &str) -> Option<&str> {
    order
        .strip_prefix('[')
        .and_then(|inside| inside.strip_suffix(']'))
        .map(str::trim)
}

fn parse_slot(side: SideId, text: &str, names: Names<'_>) -> Option<SlotChoice> {
    if let Some(name) = text.strip_prefix("switch ")
        && name.parse::<u32>().is_err()
    {
        return names(name).map(SlotChoice::Switch);
    }
    let mut words = text.split(' ');
    let choice = match words.next()? {
        "pass" => SlotChoice::Pass,
        "default" => SlotChoice::Default,
        "switch" => SlotChoice::Switch(from_one(words.next()?.parse().ok()?)?),
        "move" => {
            let index = from_one(words.next()?.parse().ok()?)?;
            let mut target = None;
            let mut mega = false;
            for word in words.by_ref() {
                if word == "mega" && !mega {
                    mega = true;
                } else if target.is_none() && !mega {
                    target = Some(parse_target(side, word)?);
                } else {
                    return None;
                }
            }
            SlotChoice::Move {
                index,
                target,
                mega,
            }
        }
        _ => return None,
    };
    words.next().is_none().then_some(choice)
}

/// Showdown numbers targets from the user's point of view: 1 and 2 are the foe's
/// slots, -1 and -2 the user's own side's.
fn parse_target(side: SideId, text: &str) -> Option<Position> {
    let (side, slot) = match text.parse().ok()? {
        1 => (side.foe(), Slot::A),
        2 => (side.foe(), Slot::B),
        -1 => (side, Slot::A),
        -2 => (side, Slot::B),
        _ => return None,
    };
    Some(Position::new(side, slot))
}

/// Showdown counts from 1, and the engine from 0.
fn from_one(n: u32) -> Option<u8> {
    n.checked_sub(1).and_then(|n| n.try_into().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attack(index: u8, target: Option<Position>, mega: bool) -> SlotChoice {
        SlotChoice::Move {
            index,
            target,
            mega,
        }
    }

    fn no_names(_: &str) -> Option<u8> {
        None
    }

    fn parse(side: SideId, text: &str) -> Result<SideChoice, String> {
        super::parse(side, text, &no_names)
    }

    #[test]
    fn a_switch_can_name_the_pokemon() {
        let names = |name: &str| (name == "Mr. Mime").then_some(2);
        assert_eq!(
            super::parse(SideId::P1, "switch Mr. Mime, move 1", &names),
            Ok(SideChoice::Slots(vec![
                SlotChoice::Switch(2),
                attack(0, None, false)
            ]))
        );
        assert!(super::parse(SideId::P1, "switch Alakazam", &names).is_err());
    }

    #[test]
    fn choices_are_read() {
        let read = |text| parse(SideId::P1, text).unwrap();
        assert_eq!(read("team 3142"), SideChoice::Team(vec![2, 0, 3, 1]));
        assert_eq!(read("team [3, 1, 4]"), SideChoice::Team(vec![2, 0, 3]));
        assert_eq!(read("team 3,1"), SideChoice::Team(vec![2, 0]));
        assert_eq!(
            read("move 1, switch 3"),
            SideChoice::Slots(vec![attack(0, None, false), SlotChoice::Switch(2)])
        );
        assert_eq!(
            read("move 4 2 mega, move 2 -1"),
            SideChoice::Slots(vec![
                attack(3, Some(Position::P2B), true),
                attack(1, Some(Position::P1A), false),
            ])
        );
        assert_eq!(
            read("pass, default"),
            SideChoice::Slots(vec![SlotChoice::Pass, SlotChoice::Default])
        );
    }

    #[test]
    fn targets_depend_on_whose_choice_it_is() {
        let target = |side, text| match parse(side, text) {
            Ok(SideChoice::Slots(slots)) => match slots[..] {
                [SlotChoice::Move { target, .. }] => target,
                _ => None,
            },
            _ => None,
        };
        assert_eq!(target(SideId::P1, "move 1 1"), Some(Position::P2A));
        assert_eq!(target(SideId::P2, "move 1 1"), Some(Position::P1A));
        assert_eq!(target(SideId::P2, "move 1 -2"), Some(Position::P2B));
    }

    #[test]
    fn other_text_is_refused() {
        for text in [
            "",
            "move",
            "move 0",
            "move x",
            "move 1 3",
            "move 1 1 2",
            "move 1 mega mega",
            "switch",
            "switch 1 2",
            "pass 1",
            "team 10",
            "forfeit",
        ] {
            assert!(parse(SideId::P1, text).is_err(), "{text:?} was accepted");
        }
    }
}
