//! Writes the engine's log as Showdown's raw log: `|switch|p1a: Chompy|Garchomp, L50, M|183/183`.
//!
//! Each line is its kind's name, then its arguments, joined by `|`. A line only one side
//! sees exactly, such as one with HP, is written as Showdown does: `|split|p1`, the line
//! that side sees, then the one everyone else sees.
//!
//! Showdown names an effect on its own by its name (`White Herb`), and after `[from]`
//! with its kind (`item: White Herb`). Lines about a field or side name a move with its
//! kind, as `move: Electric Terrain`, and a few lines of other kinds do too. A species
//! after `[from]` has its kind as well: `pokemon: Mimikyu-Busted`. The checker
//! only applies a default per line kind: where Showdown differs for one effect, the
//! engine says so with `Arg::BareEffect` or `Arg::KindedEffect`.
//!
//! Pokémon are named as they were when the line was written, from the state after the
//! step for what can't change: their names, genders and whether they're shiny.

use ps_engine::{Arg, BattleState, BoostStat, Effect, Line, LineKind, LogEntry, PokemonRef, Tag};

use super::text;

/// Which half of a split line is being written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Half {
    Secret,
    Public,
}

/// The raw log, with both halves of each split line.
///
/// # Errors
///
/// For something this doesn't know how Showdown writes yet, named.
pub fn lines(log: &[LogEntry], state: &BattleState) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    for entry in log {
        match entry {
            LogEntry::Line(line) => lines.push(write(line, state, Half::Secret)?),
            LogEntry::Split {
                side,
                secret,
                public,
            } => {
                lines.push(format!("|split|{side}"));
                lines.push(write(secret, state, Half::Secret)?);
                lines.push(match public {
                    Some(public) => write(public, state, Half::Public)?,
                    None => String::new(),
                });
            }
        }
    }
    Ok(lines)
}

fn write(line: &Line, state: &BattleState, half: Half) -> Result<String, String> {
    let mut text = format!("|{}", kind(line.kind)?);
    for (i, arg) in line.args.iter().enumerate() {
        text.push('|');
        // What an `-activate`, `-start`, `-end`, `-block`, `cant` or `-fail` line is about is
        // named with its kind, unlike the rest of it:
        // `-activate|p1a: Snorlax|move: Spite|Recover|4`,
        // `cant|p1a: Snorlax|move: Imprison|Nasty Plot`,
        // `-fail|p1a: Sceptile|move: Shed Tail|[weak]`.
        let full = matches!(
            line.kind,
            LineKind::Activate
                | LineKind::VolatileStart
                | LineKind::VolatileEnd
                | LineKind::Cant
                | LineKind::Block
                | LineKind::Fail
        ) && i == 1;
        match arg {
            Arg::Effect(effect) if full => text.push_str(&text::full_effect(*effect)?),
            _ => text.push_str(&self::arg(arg, line.kind, state, half)?),
        }
    }
    Ok(text)
}

/// An argument as Showdown writes it in a line of `kind`.
///
/// A kind of argument the checker doesn't know yet is an error, [`unwritten`]: the tests
/// fail if there is one.
fn arg(arg: &Arg, kind: LineKind, state: &BattleState, half: Half) -> Result<String, String> {
    Ok(match arg {
        Arg::Pokemon(pokemon) => pokemon_name(pokemon, state),
        Arg::Details(pokemon) => {
            let real = state.pokemon(pokemon.looks_like);
            text::details(pokemon.species, real.gender(), real.shiny())
        }
        // A side that a condition is on is named with its player: `p1: Red`.
        Arg::Side(side) if matches!(kind, LineKind::SideStart | LineKind::SideEnd) => {
            format!("{side}: {}", state.side(*side).name())
        }
        Arg::Side(side) => side.to_string(),
        // The engine says where Showdown leaves the kind out or puts it in; elsewhere, a
        // line names a field's or side's effect with it, and any other effect without.
        Arg::Effect(effect) => match (kind, effect) {
            (
                LineKind::FieldStart
                | LineKind::FieldEnd
                | LineKind::FieldActivate
                | LineKind::SideStart
                | LineKind::SideEnd,
                Effect::Move(_),
            ) => text::full_effect(*effect)?,
            _ => text::effect(*effect)?,
        },
        Arg::BareEffect(effect) => text::effect(*effect)?,
        Arg::KindedEffect(effect) => text::full_effect(*effect)?,
        Arg::Hp(hp) => match half {
            Half::Secret => text::exact_hp(hp.hp, hp.max_hp, hp.status),
            Half::Public => text::shared_hp(hp.hp, hp.max_hp, hp.status),
        },
        Arg::Stat(stat) => stat_name(*stat).to_owned(),
        Arg::Tag(tag, value) => {
            let value = match value.as_deref() {
                None => None,
                // After `[from]`, an effect has its kind unless the engine says it doesn't.
                Some(Arg::Effect(effect) | Arg::KindedEffect(effect)) => {
                    Some(text::full_effect(*effect)?)
                }
                // A species as a cause too: `[from] pokemon: Mimikyu-Busted`.
                Some(Arg::Species(species)) => {
                    Some(format!("pokemon: {}", text::species(*species)))
                }
                Some(other) => Some(self::arg(other, kind, state, half)?),
            };
            let tag = tag_name(*tag).ok_or_else(|| format!("how Showdown writes {tag:?}"))?;
            value.map_or_else(|| format!("[{tag}]"), |value| format!("[{tag}] {value}"))
        }
        Arg::Species(species) => text::species(*species),
        Arg::Number(n) => n.to_string(),
        // A move's condition is named as the move, without its kind.
        Arg::MoveCondition(id) => text::effect(Effect::Move(*id))?,
        Arg::Text(text) => text.to_string(),
        // A kind added to the engine since.
        _ => return Err(unwritten(arg)),
    })
}

/// The error for a kind of argument the checker doesn't know how to write.
fn unwritten(arg: &Arg) -> String {
    format!("how Showdown writes {arg:?}")
}

/// `p1a: Chompy` on the field, `p1: Chompy` off it.
fn pokemon_name(pokemon: &PokemonRef, state: &BattleState) -> String {
    let name = state.pokemon(pokemon.looks_like).name();
    match pokemon.position {
        Some(position) => format!("{position}: {name}"),
        None => format!("{}: {name}", pokemon.looks_like.side),
    }
}

/// A stat as Showdown's log names it, such as `atk`.
pub(crate) const fn stat_name(stat: BoostStat) -> &'static str {
    match stat {
        BoostStat::Atk => "atk",
        BoostStat::Def => "def",
        BoostStat::Spa => "spa",
        BoostStat::Spd => "spd",
        BoostStat::Spe => "spe",
        BoostStat::Accuracy => "accuracy",
        BoostStat::Evasion => "evasion",
    }
}

/// A tag as Showdown writes it in brackets, or `None` for one the checker doesn't know
/// yet: the tests fail if there is one.
const fn tag_name(tag: Tag) -> Option<&'static str> {
    Some(match tag {
        Tag::From => "from",
        Tag::Of => "of",
        Tag::Silent => "silent",
        Tag::Still => "still",
        Tag::Miss => "miss",
        Tag::Ohko => "ohko",
        Tag::NoTarget => "notarget",
        Tag::Anim => "anim",
        Tag::Spread => "spread",
        Tag::Upkeep => "upkeep",
        Tag::Msg => "msg",
        Tag::Eat => "eat",
        Tag::Weaken => "weaken",
        Tag::Broken => "broken",
        Tag::Fatigue => "fatigue",
        Tag::Wisher => "wisher",
        Tag::PartiallyTrapped => "partiallytrapped",
        Tag::Damage => "damage",
        Tag::Interrupt => "interrupt",
        Tag::Move => "move",
        Tag::Premajor => "premajor",
        Tag::Weak => "weak",
        Tag::Ability => "ability",
        // A tag added to the engine since.
        _ => return None,
    })
}

/// The name Showdown gives a kind of line.
fn kind(kind: LineKind) -> Result<&'static str, String> {
    Ok(match kind {
        LineKind::Spacer => "",
        LineKind::Player => "player",
        LineKind::TeamSize => "teamsize",
        LineKind::GameType => "gametype",
        LineKind::Gen => "gen",
        LineKind::Tier => "tier",
        LineKind::Rule => "rule",
        LineKind::ClearPoke => "clearpoke",
        LineKind::Poke => "poke",
        LineKind::TeamPreview => "teampreview",
        LineKind::Start => "start",
        LineKind::Turn => "turn",
        LineKind::Upkeep => "upkeep",
        LineKind::Move => "move",
        LineKind::Anim => "-anim",
        LineKind::Cant => "cant",
        LineKind::Fail => "-fail",
        LineKind::Miss => "-miss",
        LineKind::Damage => "-damage",
        LineKind::SuperEffective => "-supereffective",
        LineKind::Resisted => "-resisted",
        LineKind::Crit => "-crit",
        LineKind::Immune => "-immune",
        LineKind::Ohko => "-ohko",
        LineKind::HitCount => "-hitcount",
        LineKind::Status => "-status",
        LineKind::CureStatus => "-curestatus",
        LineKind::Hint => "-hint",
        LineKind::Heal => "-heal",
        LineKind::SetHp => "-sethp",
        LineKind::Activate => "-activate",
        LineKind::Block => "-block",
        LineKind::SingleMove => "-singlemove",
        LineKind::SingleTurn => "-singleturn",
        LineKind::ZBroken => "-zbroken",
        LineKind::VolatileStart => "-start",
        LineKind::VolatileEnd => "-end",
        LineKind::MustRecharge => "-mustrecharge",
        LineKind::Switch => "switch",
        LineKind::Drag => "drag",
        LineKind::Faint => "faint",
        LineKind::Win => "win",
        LineKind::Tie => "tie",
        LineKind::DetailsChange => "detailschange",
        LineKind::Replace => "replace",
        LineKind::FormeChange => "-formechange",
        LineKind::Mega => "-mega",
        LineKind::Transform => "-transform",
        LineKind::Prepare => "-prepare",
        LineKind::Ability => "-ability",
        LineKind::EndAbility => "-endability",
        LineKind::Boost => "-boost",
        LineKind::Unboost => "-unboost",
        LineKind::SetBoost => "-setboost",
        LineKind::ClearBoost => "-clearboost",
        LineKind::ClearAllBoost => "-clearallboost",
        LineKind::ClearNegativeBoost => "-clearnegativeboost",
        LineKind::CopyBoost => "-copyboost",
        LineKind::InvertBoost => "-invertboost",
        LineKind::Swap => "swap",
        LineKind::SwapBoost => "-swapboost",
        LineKind::Item => "-item",
        LineKind::EndItem => "-enditem",
        LineKind::Weather => "-weather",
        LineKind::FieldStart => "-fieldstart",
        LineKind::FieldEnd => "-fieldend",
        LineKind::FieldActivate => "-fieldactivate",
        LineKind::SideStart => "-sidestart",
        LineKind::SideEnd => "-sideend",
        LineKind::SwapSideConditions => "-swapsideconditions",
        other => return Err(format!("how Showdown writes a {other:?} line")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::set_up;
    use crate::recording::tests::example;

    #[test]
    fn every_arg_is_written() {
        let (scenario, _) = example();
        let state = set_up(&scenario).unwrap();
        let unwritten: Vec<Arg> = ps_engine::variant_examples::args()
            .into_iter()
            .filter(|example| {
                arg(example, LineKind::Move, &state, Half::Secret) == Err(unwritten(example))
            })
            .collect();
        assert!(unwritten.is_empty(), "no way to write {unwritten:?}");
    }

    #[test]
    fn every_tag_is_named() {
        let unnamed: Vec<Tag> = ps_engine::variant_examples::tags()
            .into_iter()
            .filter(|tag| tag_name(*tag).is_none())
            .collect();
        assert!(unnamed.is_empty(), "no names for {unnamed:?}");
    }
}
