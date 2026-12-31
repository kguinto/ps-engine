//! Checks that a battle saved and loaded between steps plays on the same, at a point
//! where a saved state has to carry more than the field: a switch request partway
//! through the turn, while a Pokémon Revival Blessing brought back waits in its slot,
//! off the field, for the request's switches to be over.
//!
//! Each scenario named is played twice with its recording's choices and random results:
//! once straight, and once saving each step's state as JSON and loading it again before
//! the next. Every step has to give the same, and one of the states saved has to be at
//! such a request, so the scenario still reaches it. Whether the engine plays the
//! scenario as Showdown does is the parity check's job, not this test's.
//!
//! Usage: `cargo test -p parity --locked --test save_and_load`

use parity::battle_files::BattleFiles;
use parity::check;
use ps_engine::{BattleState, Phase, Request, Rest, Rolls, SideId, StepOutput};

/// Scenarios that stop for a switch request while a revived Pokémon waits off the field.
const SCENARIOS: [&str; 2] = [
    "choice/revival-blessing-pass-revived-waits-out-foes-emergency-exit",
    "choice/revival-blessing-pass-revived-waits-out-foes-emergency-exit-to-end-of-turn",
];

/// A state saved as JSON and loaded again.
fn saved_and_loaded(state: &BattleState) -> BattleState {
    let saved = serde_json::to_string(state).expect("a state can be saved");
    serde_json::from_str(&saved).expect("a saved state loads")
}

/// Whether a state waits for a switch while a revived Pokémon is in its slot but off the
/// field, as its saved form shows.
fn revived_waits_for_a_switch(state: &BattleState) -> bool {
    let asked = match state.phase() {
        Phase::Awaiting(requests) => SideId::ALL
            .into_iter()
            .any(|side| matches!(requests.side(side), Request::Switch { .. })),
        Phase::NotStarted | Phase::Ended(_) => false,
    };
    let saved = serde_json::to_value(state).expect("a state can be saved");
    asked && saved.get("off_field_in_slot").is_some()
}

/// Plays a scenario's recorded steps, loading each state from its saved form first if
/// `reload` is set. Gives each step's output.
fn play(name: &str, reload: bool) -> Vec<StepOutput> {
    let files = BattleFiles::find().unwrap();
    let (scenario, recording) = files.load(name).unwrap();
    let numbers: Vec<u32> = recording
        .steps
        .iter()
        .flat_map(|step| &step.rolls)
        .map(|roll| roll.1)
        .collect();
    let mut left = &numbers[..];
    let mut state = check::set_up(&scenario).unwrap();
    let mut outputs = Vec::new();
    for (index, step) in recording.steps.iter().enumerate() {
        // As the parity check does: a later step with no choices has only refused ones,
        // after the battle is over.
        if index > 0 && step.choices.p1.is_none() && step.choices.p2.is_none() {
            continue;
        }
        if reload {
            let loaded = saved_and_loaded(&state);
            assert_eq!(
                loaded, state,
                "{name}: the state loaded isn't the one saved"
            );
            state = loaded;
        }
        let choices = check::read_choices(&step.choices, &state).unwrap();
        let rolls = Rolls {
            chosen: &step.named,
            rest: Rest::List(left),
        };
        let output = ps_engine::step(&state, &choices, rolls)
            .unwrap_or_else(|stopped| panic!("{name}: {}", stopped.error));
        left = &left[output.consumed..];
        state = output.state.clone();
        outputs.push(output);
    }
    outputs
}

#[test]
fn a_battle_saved_while_a_revived_pokemon_waits_for_a_switch_plays_on_the_same() {
    for name in SCENARIOS {
        let straight = play(name, false);
        assert!(
            straight
                .iter()
                .any(|output| revived_waits_for_a_switch(&output.state)),
            "{name} no longer stops for a switch while a revived Pokémon waits"
        );
        let reloaded = play(name, true);
        assert_eq!(straight.len(), reloaded.len(), "{name}");
        for (index, (a, b)) in straight.iter().zip(&reloaded).enumerate() {
            assert_eq!(a, b, "{name}, step {index}");
        }
    }
}
