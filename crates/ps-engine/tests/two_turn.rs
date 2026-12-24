//! Two-turn moves, with Phantom Force: the request that offers only the move once it has
//! charged, the choices it takes and refuses, and the strike, which takes no PP.
//!
//! These check the engine's own rules. Whether the moves play as on Showdown is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, ActiveOptions, Arg, BattleSpec, BattleState, Choices, ConditionId, Effect, Gender,
    LineKind, Locked, LogEntry, MoveId, NatureId, Phase, PlayerSpec, PokemonId, PokemonSet,
    Position, RegulationId, Request, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable,
    StepError, Tag, step,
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

/// A doubles battle at its first turn: p1a knows Phantom Force and Nasty Plot, and
/// everyone else Nasty Plot. Player 1 has a third Pokémon to switch to.
fn started() -> BattleState {
    let nasty_plot = set(&["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let p1a = set(&["phantomforce", "nastyplot"]);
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

fn p1a_options(state: &BattleState) -> ActiveOptions {
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("expected a request");
    };
    let Request::Move { active, .. } = requests.p1 else {
        panic!("expected a move request");
    };
    active[0].clone()
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

#[test]
fn a_charged_move_is_all_its_user_can_choose_and_its_strike_takes_no_pp() {
    let charge = chosen(0, Some(Position::P2A));
    let charged = step(&started(), &p1_chooses(charge), Rolls::likeliest()).unwrap();
    let options = p1a_options(&charged.state);
    let phantom_force = MoveId::new("phantomforce").unwrap();
    assert_eq!(options.locked, Some(Locked::Move(phantom_force)));
    assert!(options.moves.is_empty() && options.trapped && !options.can_mega);
    let json = serde_json::to_value(options.locked).unwrap();
    assert_eq!(json, serde_json::json!({ "move": "phantomforce" }));

    // Another move, a target, or a switch is refused.
    for refused in [
        chosen(1, None),
        chosen(0, Some(Position::P2A)),
        SlotChoice::Switch(2),
    ] {
        let result = step(&charged.state, &p1_chooses(refused), Rolls::likeliest())
            .map_err(|stopped| stopped.error);
        assert!(
            matches!(result, Err(StepError::InvalidChoice(_))),
            "{refused:?}: {result:?}"
        );
    }

    let pp = charged.state.pokemon(P1A).moves()[0].pp;
    let turn = step(
        &charged.state,
        &p1_chooses(chosen(0, None)),
        Rolls::likeliest(),
    )
    .unwrap();
    let locked_move = Arg::Tag(
        Tag::From,
        Some(Box::new(Arg::Effect(Effect::Condition(
            ConditionId::new("lockedmove").unwrap(),
        )))),
    );
    let struck = turn.log.iter().any(|entry| match entry {
        LogEntry::Line(line) => line.kind == LineKind::Move && line.args.contains(&locked_move),
        LogEntry::Split { .. } => false,
    });
    assert!(struck);
    assert_eq!(turn.state.pokemon(P1A).moves()[0].pp, pp);
    let options = p1a_options(&turn.state);
    assert!(options.locked.is_none() && !options.trapped);
    assert_eq!(options.moves.len(), 2);
}
