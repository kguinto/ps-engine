//! Reads choices in Showdown's syntax: `move 1 +2 mega, switch 3`.
//!
//! A switch can name the Pokémon instead, by its name or species, as Showdown allows:
//! `switch Alakazam`, and a move can be named instead of numbered: `move Nasty Plot`.
//! Which one that is depends on the battle, so the caller says.
//!
//! A move's target and `mega` are read from the end, as Showdown's `choose` reads them,
//! so each can come only once. Showdown's other words there, such as `megax`, `zmove` or
//! `terastallize`, ask for something Champions doesn't have, so a choice with one is
//! read as one the engine can't be given, which counts as refused as invalid. Showdown
//! refuses each of them as invalid too, though only after checking the move: one with a
//! disabled move would be refused as unavailable instead.

use ps_engine::{Position, SideChoice, SideId, Slot, SlotChoice};

/// Finds what a choice names by name, which depends on the battle.
#[derive(Clone, Copy)]
pub struct Names<'a> {
    /// A Pokémon to switch to, by its name or species: its place among the side's
    /// Pokémon, from 0.
    pub pokemon: &'a dyn Fn(&str) -> Option<u8>,
    /// A move, by its id, of the Pokémon making the choice, given by its place among the
    /// side's Pokémon on the field that can act, from 0: the move's place among its
    /// moves, from 0.
    pub moves: &'a dyn Fn(usize, &str) -> Option<u8>,
}

/// Reads one side's choice.
///
/// # Errors
///
/// If it isn't a choice in the form the harness writes, or one the engine can't be given.
pub fn parse(side: SideId, text: &str, names: Names<'_>) -> Result<SideChoice, String> {
    let error = || format!("can't read the choice {text:?}");
    if let Some(order) = text.strip_prefix("team ") {
        return team(order).map(SideChoice::Team).ok_or_else(error);
    }
    text.split(',')
        .enumerate()
        .map(|(i, part)| parse_slot(side, i, part.trim(), names))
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

fn parse_slot(side: SideId, place: usize, text: &str, names: Names<'_>) -> Option<SlotChoice> {
    if let Some(name) = text.strip_prefix("switch ")
        && name.parse::<u32>().is_err()
    {
        return (names.pokemon)(name).map(SlotChoice::Switch);
    }
    if let Some(data) = text.strip_prefix("move ") {
        return parse_move(side, place, data.trim(), names);
    }
    let mut words = text.split(' ');
    let choice = match words.next()? {
        "pass" => SlotChoice::Pass,
        "default" => SlotChoice::Default,
        "switch" => SlotChoice::Switch(from_one(words.next()?.parse().ok()?)?),
        _ => return None,
    };
    words.next().is_none().then_some(choice)
}

/// Words that can end a move choice in Showdown and ask for something Champions doesn't
/// have.
const OTHER_EVENTS: [&str; 9] = [
    "megax",
    "megay",
    "zmove",
    "ultra",
    "dynamax",
    "gigantamax",
    "max",
    "terastal",
    "terastallize",
];

/// A move choice after `move `: the move, by number or name, then a target and `mega`,
/// each at most once, in either order.
fn parse_move(side: SideId, place: usize, data: &str, names: Names<'_>) -> Option<SlotChoice> {
    let mut data = data;
    let mut target = None;
    let mut mega = false;
    while let Some((rest, last)) = data.rsplit_once(' ') {
        let is_target = last.strip_prefix(['+', '-']).unwrap_or(last).len() == 1
            && matches!(last.chars().last(), Some('1'..='3'))
            // Showdown's exception, so that Conversion 2 isn't read as a target.
            && ps_data::to_id(data) != "conversion2";
        if is_target {
            if target.is_some() {
                return None;
            }
            target = Some(parse_target(side, last)?);
        } else if last == "mega" {
            if mega {
                return None;
            }
            mega = true;
        } else if OTHER_EVENTS.contains(&last) {
            return None;
        } else {
            break;
        }
        data = rest.trim_end();
    }
    let index = if !data.is_empty() && data.bytes().all(|b| b.is_ascii_digit()) {
        from_one(data.parse().ok()?)?
    } else {
        let mut id = ps_data::to_id(data);
        if id.starts_with("hiddenpower") {
            "hiddenpower".clone_into(&mut id);
        }
        (names.moves)(place, &id)?
    };
    Some(SlotChoice::Move {
        index,
        target,
        mega,
    })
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

    fn no_pokemon(_: &str) -> Option<u8> {
        None
    }

    /// Each Pokémon choosing knows Nasty Plot and Hidden Power, in that order.
    fn moves(_: usize, id: &str) -> Option<u8> {
        ["nastyplot", "hiddenpower"]
            .iter()
            .position(|known| *known == id)
            .and_then(|i| u8::try_from(i).ok())
    }

    fn parse(side: SideId, text: &str) -> Result<SideChoice, String> {
        let names = Names {
            pokemon: &no_pokemon,
            moves: &moves,
        };
        super::parse(side, text, names)
    }

    #[test]
    fn a_switch_can_name_the_pokemon() {
        let pokemon = |name: &str| (name == "Mr. Mime").then_some(2);
        let names = Names {
            pokemon: &pokemon,
            moves: &moves,
        };
        assert_eq!(
            super::parse(SideId::P1, "switch Mr. Mime, move 1", names),
            Ok(SideChoice::Slots(vec![
                SlotChoice::Switch(2),
                attack(0, None, false)
            ]))
        );
        assert!(super::parse(SideId::P1, "switch Alakazam", names).is_err());
    }

    #[test]
    fn a_move_can_be_named() {
        let read = |text| parse(SideId::P1, text).unwrap();
        assert_eq!(
            read("move Nasty Plot mega, move nastyplot 1"),
            SideChoice::Slots(vec![
                attack(0, None, true),
                attack(0, Some(Position::P2A), false),
            ])
        );
        // Showdown reads every Hidden Power by type as Hidden Power.
        assert_eq!(
            read("move hiddenpowerfire"),
            SideChoice::Slots(vec![attack(1, None, false)])
        );
        assert!(parse(SideId::P1, "move Body Slam").is_err());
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
            read("move 4 mega +2"),
            SideChoice::Slots(vec![attack(3, Some(Position::P2B), true)])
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
            "move 1 megax",
            "move 1 megay mega",
            "move 1 1 mega 2",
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
