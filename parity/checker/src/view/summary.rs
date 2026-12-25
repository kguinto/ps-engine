//! A battle in words: what each move did, turn by turn.
//!
//! It's read from Showdown's log, for finding the right place quickly. It leaves out
//! blank lines, `|split|` lines, the public copy of each HP line, and some details, such
//! as whose ability did it. It shows any line it has no words for as it is. Nothing is
//! compared here: the exact lines are one click away.

use super::{Row, View};

/// One turn. The start of the battle, before turn 1, is turn 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Its number.
    pub number: u32,
    /// The steps it holds, by their place in the view.
    pub steps: Vec<usize>,
    /// What happened in it, in order.
    pub parts: Vec<Part>,
}

/// A move and what it did, or another part of a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Such as `p2a Garchomp: Rock Slide`, or `End of turn`.
    pub title: String,
    /// The move's name, if it's a move.
    pub used: Option<String>,
    /// The step and number of the line that says it's used.
    pub line: Option<(usize, usize)>,
    /// What happened.
    pub lines: Vec<Line>,
}

/// One line of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The step it's in.
    pub step: usize,
    /// Its number in the step.
    pub number: usize,
    /// What it says.
    pub words: String,
    /// Whether that's the line as it is, for want of words.
    pub raw: bool,
}

/// The battle, turn by turn.
#[must_use]
pub fn turns(view: &View) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    for (step, laid_out) in view.steps.iter().enumerate() {
        let mut turn = match turns.pop_if(|turn| turn.number == laid_out.turn) {
            Some(turn) => turn,
            None => Turn {
                number: laid_out.turn,
                steps: Vec::new(),
                parts: Vec::new(),
            },
        };
        turn.steps.push(step);
        let lines = laid_out.rows.iter().filter_map(|row| match row {
            Row::Line { number, text } => Some((*number, text.as_str())),
            _ => None,
        });
        add_step(&mut turn, step, lines);
        turns.push(turn);
    }
    for turn in &mut turns {
        turn.parts
            .retain(|part| part.used.is_some() || !part.lines.is_empty());
    }
    turns
}

fn add_step<'a>(turn: &mut Turn, step: usize, lines: impl Iterator<Item = (usize, &'a str)>) {
    let part = |title: &str| Part {
        title: title.to_owned(),
        used: None,
        line: None,
        lines: Vec::new(),
    };
    let mut started = false;
    // After `|split|` come the private line, then its public copy: how many of the two are
    // still to come.
    let mut of_split = 0;
    for (number, text) in lines {
        let public = of_split == 1;
        of_split = usize::saturating_sub(of_split, 1);
        let fields: Vec<_> = text.split('|').skip(1).collect();
        let kind = fields.first().copied().unwrap_or_default();
        match kind {
            "split" => {
                of_split = 2;
                continue;
            }
            _ if public => continue,
            "" => {
                // A blank line comes before the moves, and again after them.
                if started && turn.number > 0 {
                    turn.parts.push(part("End of turn"));
                }
                continue;
            }
            "upkeep" | "turn" | "start" | "teamsize" | "clearpoke" | "gen" | "gametype" => continue,
            "move" if fields.len() > 2 => {
                let mut used = part(&format!("{}: {}", who(fields[1]), fields[2]));
                used.used = Some(fields[2].to_owned());
                used.line = Some((step, number));
                turn.parts.push(used);
                started = true;
                continue;
            }
            _ => {}
        }
        if !started {
            turn.parts.push(part(match (turn.number, step) {
                (0, 0) => "Team preview",
                (0, _) => "Leads",
                // The turn stopped for someone to choose a Pokémon, after one fainted or with
                // a move such as U-turn.
                _ if turn.steps.len() > 1 => "Coming in",
                _ => "Before the moves",
            }));
            started = true;
        }
        let words = say(kind, &fields[1..]);
        let raw = words.is_none();
        let line = Line {
            step,
            number,
            words: words.unwrap_or_else(|| text.to_owned()),
            raw,
        };
        if let Some(part) = turn.parts.last_mut() {
            part.lines.push(line);
        }
    }
}

/// `p1a Snorlax` for `p1a: Snorlax`. The position stays, since both sides can have one.
fn who(ident: &str) -> String {
    ident.replacen(": ", " ", 1)
}

/// A line in words, or `None` if there are none for it.
fn say(kind: &str, fields: &[&str]) -> Option<String> {
    let field = |at: usize| fields.get(at).copied();
    let from = fields
        .iter()
        .find_map(|field| field.strip_prefix("[from] "))
        .map_or_else(String::new, |from| format!(" ({from})"));
    let hp = |text: &str| match text {
        "0 fnt" => "0 HP".to_owned(),
        text => match text.split_once(' ') {
            Some((hp, status)) => format!("{hp} HP, {status}"),
            None => format!("{text} HP"),
        },
    };
    // These aren't about a Pokémon. Every other line starts with one.
    match (kind, field(0)?) {
        ("-weather", "none") => return Some("The weather clears".to_owned()),
        ("-weather", weather) => return Some(format!("Weather: {weather}{from}")),
        ("win", player) => return Some(format!("{player} wins")),
        _ => {}
    }
    let pokemon = who(field(0)?);
    Some(match kind {
        "switch" | "drag" => format!("{pokemon} comes in, {}", hp(field(2)?)),
        "-damage" => format!("{pokemon} is down to {}{from}", hp(field(1)?)),
        "-heal" => format!("{pokemon} heals to {}{from}", hp(field(1)?)),
        "-sethp" => format!("{pokemon} is set to {}{from}", hp(field(1)?)),
        "-boost" => format!("{pokemon}: {} +{}{from}", field(1)?, field(2)?),
        "-unboost" => format!("{pokemon}: {} −{}{from}", field(1)?, field(2)?),
        "-status" => format!("{pokemon} gets status {}{from}", field(1)?),
        "-curestatus" => format!("{pokemon} is cured of {}{from}", field(1)?),
        "faint" => format!("{pokemon} faints"),
        "cant" => format!("{pokemon} can't move: {}", field(1)?),
        "-supereffective" => format!("Super effective on {pokemon}"),
        "-resisted" => format!("Resisted by {pokemon}"),
        "-immune" => format!("{pokemon} is immune{from}"),
        "-crit" => format!("Critical hit on {pokemon}"),
        "-miss" => match field(1).filter(|target| !target.starts_with('[')) {
            Some(target) => format!("{pokemon} misses {}", who(target)),
            None => format!("{pokemon} misses"),
        },
        "-fail" => format!("It fails on {pokemon}"),
        "-ability" => format!("{pokemon} shows {}", field(1)?),
        "-item" => format!("{pokemon} has {}{from}", field(1)?),
        "-enditem" => format!("{pokemon} loses {}{from}", field(1)?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::view;

    /// A turn with these lines in one step.
    fn turn(number: u32, lines: &[&str]) -> Vec<(String, Vec<(usize, String)>)> {
        let mut view = view();
        view.steps.truncate(1);
        view.steps[0].turn = number;
        view.steps[0].rows = lines
            .iter()
            .enumerate()
            .map(|(at, text)| Row::Line {
                number: at + 1,
                text: (*text).to_owned(),
            })
            .collect();
        let part = |part: Part| {
            let lines = part.lines.into_iter().map(|line| (line.number, line.words));
            (part.title, lines.collect())
        };
        let mut turns = turns(&view);
        turns.remove(0).parts.into_iter().map(part).collect()
    }

    #[test]
    fn a_turn_is_split_by_move_and_hp_is_said_once() {
        let parts = turn(
            1,
            &[
                "|",
                "|move|p2a: Garchomp|Rock Slide|p1b: Metagross|[spread] p1a,p1b",
                "|-resisted|p1b: Metagross|1",
                "|split|p1",
                "|-damage|p1a: Snorlax|195/235 brn",
                "|-damage|p1a: Snorlax|82/100 brn",
                "|split|p1",
                "|-damage|p1b: Metagross|0 fnt",
                "|-damage|p1b: Metagross|0 fnt",
                "|faint|p1b: Metagross",
                "|move|p1a: Snorlax|Protect|p1a: Snorlax",
                "|",
                "|split|p1",
                "|-heal|p1a: Snorlax|209/235|[from] item: Leftovers",
                "|-heal|p1a: Snorlax|88/100|[from] item: Leftovers",
                "|upkeep",
                "|turn|2",
            ],
        );
        let line = |number: usize, words: &str| (number, words.to_owned());
        assert_eq!(
            parts,
            [
                (
                    "p2a Garchomp: Rock Slide".to_owned(),
                    vec![
                        line(3, "Resisted by p1b Metagross"),
                        line(5, "p1a Snorlax is down to 195/235 HP, brn"),
                        line(8, "p1b Metagross is down to 0 HP"),
                        line(10, "p1b Metagross faints"),
                    ]
                ),
                ("p1a Snorlax: Protect".to_owned(), vec![]),
                (
                    "End of turn".to_owned(),
                    vec![line(
                        14,
                        "p1a Snorlax heals to 209/235 HP (item: Leftovers)"
                    )]
                ),
            ]
        );
    }

    #[test]
    fn a_line_without_words_is_shown_as_it_is() {
        let parts = turn(3, &["|-something|p1a: Snorlax", "|-damage|p1a: Snorlax"]);
        assert_eq!(parts[0].0, "Before the moves");
        assert_eq!(parts[0].1[0].1, "|-something|p1a: Snorlax");
        // One with a part missing, too.
        assert_eq!(parts[0].1[1].1, "|-damage|p1a: Snorlax");
    }

    #[test]
    fn a_line_that_is_not_about_a_pokemon_has_words_too() {
        assert_eq!(say("win", &["Red"]).unwrap(), "Red wins");
        assert_eq!(say("-weather", &["none"]).unwrap(), "The weather clears");
        let rain = say("-weather", &["RainDance", "[from] ability: Drizzle"]);
        assert_eq!(rain.unwrap(), "Weather: RainDance (ability: Drizzle)");
        assert_eq!(say("win", &[]), None);
    }

    #[test]
    fn a_pokemon_coming_in_partway_through_a_turn_has_a_part_of_its_own() {
        let mut view = view();
        let mut step = view.steps[0].clone();
        step.turn = 4;
        let lines = |lines: &[&str]| -> Vec<Row> {
            let line = |(at, text): (usize, &&str)| Row::Line {
                number: at + 1,
                text: (*text).to_owned(),
            };
            lines.iter().enumerate().map(line).collect()
        };
        let mut second = step.clone();
        step.rows = lines(&[
            "|",
            "|switch|p1b: Mawile|Mawile, L50, F|157/157",
            "|move|p2a: Scizor|U-turn|p1a: Snorlax",
        ]);
        second.rows = lines(&[
            "|",
            "|split|p2",
            "|switch|p2a: Rotom|Rotom-Mow, L50|157/157|[from] U-turn",
            "|switch|p2a: Rotom|Rotom-Mow, L50|100/100|[from] U-turn",
            "|move|p1a: Snorlax|Protect|p1a: Snorlax",
            "|",
            "|-weather|RainDance|[upkeep]",
            "|upkeep",
        ]);
        view.steps = vec![step, second];
        let turns = turns(&view);
        assert_eq!(turns.len(), 1);
        let titles: Vec<_> = turns[0].parts.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Before the moves",
                "p2a Scizor: U-turn",
                "Coming in",
                "p1a Snorlax: Protect",
                "End of turn"
            ]
        );
        assert_eq!(turns[0].parts[2].lines.len(), 1);
    }

    #[test]
    fn steps_in_one_turn_go_together() {
        let view = view();
        let turns = turns(&view);
        let steps: Vec<_> = turns.iter().flat_map(|turn| turn.steps.clone()).collect();
        assert_eq!(steps, (0..view.steps.len()).collect::<Vec<_>>());
        assert!(turns.windows(2).all(|pair| pair[0].number < pair[1].number));
    }
}
