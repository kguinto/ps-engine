//! Writes the engine's log as Showdown's raw log: `|switch|p1a: Chompy|Garchomp, L50, M|183/183`.
//!
//! Each line is its kind's name, then its arguments, joined by `|`. A line only one side
//! sees exactly, such as one with HP, is written as Showdown does: `|split|p1`, the line
//! that side sees, then the one everyone else sees.
//!
//! Showdown names an effect on its own by its name (`White Herb`), and after `[from]`
//! with its kind (`item: White Herb`). Terrain is the exception: its lines name it with
//! its kind, as `move: Electric Terrain`.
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
        // Charge's, Magnet Rise's, Substitute's and Throat Chop's conditions name their moves
        // without the kind as they start and end: `-start|p2a: Snorlax|Substitute`, though
        // `-activate`, `-fail` and `cant` name them with it.
        let plain = matches!(line.kind, LineKind::VolatileStart | LineKind::VolatileEnd)
            && matches!(arg, Arg::Effect(Effect::Move(id))
                if ["charge", "magnetrise", "substitute", "throatchop"].contains(&id.as_str()));
        match arg {
            Arg::Effect(effect) if full && !plain => text.push_str(&text::full_effect(*effect)?),
            _ => text.push_str(&self::arg(arg, line.kind, state, half)?),
        }
    }
    Ok(text)
}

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
        Arg::Effect(effect) => match (kind, effect) {
            // Misty Terrain ends without its kind, though the other terrains don't:
            // `-fieldend|Misty Terrain`.
            (LineKind::FieldEnd, Effect::Move(id)) if id.as_str() == "mistyterrain" => {
                text::effect(*effect)?
            }
            // Safeguard and Reflect name their moves without the kind as they start and
            // end, though Light Screen and Tailwind don't: `-sidestart|p2: Blue|Reflect`.
            (LineKind::SideStart | LineKind::SideEnd, Effect::Move(id))
                if ["safeguard", "reflect"].contains(&id.as_str()) =>
            {
                text::effect(*effect)?
            }
            (
                LineKind::FieldStart
                | LineKind::FieldEnd
                | LineKind::FieldActivate
                | LineKind::SideStart
                | LineKind::SideEnd,
                Effect::Move(_),
            ) => text::full_effect(*effect)?,
            // Endure's condition names its move with its kind as it starts, though
            // Protect's and Helping Hand's don't: `-singleturn|p1a: Pikachu|move: Endure`.
            (LineKind::SingleTurn, Effect::Move(id)) if id.as_str() == "endure" => {
                text::full_effect(*effect)?
            }
            _ => text::effect(*effect)?,
        },
        Arg::Hp(hp) => match half {
            Half::Secret => text::exact_hp(hp),
            Half::Public => text::shared_hp(hp),
        },
        Arg::Stat(stat) => stat_name(*stat).to_owned(),
        Arg::Tag(tag, value) => {
            let value = match value.as_deref() {
                None => None,
                // The move that switched a Pokémon out is named on its own:
                // `switch|p1a: Gengar|Gengar, L50, M|135/135|[from] U-turn`.
                Some(Arg::Effect(effect)) if kind == LineKind::Switch => {
                    Some(text::effect(*effect)?)
                }
                // A terrain heals as itself, not as its move: `[from] Grassy Terrain`.
                Some(Arg::Effect(effect @ Effect::Move(id))) if id.as_str() == "grassyterrain" => {
                    Some(text::effect(*effect)?)
                }
                Some(Arg::Effect(effect)) => Some(text::full_effect(*effect)?),
                Some(other) => Some(self::arg(other, kind, state, half)?),
            };
            let tag = tag_name(*tag);
            value.map_or_else(|| format!("[{tag}]"), |value| format!("[{tag}] {value}"))
        }
        Arg::Species(species) => text::species(*species),
        Arg::Number(n) => n.to_string(),
        // A move's condition is named as the move, without its kind.
        Arg::MoveCondition(id) => text::effect(Effect::Move(*id))?,
        Arg::Text(text) => text.to_string(),
    })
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

const fn tag_name(tag: Tag) -> &'static str {
    match tag {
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
    }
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
        LineKind::Activate => "-activate",
        LineKind::Block => "-block",
        LineKind::SingleTurn => "-singleturn",
        LineKind::VolatileStart => "-start",
        LineKind::VolatileEnd => "-end",
        LineKind::MustRecharge => "-mustrecharge",
        LineKind::Switch => "switch",
        LineKind::Drag => "drag",
        LineKind::Faint => "faint",
        LineKind::Win => "win",
        LineKind::Tie => "tie",
        LineKind::DetailsChange => "detailschange",
        LineKind::Mega => "-mega",
        LineKind::Prepare => "-prepare",
        LineKind::Ability => "-ability",
        LineKind::Boost => "-boost",
        LineKind::Unboost => "-unboost",
        LineKind::SetBoost => "-setboost",
        LineKind::ClearAllBoost => "-clearallboost",
        LineKind::ClearNegativeBoost => "-clearnegativeboost",
        LineKind::Item => "-item",
        LineKind::EndItem => "-enditem",
        LineKind::Weather => "-weather",
        LineKind::FieldStart => "-fieldstart",
        LineKind::FieldEnd => "-fieldend",
        LineKind::FieldActivate => "-fieldactivate",
        LineKind::SideStart => "-sidestart",
        LineKind::SideEnd => "-sideend",
        other => return Err(format!("how Showdown writes a {other:?} line")),
    })
}
