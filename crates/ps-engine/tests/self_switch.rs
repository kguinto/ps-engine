//! Moves that switch their user out, such as U-turn: the switch asked for partway
//! through the turn, and the rest of the turn after it.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Request, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, StepError, StepOutput, step,
};

fn set(species: &str, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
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

/// A battle at its first turn, each side bringing its whole team in order.
fn started(p1: Vec<PokemonSet>, p2: Vec<PokemonSet>) -> BattleState {
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let sizes = [p1.len(), p2.len()];
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        game_type: ps_engine::GameType::Doubles,
        patch: None,
        players: [player("Red", p1), player("Blue", p2)],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = |size: usize| Some(SideChoice::Team((0..).take(size).collect()));
    let teams = Choices {
        p1: team(sizes[0]),
        p2: team(sizes[1]),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn aimed(target: Option<Position>) -> SlotChoice {
    SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    }
}

/// The public lines of a kind.
fn lines(output: &StepOutput, kind: LineKind) -> Vec<&ps_engine::Line> {
    output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .filter(|line| line.kind == kind)
        .collect()
}

/// Red's Arcanine, the fastest, uses U-turn on Blue's lead, and everyone else Nasty Plot.
fn u_turn(red: Vec<PokemonSet>) -> StepOutput {
    let state = started(
        red,
        vec![
            set("snorlax", &["nastyplot"]),
            set("machamp", &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    step(&state, &choices, Rolls::likeliest()).unwrap()
}

fn red_team() -> Vec<PokemonSet> {
    vec![
        set("arcanine", &["uturn"]),
        set("snorlax", &["nastyplot"]),
        set("gengar", &["nastyplot"]),
    ]
}

#[test]
fn u_turn_stops_the_turn_until_its_player_chooses_who_comes_in() {
    let turn = u_turn(red_team());
    assert!(
        lines(&turn, LineKind::Boost).is_empty(),
        "no one else has moved"
    );
    assert_eq!(turn.state.turn(), 1);
    let Phase::Awaiting(requests) = turn.state.phase() else {
        panic!("the battle goes on");
    };
    assert!(matches!(&requests.p1, Request::Switch { slots, .. } if slots == &[true, false]));
    assert!(matches!(requests.p2, Request::Wait { .. }));

    // The state, rest of the turn included, survives being saved.
    let saved = serde_json::to_string(&turn.state).unwrap();
    let state: BattleState = serde_json::from_str(&saved).unwrap();
    assert_eq!(state, turn.state);

    let refused = step(
        &state,
        &Choices {
            p1: Some(SideChoice::Slots(vec![aimed(None)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .map_err(|stopped| stopped.error);
    assert!(matches!(refused, Err(StepError::InvalidChoice(_))));

    let rest = step(
        &state,
        &Choices {
            p1: Some(SideChoice::Slots(vec![SlotChoice::Switch(2)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let gengar = PokemonId {
        side: SideId::P1,
        index: 2,
    };
    assert_eq!(rest.state.position(gengar), Some(Position::P1A));
    // The other three moves come after the switch, and the next turn starts.
    assert_eq!(lines(&rest, LineKind::Switch).len(), 1);
    assert_eq!(lines(&rest, LineKind::Boost).len(), 3);
    assert_eq!(rest.state.turn(), 2);
}

#[test]
fn u_turn_with_no_one_to_bring_in_doesnt_stop_the_turn() {
    let mut red = red_team();
    red.pop();
    let turn = u_turn(red);
    assert_eq!(lines(&turn, LineKind::Boost).len(), 3);
    assert_eq!(turn.state.turn(), 2);
}

#[test]
fn a_user_that_faints_after_hitting_doesnt_switch_out() {
    let mut garchomp = set("garchomp", &["nastyplot"]);
    garchomp.ability = AbilityId::new("roughskin").unwrap();
    let mut state = started(
        vec![
            set("arcanine", &["pound", "uturn"]),
            set("snorlax", &["nastyplot"]),
            set("gengar", &["nastyplot"]),
        ],
        vec![garchomp, set("machamp", &["nastyplot"])],
    );
    let arcanine = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    let choose = |index| Choices {
        p1: Some(SideChoice::Slots(vec![
            SlotChoice::Move {
                index,
                target: Some(Position::P2A),
                mega: false,
            },
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    // Rough Skin takes an eighth of Arcanine's HP for each Pound, until one more hit
    // knocks it out.
    let eighth = state.pokemon(arcanine).stats().hp / 8;
    while state.pokemon(arcanine).hp() > eighth {
        state = step(&state, &choose(0), Rolls::likeliest()).unwrap().state;
    }
    let turn = step(&state, &choose(1), Rolls::likeliest()).unwrap();
    assert_eq!(turn.state.pokemon(arcanine).hp(), 0);
    // The turn didn't stop for a switch: it went on to its end, where Arcanine is to be
    // replaced.
    assert_eq!(lines(&turn, LineKind::Upkeep).len(), 1);
    let Phase::Awaiting(requests) = turn.state.phase() else {
        panic!("the battle goes on");
    };
    assert!(matches!(&requests.p1, Request::Switch { slots, .. } if slots == &[true, false]));
    assert_eq!(turn.state.side(SideId::P1).lineup(), [0, 1, 2]);
}
