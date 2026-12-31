//! Checks that the engine's `check_choice` gives the answer its `step` gives, for every set
//! of choices the parity check gives a step: each step's own, which Showdown took, and each
//! choice Showdown refused before it (`refusals.rs`).
//!
//! The engine reads choices with the same code for both, so they should never disagree; this
//! makes sure of it on every recorded choice, the scenarios' and the random battles'. A step
//! reads the sides in turn and stops at the first refusal, so when both sides' choices are
//! wrong it names one. They agree when a step that refuses a choice refuses it with the
//! error `check_choice` gives for one of the sides, and a step that doesn't refuse any has
//! each side's choice pass the check. A step that stops for another reason, such as
//! something the engine doesn't support, has read the choices first, so those pass too,
//! unless the reading itself stopped there, when the check stops at it the same way.
//!
//! A disagreement is a failure of the scenario, at the step where it happened.

use ps_engine::{BattleState, Choices, SideId, StepError, check_choice};

use crate::check::StepResult;

/// What `check_choice` and the step disagree on, if anything, for the step taken from
/// `state` with `choices`, which gave `result`.
pub(crate) fn disagreement(
    state: &BattleState,
    choices: &Choices,
    result: &StepResult,
) -> Option<String> {
    let checked: Vec<(SideId, Result<(), StepError>)> = SideId::ALL
        .into_iter()
        .filter_map(|side| {
            let choice = choices.side(side)?;
            Some((side, check_choice(state, side, choice)))
        })
        .collect();
    let step_error = result.as_ref().err().map(|stopped| &stopped.error);
    let refused = step_error.filter(|error| {
        matches!(
            error,
            StepError::InvalidChoice(_) | StepError::UnavailableChoice(_)
        )
    });
    let mut errors = checked
        .iter()
        .filter_map(|(side, checked)| checked.as_ref().err().map(|error| (side, error)));
    match (refused, step_error) {
        (Some(error), _) => {
            let found = checked
                .iter()
                .any(|(_, checked)| checked.as_ref().err() == Some(error));
            (!found).then(|| {
                let answers: Vec<String> = checked
                    .iter()
                    .map(|(side, checked)| format!("{side}: {}", answer(checked)))
                    .collect();
                format!(
                    "the step refused a choice ({error}), but check_choice gave {}",
                    answers.join("; ")
                )
            })
        }
        (None, step_error) => {
            errors
                .find(|(_, error)| Some(*error) != step_error)
                .map(|(side, error)| {
                    format!("check_choice refused {side}'s choice ({error}), but the step didn't")
                })
        }
    }
}

fn answer(checked: &Result<(), StepError>) -> String {
    match checked {
        Ok(()) => "allowed".to_owned(),
        Err(error) => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use ps_engine::{BattleState, Rolls, SideChoice};

    use super::*;
    use crate::check::set_up;
    use crate::recording::tests::example;

    /// A step stopped by `error`. `StoppedStep` is `#[non_exhaustive]`, so it's made from
    /// a real refusal, with its error replaced.
    fn stopped(error: StepError) -> StepResult {
        let refused = Choices {
            p1: Some(SideChoice::Team(vec![0])),
            p2: Some(SideChoice::Team(vec![9])),
        };
        let mut stopped = ps_engine::step(&preview(), &refused, Rolls::likeliest()).expect_err(
            "relies on the engine refusing a team choice that names a Pokémon past the team",
        );
        stopped.error = error;
        Err(stopped)
    }

    fn preview() -> BattleState {
        let (scenario, _) = example();
        let state = set_up(&scenario).unwrap();
        ps_engine::step(&state, &Choices::none(), Rolls::likeliest())
            .unwrap()
            .state
    }

    #[test]
    fn a_refusal_agrees_when_the_check_gives_the_same_error() {
        let state = preview();
        let choices = Choices {
            p1: Some(SideChoice::Team(vec![0])),
            p2: Some(SideChoice::Team(vec![9])),
        };
        let result = ps_engine::step(&state, &choices, Rolls::likeliest());
        assert!(result.is_err());
        assert_eq!(disagreement(&state, &choices, &result), None);
    }

    #[test]
    fn a_different_refusal_disagrees() {
        let state = preview();
        let choices = Choices {
            p1: Some(SideChoice::Team(vec![0])),
            p2: Some(SideChoice::Team(vec![9])),
        };
        let other = stopped(StepError::InvalidChoice("something else".to_owned()));
        assert!(disagreement(&state, &choices, &other).is_some());
    }

    #[test]
    fn a_choice_taken_has_to_pass_the_check() {
        let state = preview();
        let choices = Choices {
            p1: Some(SideChoice::Team(vec![0])),
            p2: Some(SideChoice::Team(vec![9])),
        };
        let taken = stopped(StepError::RollsExhausted);
        assert!(disagreement(&state, &choices, &taken).is_some());
        let fine = Choices {
            p2: Some(SideChoice::Team(vec![0])),
            ..choices
        };
        assert_eq!(disagreement(&state, &fine, &taken), None);
    }
}
