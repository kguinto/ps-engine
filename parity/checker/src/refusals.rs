//! Tries the choices that Showdown refused before a step on the engine, which has to refuse
//! them too, and compares what the player is asked after each.
//!
//! A scenario can list choices Showdown refuses before a step's own, and the recording keeps
//! whether Showdown called each invalid (it could never work) or unavailable (it can't right
//! now, and the refusal showed the player something), and the player's request afterwards.
//! Each is given to the engine with the other side's choice from the step, so the engine
//! sees a whole set of choices, as Showdown does: a side is left out only when the step
//! leaves it out, because it wasn't asked. The engine has to refuse the choice as the same
//! kind. A choice the checker can't put in the engine's terms could never be made, so it
//! counts as refused as invalid.
//!
//! An unavailable choice gives back a new state, whose request shows what the refusal
//! showed. The next refusal, and the step itself, are played from that state, as Showdown
//! keeps what it showed for the rest of the decision. After each refusal, the refused
//! side's request on the engine is compared with Showdown's.
//!
//! Two refusals can't be put to the engine yet, so a step stops as unported at the first of
//! them. One is a choice Showdown refuses by sending a new request rather than an error, as
//! it does with `testfight` while a Pokémon may be locked into a move: the engine's choices
//! have no `testfight`. The other is a choice made after the side's own and before the other
//! side's, which Showdown refuses when the first can't be taken back: the engine takes both
//! sides' choices at once, so stopping a player taking one back is up to the app.

use ps_engine::{BattleState, Phase, Rest, Rolls, SideId, StepError};

use crate::check::{StepResult, failure, read_choices};
use crate::compare;
#[cfg(test)]
use crate::recording::OneSidedChoice;
use crate::recording::{Choices, Refusal, RefusalKind, Step};
use crate::showdown;
use crate::verdict::{Difference, Mismatch, Part, Place, Value, Verdict};

/// Tries each choice that Showdown refused before the step at `index`, on the engine, and
/// gives back the state to play the step from.
pub(crate) fn try_refusals(
    index: usize,
    state: &BattleState,
    expected: &Step,
    numbers: &[u32],
    see: &mut dyn FnMut(&StepResult),
) -> Result<BattleState, Verdict> {
    let mut state = state.clone();
    for (at, refusal) in expected.refused.iter().enumerate() {
        let number = at + 1;
        if let Some(what) = unported(refusal) {
            return Err(Verdict::Unported(what.to_owned()));
        }
        let engine = match read_choices(&tried(&expected.choices, refusal), &state) {
            Err(_) => RefusalKind::Invalid,
            Ok(choices) => {
                let rolls = Rolls {
                    chosen: &expected.named,
                    rest: Rest::List(numbers),
                };
                let result = ps_engine::step(&state, &choices, rolls);
                see(&result);
                match result {
                    Ok(_) => {
                        return Err(differs(index, number, "accepted".to_owned(), refusal.kind));
                    }
                    Err(StepError::Unported(what)) => {
                        return Err(Verdict::Unported(what.into_owned()));
                    }
                    Err(StepError::InvalidChoice(_)) => RefusalKind::Invalid,
                    Err(StepError::UnavailableChoice(refused)) => {
                        state = refused.state;
                        RefusalKind::Unavailable
                    }
                    Err(error) => return Err(failure(Some(index), error.to_string())),
                }
            }
        };
        if engine != refusal.kind {
            return Err(differs(index, number, refused_as(engine), refusal.kind));
        }
        let asked = match state.phase() {
            Phase::Awaiting(requests) => {
                let both = showdown::request::requests(&requests);
                match refusal.side {
                    SideId::P1 => both.p1,
                    SideId::P2 => both.p2,
                }
            }
            Phase::NotStarted | Phase::Ended(_) => serde_json::Value::Null,
        };
        if let Some((path, found)) = compare::values(&refusal.request, &asked) {
            return Err(Verdict::Mismatch(Mismatch::Difference(Difference {
                place: Place::Step {
                    index,
                    part: Part::RefusalRequest(number, path),
                },
                showdown: found.showdown,
                engine: found.engine,
                before: Vec::new(),
            })));
        }
    }
    Ok(state)
}

/// What stops a refusal being put to the engine, if anything.
fn unported(refusal: &Refusal) -> Option<&'static str> {
    if refusal.after_own_choice {
        Some("a choice refused after the side's own")
    } else if refusal.kind == RefusalKind::Updated {
        Some("a choice refused with a new request")
    } else {
        None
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
            after_own_choice: false,
            error: "refused".to_owned(),
            request: serde_json::Value::Null,
        }
    }

    /// The example's second step, with one choice refused before it, after which p1 is
    /// asked what it was asked before.
    fn refused_before(kind: RefusalKind) -> Step {
        let (_, recording) = example();
        let mut step = recording.steps[1].clone();
        // Not something the checker can read, so the engine can never be given it.
        step.refused = vec![Refusal {
            request: recording.steps[0].requests.p1.clone(),
            ..refusal(SideId::P1, "nonsense", kind)
        }];
        step
    }

    /// The state the example's second step starts from.
    fn at_team_preview() -> BattleState {
        let (scenario, _) = example();
        let state = set_up(&scenario).unwrap();
        ps_engine::step(&state, &ps_engine::Choices::none(), Rolls::likeliest())
            .unwrap()
            .state
    }

    #[test]
    fn a_refused_choice_the_engine_can_never_make_counts_as_invalid() {
        let state = at_team_preview();
        let tried = |kind| try_refusals(1, &state, &refused_before(kind), &[], &mut |_| {});
        // As Showdown said, and the request afterwards is the same, so the step is played
        // from the same state.
        assert_eq!(tried(RefusalKind::Invalid), Ok(state.clone()));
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

    #[test]
    fn the_request_after_a_refused_choice_is_compared() {
        let state = at_team_preview();
        let mut step = refused_before(RefusalKind::Invalid);
        step.refused[0].request["maxChosenTeamSize"] = 3.into();
        let Err(Verdict::Mismatch(Mismatch::Difference(difference))) =
            try_refusals(1, &state, &step, &[], &mut |_| {})
        else {
            panic!("expected a difference");
        };
        let part = Part::RefusalRequest(1, "/maxChosenTeamSize".to_owned());
        assert_eq!(difference.place, Place::Step { index: 1, part });
        assert_eq!(difference.showdown, Value::Text("3".to_owned()));
    }

    /// Refusals the engine can't be asked about yet stop the step as unported, but only once
    /// those before them have been tried.
    #[test]
    fn refusals_the_engine_cant_take_yet_are_unported() {
        let state = at_team_preview();
        let after_own_choice = Refusal {
            after_own_choice: true,
            ..refusal(SideId::P1, "move 1, move 1", RefusalKind::Invalid)
        };
        let updated = refusal(SideId::P1, "testfight, move 1", RefusalKind::Updated);
        for (refused, what) in [
            (after_own_choice, "a choice refused after the side's own"),
            (updated, "a choice refused with a new request"),
        ] {
            let mut step = refused_before(RefusalKind::Invalid);
            step.refused.push(refused.clone());
            assert_eq!(
                try_refusals(1, &state, &step, &[], &mut |_| {}),
                Err(Verdict::Unported(what.to_owned()))
            );
            // One before it that differs is found first.
            let mut step = refused_before(RefusalKind::Unavailable);
            step.refused.push(refused);
            assert!(matches!(
                try_refusals(1, &state, &step, &[], &mut |_| {}),
                Err(Verdict::Mismatch(_))
            ));
        }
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
