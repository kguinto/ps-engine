//! Plays a scenario on the engine and compares it with Showdown's recording.
//!
//! The engine sets the battle up from the scenario, and its stats, HP, PP, items
//! and abilities are compared with Showdown's before anything happens. Then each
//! step is played with the recording's choices and random results: the rolls
//! Showdown made, in order, and its tie orders and targets by name. The first step
//! that differs is a mismatch. A step the engine can't play yet is unported, naming
//! what it stopped at.
//!
//! The engine can't finish a step yet, so there's nothing to turn into Showdown's
//! log, requests and state. Until it can, a finished step counts as unported too.

use std::collections::BTreeMap;

use ps_engine::{
    BattleSpec, BattleState, PatchId, Phase, PlayerSpec, Pokemon, Rest, RollId, RollValue, Rolls,
    Seed, SideId, StepError,
};

use crate::choice;
use crate::compare;
use crate::recording::{Choices, PokemonSnapshot, Recording, Roll, Scenario, Snapshot};
use crate::verdict::{Difference, Failure, Mismatch, Place, Verdict};

/// How a scenario went, and how far it got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// How it went.
    pub verdict: Verdict,
    /// Lines of the log in the steps that matched.
    pub lines: usize,
    /// Lines in the whole recording.
    pub of_lines: usize,
    /// How many steps, from the start, the engine played the same as Showdown.
    pub steps: usize,
    /// The step, from 0, that the verdict is about: where the engine stopped or first
    /// differed. `None` if it matched, or went wrong before the battle or after its
    /// last step.
    pub step: Option<usize>,
    /// The engine's log of that step, if it finished the step but something differs.
    pub engine_log: Option<Vec<String>>,
}

/// Sets up a scenario on the engine.
///
/// # Errors
///
/// If the engine refuses it.
pub fn set_up(scenario: &Scenario) -> Result<BattleState, String> {
    BattleState::new(&BattleSpec {
        regulation: scenario.regulation,
        patch: scenario.patch,
        // Every result comes from the recording, so this is never used.
        seed: Seed([0; 32]),
        players: scenario.players.clone().map(|player| PlayerSpec {
            name: player.name,
            team: player.team,
        }),
    })
    .map_err(|e| format!("the engine can't set it up: {e}"))
}

/// The patch a scenario is played in.
///
/// # Errors
///
/// If the engine refuses the scenario.
pub fn patch(scenario: &Scenario) -> Result<PatchId, String> {
    set_up(scenario).map(|state| state.patch())
}

/// Plays a scenario on the engine, with the random results from the recording, and
/// compares each step.
#[must_use]
pub fn check(scenario: &Scenario, recording: &Recording) -> Outcome {
    let mut progress = Progress::default();
    let verdict = match play(scenario, recording, &mut progress) {
        Ok(()) => Verdict::Match,
        Err(verdict) => verdict,
    };
    let step = (verdict != Verdict::Match)
        .then_some(progress.step)
        .flatten();
    Outcome {
        verdict,
        lines: progress.lines,
        of_lines: recording.steps.iter().map(|step| step.log.len()).sum(),
        steps: progress.steps,
        step,
        engine_log: progress.engine_log,
    }
}

/// How far a check has got.
#[derive(Default)]
struct Progress {
    /// Lines of the log in the steps that matched.
    lines: usize,
    /// Steps that matched.
    steps: usize,
    /// The step being played, if any.
    step: Option<usize>,
    /// The engine's log of a step that differs.
    engine_log: Option<Vec<String>>,
}

fn play(
    scenario: &Scenario,
    recording: &Recording,
    progress: &mut Progress,
) -> Result<(), Verdict> {
    let mut state = set_up(scenario).map_err(|why| failure(None, why))?;
    if let Some(mismatch) = check_setup(&recording.setup, &state) {
        return Err(Verdict::Mismatch(mismatch));
    }
    let numbers: Vec<u32> = recording
        .steps
        .iter()
        .flat_map(|step| &step.rolls)
        .map(|Roll(_, number)| *number)
        .collect();
    let mut left = &numbers[..];

    for (index, expected) in recording.steps.iter().enumerate() {
        progress.step = Some(index);
        let choices = read_choices(&expected.choices).map_err(|why| failure(Some(index), why))?;
        let (played, next, used) = take_step(&state, &choices, &expected.named, left)
            .map_err(|stop| stop.verdict(index))?;
        if let Some(difference) = compare::step(index, expected, &played) {
            progress.engine_log = Some(played.log);
            return Err(Verdict::Mismatch(Mismatch::Difference(difference)));
        }
        state = next;
        left = &left[used..];
        progress.lines += expected.log.len();
        progress.steps += 1;
    }
    progress.step = None;
    match (state.phase(), &recording.winner) {
        (Phase::Ended(_), Some(_)) | (Phase::Awaiting(_), None) => Ok(()),
        (_, winner) => Err(failure(
            None,
            format!("only one of them is over: Showdown has {winner:?}"),
        )),
    }
}

/// The engine went wrong in a step, or outside one, with nothing to compare.
fn failure(step: Option<usize>, why: String) -> Verdict {
    Verdict::Mismatch(Mismatch::Failure(Failure { step, why }))
}

/// Why a step couldn't be compared.
enum Stop {
    Unported(String),
    Failed(StepError),
}

impl Stop {
    fn verdict(self, step: usize) -> Verdict {
        match self {
            Self::Unported(what) => Verdict::Unported(what),
            Self::Failed(error) => failure(Some(step), error.to_string()),
        }
    }
}

type Taken = (compare::Played, BattleState, usize);

fn take_step(
    state: &BattleState,
    choices: &ps_engine::Choices,
    named: &BTreeMap<RollId, RollValue>,
    numbers: &[u32],
) -> Result<Taken, Stop> {
    let rolls = Rolls {
        chosen: named,
        rest: Rest::List(numbers),
    };
    match ps_engine::step(state, choices, rolls) {
        // The engine can't finish a step yet, so there's nothing to write the engine's
        // log, requests and state in Showdown's form from. That comes with the first
        // step that works.
        Ok(_) => Err(Stop::Unported("comparing a finished step".to_owned())),
        Err(StepError::Unported(what)) => Err(Stop::Unported(what.to_owned())),
        Err(error) => Err(Stop::Failed(error)),
    }
}

fn read_choices(choices: &Choices) -> Result<ps_engine::Choices, String> {
    let read = |side, choice: &Option<String>| {
        choice
            .as_deref()
            .map(|text| choice::parse(side, text))
            .transpose()
    };
    Ok(ps_engine::Choices {
        p1: read(SideId::P1, &choices.p1)?,
        p2: read(SideId::P2, &choices.p2)?,
    })
}

/// Compares what the engine has worked out before the battle starts.
fn check_setup(expected: &Snapshot, state: &BattleState) -> Option<Mismatch> {
    let failure = |why| Some(Mismatch::Failure(Failure { step: None, why }));
    for (side, expected) in SideId::ALL.into_iter().zip(&expected.sides) {
        let ours = state.side(side).pokemon();
        if ours.len() != expected.pokemon.len() {
            return failure(format!("setup: {side} has {} Pokémon", ours.len()));
        }
        for (i, (ours, expected)) in ours.iter().zip(&expected.pokemon).enumerate() {
            let pokemon = i + 1;
            let Some(expected) = expected else {
                return failure(format!(
                    "setup: the recording leaves out {side}'s Pokémon {pokemon}"
                ));
            };
            let found = compare::values(expected, &pokemon_at_setup(ours, expected));
            if let Some((path, found)) = found {
                return Some(Mismatch::Difference(Difference {
                    place: Place::Setup {
                        side,
                        pokemon,
                        path,
                    },
                    showdown: found.showdown,
                    engine: found.engine,
                    before: found.before,
                }));
            }
        }
    }
    None
}

/// The fields of a Pokémon in a [`PokemonSnapshot`] that the engine works out before
/// the battle starts. The rest are taken from Showdown's (see [`setup`]).
pub const SETUP_FIELDS: [&str; 7] = [
    "species", "hp", "maxhp", "ability", "item", "stats", "moves",
];

/// Each Pokémon as the engine has it before the battle starts, by side and place in
/// its team, in the form of Showdown's snapshot of it, `showdown`. Only
/// [`SETUP_FIELDS`] come from the engine; the rest are copied from Showdown's. A
/// Pokémon Showdown's snapshot leaves out is `None`.
///
/// # Errors
///
/// If the engine can't set the battle up, or has a different number of Pokémon.
pub fn setup(
    scenario: &Scenario,
    showdown: &Snapshot,
) -> Result<[Vec<Option<PokemonSnapshot>>; 2], String> {
    let state = set_up(scenario)?;
    let side = |side: SideId, expected: &[Option<PokemonSnapshot>]| {
        let ours = state.side(side).pokemon();
        if ours.len() != expected.len() {
            return Err(format!("the engine has {} Pokémon for {side}", ours.len()));
        }
        Ok(ours
            .iter()
            .zip(expected)
            .map(|(ours, expected)| expected.as_ref().map(|e| pokemon_at_setup(ours, e)))
            .collect())
    };
    Ok([
        side(SideId::P1, &showdown.sides[0].pokemon)?,
        side(SideId::P2, &showdown.sides[1].pokemon)?,
    ])
}

/// The engine's version of a Pokémon. What the engine doesn't keep before the battle
/// starts is taken from Showdown's: its position, types, status, stat stages, recorded
/// speed and conditions.
fn pokemon_at_setup(pokemon: &Pokemon, showdown: &PokemonSnapshot) -> PokemonSnapshot {
    let stats = pokemon.stats();
    let stat = |name: &str, value| (name.to_owned(), value);
    PokemonSnapshot {
        species: pokemon.species().to_string(),
        hp: pokemon.hp(),
        maxhp: stats.hp,
        item: pokemon.item().map(|item| item.to_string()),
        ability: pokemon.ability().to_string(),
        stats: BTreeMap::from([
            stat("atk", stats.atk),
            stat("def", stats.def),
            stat("spa", stats.spa),
            stat("spd", stats.spd),
            stat("spe", stats.spe),
        ]),
        moves: pokemon
            .moves()
            .iter()
            .map(|slot| (slot.id.to_string(), slot.pp, slot.max_pp))
            .collect(),
        ..showdown.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::tests::example;

    #[test]
    fn the_engine_stops_at_the_start_of_the_battle() {
        let (scenario, recording) = example();
        let outcome = check(&scenario, &recording);
        assert_eq!(
            outcome.verdict,
            Verdict::Unported("battle start".to_owned())
        );
        assert_eq!(outcome.lines, 0);
        assert_eq!((outcome.steps, outcome.step), (0, Some(0)));
        assert!(outcome.of_lines > 20);
    }

    #[test]
    fn a_wrong_stat_at_setup_is_a_mismatch() {
        let (scenario, mut recording) = example();
        let pokemon = recording.setup.sides[1].pokemon[0].as_mut().unwrap();
        *pokemon.stats.get_mut("spe").unwrap() += 1;
        let verdict = check(&scenario, &recording).verdict;
        let Verdict::Mismatch(Mismatch::Difference(difference)) = verdict else {
            panic!("expected a difference: {verdict}");
        };
        let place = Place::Setup {
            side: SideId::P2,
            pokemon: 1,
            path: "/stats/spe".to_owned(),
        };
        assert_eq!(difference.place, place);
        assert_ne!(difference.showdown, difference.engine);
    }

    #[test]
    fn a_pokemon_missing_at_setup_is_a_mismatch() {
        let (scenario, mut recording) = example();
        recording.setup.sides[0].pokemon[1] = None;
        let verdict = check(&scenario, &recording).verdict;
        let expected = "mismatch: setup: the recording leaves out p1's Pokémon 2";
        assert_eq!(verdict.to_string(), expected);
    }

    #[test]
    fn every_choice_in_the_example_is_read() {
        for step in example().1.steps {
            assert!(read_choices(&step.choices).is_ok());
        }
    }
}
