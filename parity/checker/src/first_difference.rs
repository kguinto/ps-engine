//! What kind of first difference a battle has, as text that battles going wrong the same
//! way share, so that one bug in many new random battles is one group in
//! `cargo xtask parity explore`'s report, not a hundred.
//!
//! A [`Verdict`] says exactly where a battle first differs: which step, which line, which
//! Pokémon. [`key`] keeps what a bug is likely to have in common and drops the rest. The
//! step's number and a line's place in it go; a log line keeps its message and effects but
//! not who it's about, nor HP or other numbers; a path into the state or a request loses
//! its numbers, such as which Pokémon in the team; a roll keeps how many results each side
//! could have, not which it got; a tie keeps its kind but not its turn or Pokémon. An
//! unported reason is kept whole, as the status page ranks them.
//!
//! It's a guess at what a bug is, so two bugs can share a group, and one bug can make
//! several. The report gives each group's smallest example to start from.

use crate::verdict::{Difference, Mismatch, Part, Place, Value, Verdict};

/// The group a verdict goes in, or `None` for a match. The text starts with the verdict's
/// kind: `mismatch: log: showdown |-crit|<pokemon> / engine |-damage|<pokemon>|<n>`, or
/// `unported: move:foo`.
#[must_use]
pub fn key(verdict: &Verdict) -> Option<String> {
    let kind = verdict.kind().name();
    match verdict {
        Verdict::Match => None,
        Verdict::Unported(what) => Some(format!("{kind}: {what}")),
        Verdict::Mismatch(Mismatch::Failure(failure)) => {
            let why = failure.why.lines().next().unwrap_or_default();
            Some(format!("{kind}: {}", without_digits(why)))
        }
        Verdict::Mismatch(Mismatch::Difference(difference)) => {
            Some(format!("{kind}: {}", difference_key(difference)))
        }
    }
}

fn difference_key(difference: &Difference) -> String {
    let Difference {
        place,
        showdown,
        engine,
        ..
    } = difference;
    let part = match place {
        Place::Setup { path, .. } => return format!("setup {}", without_digits(path)),
        Place::Step { part, .. } => part,
    };
    match part {
        Part::Roll(_) => format!(
            "rolls: showdown {} / engine {}",
            roll(showdown),
            roll(engine)
        ),
        Part::Tie(name) => format!("ties {}", without_positions(name)),
        Part::Line(_) => format!("log: showdown {} / engine {}", line(showdown), line(engine)),
        Part::Requests(path) => format!("requests {}", without_digits(path)),
        Part::State(path) => format!("state {}", without_digits(path)),
        Part::Refusal(_) => "refused choice".to_owned(),
        Part::RefusalRequest(_, path) => {
            format!(
                "the request after a refused choice {}",
                without_digits(path)
            )
        }
    }
}

/// A roll as how many results it could have had.
fn roll(value: &Value) -> String {
    match value {
        Value::Roll(roll) => format!("1 of {}", roll.0),
        other => other.to_string(),
    }
}

/// A log line without who it's about or its numbers.
fn line(value: &Value) -> String {
    let Value::Text(text) = value else {
        return value.to_string();
    };
    text.split('|').map(field).collect::<Vec<_>>().join("|")
}

/// One field of a log line, such as `p1a: Garchomp` or `[of] p2a: Snorlax`, without the
/// parts that differ from battle to battle.
fn field(field: &str) -> String {
    // A tag such as `[of] ` or `[from] ` says what the rest is, so it stays.
    if let Some(rest) = field.strip_prefix('[')
        && let Some((tag, value)) = rest.split_once("] ")
    {
        return format!("[{tag}] {}", field_value(value));
    }
    field_value(field)
}

fn field_value(value: &str) -> String {
    if is_pokemon(value) {
        "<pokemon>".to_owned()
    } else if value.starts_with(|c: char| c.is_ascii_digit())
        && value
            .split(' ')
            .next()
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit() || c == '/'))
    {
        // HP, such as `55/100 par` or `0 fnt`, or another number.
        "<n>".to_owned()
    } else if value.contains(", L") {
        // A Pokémon's details, such as `Garchomp, L50, M`.
        "<details>".to_owned()
    } else {
        value.to_owned()
    }
}

/// Whether a field names a Pokémon or a side, such as `p1a: Garchomp` or `p2: Blue`.
fn is_pokemon(value: &str) -> bool {
    let Some(rest) = value.strip_prefix('p') else {
        return false;
    };
    let mut chars = rest.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_digit()) {
        return false;
    }
    let rest = chars.as_str();
    let rest = rest
        .strip_prefix(|c: char| c.is_ascii_lowercase())
        .unwrap_or(rest);
    rest.starts_with(": ")
}

/// A tie's name without its turn or who it's after, such as `t*:after-p*:move-order` for
/// `t3:after-p2a:move-order`. A position is only one Champions uses, `p1a` to `p2d`, as a
/// word of its own, so a move or effect such as `p2e` or `sp1a` keeps its letters.
fn without_positions(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let word = |i: usize| chars.get(i).is_none_or(|c| !c.is_ascii_alphanumeric());
    let mut out = String::with_capacity(name.len());
    let mut i = 0;
    while i < chars.len() {
        let is_position = chars[i] == 'p'
            && matches!(chars.get(i + 1), Some('1' | '2'))
            && matches!(chars.get(i + 2), Some('a'..='d'))
            && (i == 0 || word(i - 1))
            && word(i + 3);
        if is_position {
            out.push_str("p*");
            i += 3;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    without_digits(&out)
}

/// Text with each run of digits as `*`, so that `/p1/side/pokemon/2/hp` and
/// `/p1/side/pokemon/5/hp` are the same.
pub(crate) fn without_digits(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_digits = false;
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                out.push('*');
            }
            in_digits = true;
        } else {
            out.push(c);
            in_digits = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::Roll;
    use crate::verdict::tests::{failed, line_differs, unported};

    fn differs(part: Part, showdown: Value, engine: Value) -> Verdict {
        Verdict::Mismatch(Mismatch::Difference(Difference {
            place: Place::Step { index: 7, part },
            showdown,
            engine,
            before: vec![],
        }))
    }

    #[test]
    fn a_match_has_no_group() {
        assert_eq!(key(&Verdict::Match), None);
    }

    #[test]
    fn log_lines_lose_who_and_how_much_but_keep_what() {
        let a = line_differs(
            3,
            4,
            "|-damage|p2a: Arcanine|60/197|[from] item: Rocky Helmet|[of] p1b: Garchomp",
            "|-heal|p2a: Arcanine|80/197 brn",
        );
        let b = line_differs(
            9,
            2,
            "|-damage|p1b: Snorlax|0 fnt|[from] item: Rocky Helmet|[of] p2a: Kangaskhan",
            "|-heal|p1b: Snorlax|1/100",
        );
        let expected = "mismatch: log: showdown |-damage|<pokemon>|<n>|[from] item: Rocky \
                        Helmet|[of] <pokemon> / engine |-heal|<pokemon>|<n>";
        assert_eq!(key(&a).unwrap(), expected);
        assert_eq!(key(&b).unwrap(), expected);
        let other = line_differs(3, 4, "|-damage|p2a: Arcanine|60/197", "|-heal|p2a: x|1");
        assert_ne!(key(&other), key(&a));
    }

    #[test]
    fn switches_lose_the_pokemon_details() {
        let verdict = line_differs(
            1,
            1,
            "|switch|p1a: Garchomp|Garchomp, L50, M|100/100",
            "|switch|p1a: Snorlax|Snorlax, L50, F|100/100",
        );
        assert_eq!(
            key(&verdict).unwrap(),
            "mismatch: log: showdown |switch|<pokemon>|<details>|<n> / engine \
             |switch|<pokemon>|<details>|<n>"
        );
    }

    #[test]
    fn a_missing_line_is_nothing() {
        let verdict = differs(
            Part::Line(5),
            Value::Text("|-crit|p2a: Arcanine".to_owned()),
            Value::Nothing,
        );
        assert_eq!(
            key(&verdict).unwrap(),
            "mismatch: log: showdown |-crit|<pokemon> / engine (nothing)"
        );
    }

    #[test]
    fn paths_and_ties_lose_their_numbers() {
        let text = || Value::Text("1".to_owned());
        let state = |path: &str| differs(Part::State(path.to_owned()), text(), text());
        assert_eq!(
            key(&state("/p1/side/pokemon/2/hp")),
            key(&state("/p1/side/pokemon/5/hp"))
        );
        assert_eq!(
            key(&state("/p1/side/pokemon/2/hp")).unwrap(),
            "mismatch: state /p*/side/pokemon/*/hp"
        );
        let tie = |name: &str| differs(Part::Tie(name.to_owned()), text(), text());
        assert_eq!(
            key(&tie("t3:after-p2a:move-order")),
            key(&tie("t12:after-p1b:move-order"))
        );
        assert_eq!(
            key(&tie("t3:p1b:fling:effect-order")).unwrap(),
            "mismatch: ties t*:p*:fling:effect-order"
        );
        // Only p1a to p2d, as words, are positions: other letters stay.
        assert_eq!(
            key(&tie("t3:p1x:p2e:sp1a:p1ab:move-order")).unwrap(),
            "mismatch: ties t*:p*x:p*e:sp*a:p*ab:move-order"
        );
        let request = differs(Part::Requests("/p2/active/0".to_owned()), text(), text());
        assert_eq!(key(&request).unwrap(), "mismatch: requests /p*/active/*");
    }

    #[test]
    fn rolls_keep_how_many_results_not_which() {
        let rolled = |possible, number| Value::Roll(Roll(possible, number));
        let a = differs(Part::Roll(2), rolled(16, 3), rolled(100, 7));
        let b = differs(Part::Roll(5), rolled(16, 12), rolled(100, 0));
        assert_eq!(key(&a), key(&b));
        assert_eq!(
            key(&a).unwrap(),
            "mismatch: rolls: showdown 1 of 16 / engine 1 of 100"
        );
        let c = differs(Part::Roll(2), rolled(16, 3), Value::Nothing);
        assert_ne!(key(&a), key(&c));
    }

    #[test]
    fn failures_keep_their_first_line_without_numbers() {
        assert_eq!(
            key(&failed(Some(4), "refused p1's move 2\nmore")),
            key(&failed(None, "refused p1's move 3"))
        );
        assert_eq!(
            key(&failed(None, "refused p1's move 3")).unwrap(),
            "mismatch: refused p*'s move *"
        );
    }

    #[test]
    fn unported_reasons_are_kept_whole() {
        assert_eq!(
            key(&unported("move:batonpass")).unwrap(),
            "unported: move:batonpass"
        );
    }

    #[test]
    fn only_pokemon_and_sides_are_names() {
        assert!(is_pokemon("p1a: Garchomp"));
        assert!(is_pokemon("p2: Blue"));
        assert!(!is_pokemon("pp: 3"));
        assert!(!is_pokemon("p1a:thunderbolt"));
        assert!(!is_pokemon("move: Protect"));
    }
}
