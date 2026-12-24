//! Recharging after Hyper Beam: the request that offers only Recharge, the choices it
//! takes and refuses, and the turn spent recharging.
//!
//! These check the engine's own rules. Whether it recharges as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, ActiveOptions, Arg, BattleSpec, BattleState, Choices, Gender, ItemId, LineKind,
    Locked, LogEntry, MoveId, NatureId, Phase, PlayerSpec, PokemonId, PokemonSet, Position,
    RegulationId, Request, Rest, RollId, RollValue, Rolls, SideChoice, SideId, SlotChoice,
    SpeciesId, StatsTable, StepError, step,
};

fn set(moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new("snorlax").unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new("honeygather").unwrap(),
        item: None,
        nature: NatureId::new("serious").unwrap(),
        stat_points: StatsTable {
            hp: 0,
            atk: 0,
            def: 0,
            spa: 0,
            spd: 0,
            spe: 0,
        },
        moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
    }
}

/// A battle at its first turn: p1a knows Hyper Beam and Nasty Plot, and everyone else
/// Nasty Plot. Player 1 has a third Pokémon to switch to.
fn started() -> BattleState {
    started_with(set(&["hyperbeam", "nastyplot"]))
}

/// The same, with another Pokémon in p1a.
fn started_with(p1a: PokemonSet) -> BattleState {
    let nasty_plot = set(&["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [
            player("Red", vec![p1a, nasty_plot.clone(), nasty_plot.clone()]),
            player("Blue", vec![nasty_plot.clone(), nasty_plot]),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = Choices {
        p1: Some(SideChoice::Team(vec![0, 1, 2])),
        p2: Some(SideChoice::Team(vec![0, 1])),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn chosen(index: u8, target: Option<Position>) -> SlotChoice {
    SlotChoice::Move {
        index,
        target,
        mega: false,
    }
}

fn p1_chooses(p1a: SlotChoice) -> Choices {
    Choices {
        p1: Some(SideChoice::Slots(vec![p1a, chosen(0, None)])),
        p2: Some(SideChoice::Slots(vec![chosen(0, None), chosen(0, None)])),
    }
}

/// p1a uses Hyper Beam on p2a, with these rolls chosen by name.
fn hyper_beam(rolls: &[(&str, RollValue)]) -> (BattleState, Vec<LogEntry>) {
    hyper_beam_from(&started(), rolls)
}

fn hyper_beam_from(
    state: &BattleState,
    rolls: &[(&str, RollValue)],
) -> (BattleState, Vec<LogEntry>) {
    let chosen_rolls: BTreeMap<RollId, RollValue> = rolls
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen_rolls,
        rest: Rest::Likeliest,
    };
    let turn = step(state, &p1_chooses(chosen(0, Some(Position::P2A))), rolls).unwrap();
    (turn.state, turn.log)
}

fn p1a_options(state: &BattleState) -> ActiveOptions {
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("expected a request");
    };
    let Request::Move { active, .. } = requests.p1 else {
        panic!("expected a move request");
    };
    active[0].clone()
}

fn kinds(log: &[LogEntry]) -> Vec<LineKind> {
    log.iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line.kind),
            LogEntry::Split { .. } => None,
        })
        .collect()
}

/// Whether the log says its Pokémon had to recharge.
fn recharged(log: &[LogEntry]) -> bool {
    log.iter().any(|entry| match entry {
        LogEntry::Line(line) => {
            line.kind == LineKind::Cant && line.args.get(1) == Some(&Arg::Text("recharge".into()))
        }
        LogEntry::Split { .. } => false,
    })
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

#[test]
fn hyper_beam_leaves_its_user_only_recharge_then_a_turn_spent_recharging() {
    let (state, log) = hyper_beam(&[]);
    assert!(kinds(&log).contains(&LineKind::MustRecharge));
    let options = p1a_options(&state);
    assert!(options.locked == Some(Locked::Recharge) && options.moves.is_empty());
    // Told it's trapped, though player 1 has someone to switch to.
    assert!(options.trapped && !options.maybe_trapped);

    // Another move, a target, or a switch is refused.
    for refused in [
        chosen(1, None),
        chosen(0, Some(Position::P2A)),
        SlotChoice::Switch(2),
    ] {
        let result =
            step(&state, &p1_chooses(refused), Rolls::likeliest()).map_err(|stopped| stopped.error);
        assert!(
            matches!(result, Err(StepError::InvalidChoice(_))),
            "{refused:?}: {result:?}"
        );
    }

    let hyper_beam_pp = state.pokemon(P1A).moves()[0].pp;
    let turn = step(&state, &p1_chooses(chosen(0, None)), Rolls::likeliest()).unwrap();
    assert!(recharged(&turn.log));
    assert_eq!(turn.state.pokemon(P1A).moves()[0].pp, hyper_beam_pp);
    // It can choose its moves again.
    let options = p1a_options(&turn.state);
    assert!(options.locked.is_none() && !options.trapped);
    assert_eq!(options.moves.len(), 2);
}

#[test]
fn leaving_the_choice_to_showdown_recharges() {
    let (state, _) = hyper_beam(&[]);
    let turn = step(&state, &p1_chooses(SlotChoice::Default), Rolls::likeliest()).unwrap();
    assert!(p1a_options(&turn.state).locked.is_none());
    assert!(recharged(&turn.log));
}

#[test]
fn a_hyper_beam_that_misses_needs_no_recharge() {
    let (state, log) = hyper_beam(&[("t1:p1a:hyperbeam:p2a:accuracy", RollValue::Happens(false))]);
    assert!(!kinds(&log).contains(&LineKind::MustRecharge));
    assert!(p1a_options(&state).locked.is_none());
}

#[test]
fn a_pokemon_that_has_to_recharge_isnt_offered_mega_evolution() {
    let mut abomasnow = set(&["hyperbeam", "nastyplot"]);
    abomasnow.species = SpeciesId::new("abomasnow").unwrap();
    abomasnow.item = Some(ItemId::new("abomasite").unwrap());
    let state = started_with(abomasnow);
    assert!(p1a_options(&state).can_mega);
    let (state, _) = hyper_beam_from(&state, &[]);
    let options = p1a_options(&state);
    assert!(options.locked == Some(Locked::Recharge) && !options.can_mega);
    // Asking to Mega Evolve with Recharge is taken, and the Mega Evolution left out, as
    // Showdown takes the lock first.
    let mega_recharge = SlotChoice::Move {
        index: 0,
        target: None,
        mega: true,
    };
    let turn = step(&state, &p1_chooses(mega_recharge), Rolls::likeliest()).unwrap();
    let p1a = turn.state.pokemon(P1A);
    assert_eq!(p1a.species(), SpeciesId::new("abomasnow").unwrap());
    assert!(p1a_options(&turn.state).can_mega);
}
