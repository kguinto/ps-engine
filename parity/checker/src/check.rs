//! Plays a scenario on the engine and compares it with Showdown's recording.
//!
//! The engine sets the battle up from the scenario, and its stats, HP, PP, items
//! and abilities are compared with Showdown's before anything happens. Then each
//! step is played with the recording's choices and random results: the rolls
//! Showdown made, in order, and its tie orders and targets by name. The first step
//! that differs is a mismatch. A step the engine can't play yet is unported, naming
//! what it stopped at. Before each step, the choices Showdown refused there are tried
//! on the engine, which has to refuse them too and ask the same afterwards; [`refusals`]
//! does that, and the step is played from the state the last refusal left. A recording can
//! end with a step after the battle is over that has only refused choices, so there's
//! nothing more to play. Every set of choices given to a step, refused or taken, is also
//! given to the engine's `check_choice`, which has to give the same answer
//! (`choice_agreement.rs`); a disagreement is a failure.
//!
//! A finished step's log, requests and state are put in Showdown's form by
//! [`showdown`] to be compared. Speed ties are given to the engine by name, and a name
//! that doesn't fit what Showdown has under it is a difference; [`compare`] says when
//! one fits. Random targets are given by name too. Its other rolls so far are chances,
//! such as accuracy, damage rolls and picks from a list, such as a move's number of
//! hits, which take their numbers from the recording's in order: each is compared with
//! Showdown's as how many results were possible and the number drawn. Rolls of other
//! kinds can't be compared yet, so a step that makes one is unported. When the numbers
//! run out, the step is played again with more, only to see whether a tie under a wrong
//! name used them up.

use std::collections::BTreeMap;

use ps_engine::{
    BattleSpec, BattleState, PatchId, Phase, PlayerSpec, Rest, RollId, RollValue, Rolls, SideId,
    StepError, StepOutput, StoppedStep,
};

use crate::choice;
use crate::choice_agreement;
use crate::compare;
use crate::engine_events::{self, EngineEvent};
use crate::recording::{Choices, Recording, Requests, Roll, Scenario, Snapshot, Step};
use crate::refusals;
use crate::showdown;
use crate::shown_steps::{Progress, Shown};
use crate::starting_pokemon::{self, StartingPokemon};
use crate::verdict::{Difference, Failure, Mismatch, Part, Place, Verdict};

/// The first patch whose Showdown reads a team choice in brackets, such as `team [1, 2]`.
const TEAM_IN_BRACKETS_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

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
    /// The engine's log of that step, if it took it but something differs, or it
    /// stopped there. `None` if it didn't get there, or the checker can't write the log.
    pub engine_log: Option<Vec<String>>,
    /// Whether the engine returned an error partway through that step, so that its log
    /// and trace there go only as far as it got.
    pub engine_partway: bool,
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
        game_type: scenario.game_type,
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

/// What the engine gave back when it was asked to take a step.
pub type StepResult = Result<StepOutput, StoppedStep>;

/// Plays a scenario on the engine, with the random results from the recording, and
/// compares each step.
#[must_use]
pub fn check(scenario: &Scenario, recording: &Recording) -> Outcome {
    check_seeing(scenario, recording, &mut |_| {})
}

/// Checks a scenario as [`check`] does, and also gives the engine's trace of each step it
/// played, up to the one it stopped at or first differed at. A step it stopped at partway
/// has the trace as far as it got; one it stopped at before trying it, such as at a
/// refused choice, has none.
#[must_use]
pub fn check_traced(
    scenario: &Scenario,
    recording: &Recording,
) -> (Outcome, Vec<Vec<EngineEvent>>) {
    let mut traces = Vec::new();
    let outcome = checking(scenario, recording, &mut |_| {}, Some(&mut traces));
    (outcome, traces)
}

/// Checks a scenario as [`check`] does, giving `see` everything the engine gives back, in
/// order: each step it took, and each refused choice it was tried with.
pub fn check_seeing(
    scenario: &Scenario,
    recording: &Recording,
    see: &mut dyn FnMut(&StepResult),
) -> Outcome {
    checking(scenario, recording, see, None)
}

fn checking(
    scenario: &Scenario,
    recording: &Recording,
    see: &mut dyn FnMut(&StepResult),
    traces: Option<&mut Vec<Vec<EngineEvent>>>,
) -> Outcome {
    let mut progress = Progress {
        traces,
        ..Progress::default()
    };
    let verdict = match play(scenario, recording, &mut progress, see) {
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
        engine_partway: progress.engine_partway,
    }
}

fn play(
    scenario: &Scenario,
    recording: &Recording,
    progress: &mut Progress<'_>,
    see: &mut dyn FnMut(&StepResult),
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
        state = refusals::try_refusals(index, &state, expected, left, see)?;
        if index > 0 && expected.choices.p1.is_none() && expected.choices.p2.is_none() {
            // Only refused choices, after the end.
            if let Some(traces) = progress.traces.as_deref_mut() {
                traces.push(Vec::new());
            }
            progress.steps += 1;
            continue;
        }
        let choices =
            read_choices(&expected.choices, &state).map_err(|why| failure(Some(index), why))?;
        let (played, output) = match take_step(&state, &choices, &expected.named, left, see) {
            Ok(taken) => taken,
            Err((stop, shown)) => {
                progress.stopped(shown);
                return Err(stop.verdict(index, expected));
            }
        };
        if let Some(traces) = progress.traces.as_deref_mut() {
            traces.push(engine_events::events(
                &output.log,
                &output.rolls,
                &output.trace,
            ));
        }
        if let Some(difference) = compare::step(index, expected, &played) {
            progress.engine_log = Some(played.log);
            return Err(Verdict::Mismatch(Mismatch::Difference(difference)));
        }
        state = output.state;
        left = &left[output.consumed..];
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
pub(crate) fn failure(step: Option<usize>, why: String) -> Verdict {
    Verdict::Mismatch(Mismatch::Failure(Failure { step, why }))
}

/// Why a step couldn't be compared.
enum Stop {
    Unported(String),
    Failed(String),
    /// The numbers ran out. Holds what the engine did when given more, in case a tie
    /// under a wrong name took them.
    RanOut(Box<compare::Played>),
}

impl Stop {
    fn verdict(self, step: usize, expected: &Step) -> Verdict {
        match self {
            Self::Unported(what) => Verdict::Unported(what),
            Self::Failed(why) => failure(Some(step), why),
            // Only a tie is trusted: past the end of the real numbers, rolls are made up.
            Self::RanOut(played) => match compare::step(step, expected, &played) {
                Some(difference)
                    if matches!(
                        difference.place,
                        Place::Step {
                            part: Part::Tie(_),
                            ..
                        }
                    ) =>
                {
                    Verdict::Mismatch(Mismatch::Difference(difference))
                }
                _ => failure(Some(step), StepError::RollsExhausted.to_string()),
            },
        }
    }
}

type Taken = (compare::Played, StepOutput);

/// How many numbers are added when they run out, to see what used them up.
const MORE_NUMBERS: usize = 1000;

fn take_step(
    state: &BattleState,
    choices: &ps_engine::Choices,
    named: &BTreeMap<RollId, RollValue>,
    numbers: &[u32],
    see: &mut dyn FnMut(&StepResult),
) -> Result<Taken, (Stop, Shown)> {
    let step = |numbers| {
        let rolls = Rolls {
            chosen: named,
            rest: Rest::List(numbers),
        };
        ps_engine::step(state, choices, rolls)
    };
    let result = step(numbers);
    see(&result);
    let disagreement = choice_agreement::disagreement(state, choices, &result);
    let stopped = match result {
        Ok(output) => {
            if let Some(why) = disagreement {
                return Err((Stop::Failed(why), Shown::finished(&output)));
            }
            return match played(&output) {
                Ok(played) => Ok((played, output)),
                Err(why) => Err((why, Shown::finished(&output))),
            };
        }
        Err(stopped) => stopped,
    };
    let shown = Shown::partway(&stopped, state);
    if let Some(why) = disagreement {
        return Err((Stop::Failed(why), shown));
    }
    let why = match stopped.error {
        StepError::Unported(what) => Stop::Unported(what.into_owned()),
        StepError::RollsExhausted => {
            let more: Vec<u32> = numbers
                .iter()
                .copied()
                .chain(std::iter::repeat_n(0, MORE_NUMBERS))
                .collect();
            // Any error from this run is dropped, so a roll that can't be compared yet
            // there shows as the numbers running out rather than as unported.
            let more = step(&more).ok().and_then(|output| played(&output).ok());
            more.map_or_else(
                || Stop::Failed(StepError::RollsExhausted.to_string()),
                |played| Stop::RanOut(Box::new(played)),
            )
        }
        error => Stop::Failed(error.to_string()),
    };
    Err((why, shown))
}

/// What the engine did in a step, in the form the recordings use.
fn played(output: &StepOutput) -> Result<compare::Played, Stop> {
    let mut ties = Vec::new();
    let mut rolls = Vec::new();
    for record in &output.rolls {
        match (&record.default, record.chosen) {
            (RollValue::Order(positions), _) => ties.push(compare::Tie {
                name: record.id,
                tied: positions.clone(),
                effects: Vec::new(),
                rolls_before: rolls.len(),
            }),
            (RollValue::EffectOrder(effects), _) => ties.push(compare::Tie {
                name: record.id,
                tied: effects.iter().map(|(position, _)| *position).collect(),
                effects: effects.clone(),
                rolls_before: rolls.len(),
            }),
            (RollValue::Happens(_), false) => {
                let n = record.options.first().map_or(0, |o| o.odds.denominator);
                rolls.push(Roll(n, record.numbers[0]));
            }
            // Showdown's damage roll is `random(16)`.
            (RollValue::Damage(_), false) => rolls.push(Roll(16, record.numbers[0])),
            // A sample from a list, such as how many times a move hits.
            (RollValue::Number(_), false) => {
                let n = record.options.first().map_or(0, |o| o.odds.denominator);
                rolls.push(Roll(n, record.numbers[0]));
            }
            // A move's random target is given by name, as ties are. Other picks, such as
            // whose ability Trace copies, have no name in the recordings, and are compared
            // as samples. A target the recording should have named still differs then: its
            // number isn't among the recording's rolls. A number given by name, as where
            // White Herb's queued check goes among those tied with it before 2026.6.17, is
            // Showdown's draw for a tie: like a tie's order, it isn't among the recording's
            // rolls, and a wrong one shows in what follows.
            (RollValue::Pick(_) | RollValue::Number(_), true) => {}
            (RollValue::Pick(_), false) => {
                let n = record.options.first().map_or(0, |o| o.odds.denominator);
                rolls.push(Roll(n, record.numbers[0]));
            }
            _ => {
                return Err(Stop::Unported(
                    "comparing rolls other than speed ties, chances, damage, samples and targets"
                        .to_owned(),
                ));
            }
        }
    }
    let log = showdown::log::lines(&output.log, &output.state)
        .map_err(|what| Stop::Failed(format!("the checker doesn't know {what}")))?;
    let requests = match output.state.phase() {
        Phase::Awaiting(requests) => showdown::request::requests(&requests),
        Phase::NotStarted | Phase::Ended(_) => Requests {
            p1: serde_json::Value::Null,
            p2: serde_json::Value::Null,
        },
    };
    let state = showdown::snapshot::snapshot(&output.state)
        .map_err(|what| Stop::Failed(format!("the checker doesn't know {what}")))?;
    Ok(compare::Played {
        rolls,
        ties,
        log,
        requests,
        state,
    })
}

/// Reads a step's choices into the engine's terms. A switch to a Pokémon by name looks
/// it up in the battle, as Showdown does: by its name, ignoring case, or its species.
///
/// # Errors
///
/// If a choice can't be read, or names a Pokémon or move the battle doesn't have.
pub fn read_choices(choices: &Choices, state: &BattleState) -> Result<ps_engine::Choices, String> {
    let read = |side, choice: &Option<String>| {
        let pokemon = |name: &str| {
            let lineup = state.side(side).lineup();
            let place = lineup.iter().position(|&index| {
                let pokemon = state.pokemon(ps_engine::PokemonId { side, index });
                pokemon.name().to_lowercase() == name.to_lowercase()
                    || pokemon.species().as_str() == ps_data::to_id(name)
            })?;
            u8::try_from(place).ok()
        };
        // Showdown counts the Pokémon choosing as the engine does: those on the field that
        // haven't fainted, from the left.
        let moves = |place: usize, id: &str| {
            let (_, chooser) = state
                .active()
                .into_iter()
                .filter(|(position, id)| position.side == side && state.pokemon(*id).hp() > 0)
                .nth(place)?;
            let known = state.pokemon(chooser).moves();
            let index = known.iter().position(|slot| slot.id.as_str() == id)?;
            u8::try_from(index).ok()
        };
        let names = choice::Names {
            pokemon: &pokemon,
            moves: &moves,
        };
        let Some(text) = choice.as_deref() else {
            return Ok(None);
        };
        // The engine drops extra Pokémon from a team choice, which Showdown doesn't do for
        // one in brackets: it refuses it as invalid.
        let bring = match state.phase() {
            Phase::Awaiting(requests) => match requests.side(side) {
                ps_engine::Request::TeamPreview { bring, .. } => Some(usize::from(*bring)),
                _ => None,
            },
            Phase::NotStarted | Phase::Ended(_) => None,
        };
        let listed = text.strip_prefix("team ").and_then(choice::bracketed);
        // Showdown before 2026.6.17 reads no brackets in a team choice: it reads `[1` as a
        // place, which isn't a number, and refuses the choice as invalid.
        if listed.is_some() && state.patch() < TEAM_IN_BRACKETS_FROM {
            return Err(format!(
                "{text:?} is in brackets, which Showdown doesn't read yet"
            ));
        }
        if let (Some(listed), Some(bring)) = (listed, bring)
            && listed.split(',').count() > bring
        {
            return Err(format!("{text:?} brings more than {bring}"));
        }
        choice::parse(side, text, names).map(Some)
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
        let ours = starting_pokemon::on_engine(state, side);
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
            let found = compare::values(&StartingPokemon::on_showdown(expected), ours);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::tests::example;

    /// What [`Stop::RanOut`] says, when the engine did `played` with more numbers.
    fn ran_out(change: impl FnOnce(&mut compare::Played)) -> Verdict {
        let expected = example().1.steps.pop().unwrap();
        let mut played = compare::tests::perfect(&expected);
        change(&mut played);
        Stop::RanOut(Box::new(played)).verdict(2, &expected)
    }

    #[test]
    fn running_out_shows_a_tie_that_doesnt_fit() {
        let name = "t1:after-p2a:move-order";
        let verdict = ran_out(|played| {
            played.ties.push(compare::Tie {
                name: name.parse().unwrap(),
                tied: vec![ps_engine::Position::P1A, ps_engine::Position::P2B],
                effects: Vec::new(),
                rolls_before: 0,
            });
        });
        let Verdict::Mismatch(Mismatch::Difference(difference)) = verdict else {
            panic!("{verdict:?}");
        };
        let tie = Part::Tie(name.to_owned());
        assert_eq!(
            difference.place,
            Place::Step {
                index: 2,
                part: tie
            }
        );
    }

    #[test]
    fn running_out_without_a_wrong_tie_says_so() {
        let ran_out_of_numbers = failure(Some(2), StepError::RollsExhausted.to_string());
        assert_eq!(ran_out(|_| {}), ran_out_of_numbers);
        // A roll past the real numbers is made up, so it isn't shown.
        assert_eq!(
            ran_out(|played| played.rolls.push(Roll(2, 0))),
            ran_out_of_numbers
        );
    }

    #[test]
    fn the_engine_starts_the_battle_and_stops_at_the_first_attack() {
        let (scenario, recording) = example();
        let outcome = check(&scenario, &recording);
        assert_eq!(
            outcome.verdict,
            Verdict::Unported("move: Power Shift".to_owned())
        );
        let started: usize = recording.steps[..2].iter().map(|s| s.log.len()).sum();
        assert_eq!(outcome.lines, started);
        assert_eq!((outcome.steps, outcome.step), (2, Some(2)));
        assert!(outcome.of_lines > started);
    }

    #[test]
    fn everything_the_engine_gives_back_is_seen() {
        let (scenario, recording) = example();
        let mut seen = Vec::new();
        let outcome = check_seeing(&scenario, &recording, &mut |result| {
            seen.push(result.as_ref().map(|output| output.log.len()).ok());
        });
        // The two steps that start the battle, then the turn it stops at.
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(seen[..2].iter().all(Option::is_some));
        assert_eq!(seen[2], None);
        assert_eq!(outcome, check(&scenario, &recording));
    }

    #[test]
    fn a_step_that_stops_partway_keeps_what_the_engine_did_up_to_there() {
        let (scenario, mut recording) = example();
        // Without numbers or ties by name, the engine runs out at the first roll for a tie
        // as the leads come in, after their lines. Given more, it shows a tie Showdown
        // didn't have.
        for step in &mut recording.steps {
            step.rolls.clear();
            step.named.clear();
        }
        let (outcome, traces) = check_traced(&scenario, &recording);
        assert!(
            matches!(outcome.verdict, Verdict::Mismatch(Mismatch::Difference(_))),
            "{}",
            outcome.verdict
        );
        assert_eq!(outcome.step, Some(1));
        assert!(outcome.engine_partway);
        let log = outcome.engine_log.unwrap();
        assert!(
            log.iter().any(|line| line.starts_with("|switch|")),
            "{log:?}"
        );
        assert!(log.len() < recording.steps[1].log.len());
        // The step it stopped at has its trace, as far as it got.
        assert_eq!(traces.len(), 2);
        assert!(!traces[1].is_empty());
        assert!(traces[1].iter().all(|event| event.at() <= log.len()));
        assert_eq!(check(&scenario, &recording).engine_log, Some(log));
    }

    #[test]
    fn a_step_that_stops_before_doing_anything_has_nothing_to_show() {
        let (scenario, recording) = example();
        let (outcome, traces) = check_traced(&scenario, &recording);
        assert_eq!(outcome.step, Some(2));
        assert_eq!((outcome.engine_log, outcome.engine_partway), (None, false));
        assert_eq!(traces.len(), 3);
        assert!(traces[2].is_empty());
    }

    #[test]
    fn a_finished_step_is_compared() {
        let (scenario, mut recording) = example();
        let line = recording.steps[1]
            .log
            .iter()
            .position(|line| line.starts_with("|-unboost|"))
            .unwrap();
        recording.steps[1].log[line] = "|-unboost|p2a: Garchomp|atk|2".to_owned();
        let outcome = check(&scenario, &recording);
        let Verdict::Mismatch(Mismatch::Difference(difference)) = outcome.verdict else {
            panic!("expected a difference: {}", outcome.verdict);
        };
        assert_eq!(
            difference.place,
            Place::Step {
                index: 1,
                part: crate::verdict::Part::Line(line + 1)
            }
        );
        assert!(outcome.engine_log.is_some());

        let (scenario, mut recording) = example();
        recording.steps[0].requests.p1["teamPreview"] = false.into();
        let verdict = check(&scenario, &recording).verdict;
        assert!(matches!(verdict, Verdict::Mismatch(_)), "{verdict}");

        let (scenario, mut recording) = example();
        recording.steps[1].state.turn = 2;
        let verdict = check(&scenario, &recording).verdict;
        assert!(matches!(verdict, Verdict::Mismatch(_)), "{verdict}");
    }

    #[test]
    fn a_doubles_recording_played_as_singles_differs() {
        let (mut scenario, recording) = example();
        scenario.game_type = ps_engine::GameType::Singles;
        let outcome = check(&scenario, &recording);
        assert!(
            matches!(outcome.verdict, Verdict::Mismatch(_)),
            "{}",
            outcome.verdict
        );
        assert_eq!((outcome.steps, outcome.step), (0, Some(0)));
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
    fn a_wrong_disguise_off_the_field_is_a_mismatch() {
        let read = |text| serde_json::from_str::<serde_json::Value>(text).unwrap();
        let name = "illusion-disguise-kept-off-the-field-before-2026-12-2";
        let scenario: Scenario = serde_json::from_value(read(include_str!(
            "../../scenarios/ability/illusion-disguise-kept-off-the-field-before-2026-12-2.json"
        )))
        .unwrap();
        let mut recording: Recording = serde_json::from_value(read(include_str!(
            "../../recordings/ability/illusion-disguise-kept-off-the-field-before-2026-12-2.json"
        )))
        .unwrap();
        assert_eq!(
            check(&scenario, &recording).verdict,
            Verdict::Match,
            "{name}"
        );

        // At the last step Zoroark is off the field, still looking like Snorlax.
        let last = recording.steps.len() - 1;
        let zoroark = recording.steps[last].state.sides[0].pokemon[0]
            .as_mut()
            .unwrap();
        assert_eq!(
            (zoroark.position.as_deref(), zoroark.illusion),
            (None, Some(2))
        );
        zoroark.illusion = Some(1);
        let verdict = check(&scenario, &recording).verdict;
        let Verdict::Mismatch(Mismatch::Difference(difference)) = verdict else {
            panic!("expected a difference: {verdict}");
        };
        let part = Part::State("/sides/0/pokemon/0/illusion".to_owned());
        assert_eq!(difference.place, Place::Step { index: last, part });
    }

    #[test]
    fn every_choice_in_the_example_is_read() {
        let (scenario, recording) = example();
        let state = set_up(&scenario).unwrap();
        for step in recording.steps {
            assert!(read_choices(&step.choices, &state).is_ok());
        }
    }
}
