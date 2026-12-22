//! Tries the choices that Showdown refused before a step on the engine, which has to refuse
//! them too.
//!
//! A scenario can list choices Showdown refuses before a step's own, and the recording keeps
//! whether Showdown called each invalid (it could never work) or unavailable (it can't right
//! now). Each is given to the engine with the other side's choice from the step, so the
//! engine sees a whole set of choices, as Showdown does: a side is left out only when the
//! step leaves it out, because it wasn't asked. The engine has to refuse the choice as the
//! same kind. A choice the checker can't put in the engine's terms could never be made, so it
//! counts as refused as invalid.
//!
//! What the player is asked after a refusal isn't compared yet, since the engine can't give
//! it back (#114). So a step with refused choices is unported until then, even when every
//! refusal matches.

use ps_engine::{BattleState, Rest, Rolls, SideId, StepError};

use crate::check::{StepResult, failure, read_choices};
#[cfg(test)]
use crate::recording::OneSidedChoice;
use crate::recording::{Choices, Refusal, RefusalKind, Step};
use crate::verdict::{Difference, Mismatch, Part, Place, Value, Verdict};

/// Tries each choice that Showdown refused before the step at `index`, on the engine.
pub(crate) fn try_refusals(
    index: usize,
    state: &BattleState,
    expected: &Step,
    numbers: &[u32],
    see: &mut dyn FnMut(&StepResult),
) -> Result<(), Verdict> {
    for (at, refusal) in expected.refused.iter().enumerate() {
        let engine = match read_choices(&tried(&expected.choices, refusal), state) {
            Err(_) => RefusalKind::Invalid,
            Ok(choices) => {
                let rolls = Rolls {
                    chosen: &expected.named,
                    rest: Rest::List(numbers),
                };
                let result = ps_engine::step(state, &choices, rolls);
                see(&result);
                match result {
                    Ok(_) => {
                        return Err(differs(index, at + 1, "accepted".to_owned(), refusal.kind));
                    }
                    Err(StepError::Unported(what)) => {
                        return Err(Verdict::Unported(what.into_owned()));
                    }
                    Err(StepError::InvalidChoice(_)) => RefusalKind::Invalid,
                    Err(StepError::UnavailableChoice(_)) => RefusalKind::Unavailable,
                    Err(error) => return Err(failure(Some(index), error.to_string())),
                }
            }
        };
        if engine != refusal.kind {
            return Err(differs(index, at + 1, refused_as(engine), refusal.kind));
        }
    }
    if expected.refused.is_empty() {
        Ok(())
    } else {
        Err(Verdict::Unported(
            "the request after a refused choice".to_owned(),
        ))
    }
}

/// The choices to give the engine for a refusal: the refused one, and the other side's from
/// the step.
fn tried(step: &Choices, refusal: &Refusal) -> Choices {
    let mut tried = Choices {
        refused: Vec::new(),
        ..step.clone()
    };
    let choice = Some(refusal.choice.clone());
    match refusal.side {
        SideId::P1 => tried.p1 = choice,
        SideId::P2 => tried.p2 = choice,
    }
    tried
}

fn refused_as(kind: RefusalKind) -> String {
    format!("refused as {kind}")
}

/// The engine did something else with the `number`th refused choice, from 1.
fn differs(index: usize, number: usize, engine: String, showdown: RefusalKind) -> Verdict {
    Verdict::Mismatch(Mismatch::Difference(Difference {
        place: Place::Step {
            index,
            part: Part::Refusal(number),
        },
        showdown: Value::Text(refused_as(showdown)),
        engine: Value::Text(engine),
        before: Vec::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::set_up;
    use crate::recording::tests::example;

    fn refusal(side: SideId, choice: &str, kind: RefusalKind) -> Refusal {
        Refusal {
            side,
            choice: choice.to_owned(),
            kind,
            error: "refused".to_owned(),
            request: serde_json::Value::Null,
        }
    }

    /// The example's second step, with one choice refused before it.
    fn refused_before(kind: RefusalKind) -> Step {
        let (_, recording) = example();
        let mut step = recording.steps[1].clone();
        // Not something the checker can read, so the engine can never be given it.
        step.refused = vec![refusal(SideId::P1, "nonsense", kind)];
        step
    }

    #[test]
    fn a_refused_choice_the_engine_can_never_make_counts_as_invalid() {
        let (scenario, _) = example();
        let state = set_up(&scenario).unwrap();
        let tried = |kind| try_refusals(1, &state, &refused_before(kind), &[], &mut |_| {});
        // As Showdown said, so what's left is the request afterwards, which isn't compared yet.
        assert_eq!(
            tried(RefusalKind::Invalid),
            Err(Verdict::Unported(
                "the request after a refused choice".to_owned()
            ))
        );
        let Err(Verdict::Mismatch(Mismatch::Difference(difference))) =
            tried(RefusalKind::Unavailable)
        else {
            panic!("expected a difference");
        };
        let place = Place::Step {
            index: 1,
            part: Part::Refusal(1),
        };
        assert_eq!(difference.place, place);
        assert_eq!(
            difference.engine,
            Value::Text("refused as invalid".to_owned())
        );
        assert_eq!(
            difference.showdown,
            Value::Text("refused as unavailable".to_owned())
        );
    }

    /// The engine is never given a side's choice as missing just because the other side's was
    /// refused, which would make it refuse the set as invalid whatever the refused choice was.
    #[test]
    fn a_refused_choice_is_tried_with_the_other_sides_choice() {
        let step = Choices {
            p1: Some("move 1, move 1".to_owned()),
            p2: Some("move 2, move 2".to_owned()),
            refused: vec![OneSidedChoice::default()],
        };
        for (side, mine, theirs) in [
            (SideId::P1, step.p1.clone(), step.p2.clone()),
            (SideId::P2, step.p2.clone(), step.p1.clone()),
        ] {
            let refused = "move 3, move 3";
            let tried = tried(&step, &refusal(side, refused, RefusalKind::Unavailable));
            let (refused_side, other) = match side {
                SideId::P1 => (&tried.p1, &tried.p2),
                SideId::P2 => (&tried.p2, &tried.p1),
            };
            assert_eq!(refused_side.as_deref(), Some(refused));
            assert_eq!(*other, theirs);
            assert_ne!(*refused_side, mine);
            assert!(tried.refused.is_empty());
        }
    }
}
