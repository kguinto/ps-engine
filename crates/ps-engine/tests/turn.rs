//! Playing turns: the order of moves, speed ties, PP, accuracy and the end of the turn.
//!
//! These check the engine's own rules and what it refuses. Whether it plays turns as
//! Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollValue, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, StepError, step,
};

fn set(species: &str, spe: u16, moves: &[&str]) -> PokemonSet {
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
            spe,
        },
        moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
    }
}

/// A battle at its first turn, with two Pokémon on each side.
fn started(p1: [PokemonSet; 2], p2: [PokemonSet; 2]) -> BattleState {
    let player = |name: &str, team: [PokemonSet; 2]| PlayerSpec {
        name: name.to_owned(),
        team: team.to_vec(),
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        players: [player("Red", p1), player("Blue", p2)],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = || Some(SideChoice::Team(vec![0, 1]));
    let teams = Choices {
        p1: teams(),
        p2: teams(),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn moves(slots: [(u8, Option<Position>); 2]) -> SideChoice {
    SideChoice::Slots(
        slots
            .iter()
            .map(|&(index, target)| SlotChoice::Move {
                index,
                target,
                mega: false,
            })
            .collect(),
    )
}

/// Who used a move, in order.
fn users(log: &[LogEntry]) -> Vec<String> {
    log.iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) if line.kind == LineKind::Move => match &line.args[0] {
                ps_engine::Arg::Pokemon(pokemon) => pokemon.position.map(|p| p.to_string()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

const SELF: [(u8, Option<Position>); 2] = [(0, None), (0, None)];

#[test]
fn faster_pokemon_move_first_and_priority_goes_before_speed() {
    let state = started(
        [
            set("snorlax", 0, &["nastyplot"]),
            set("garchomp", 32, &["nastyplot"]),
        ],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(users(&turn.log), ["p1b", "p2a", "p2b", "p1a"]);
    assert_eq!(turn.state.turn(), 2);
    assert!(turn.rolls.is_empty());

    let state = started(
        [
            set("snorlax", 0, &["helpinghand"]),
            set("garchomp", 32, &["nastyplot"]),
        ],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves([(0, Some(Position::P1B)), (0, None)])),
        p2: Some(moves(SELF)),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(users(&turn.log), ["p1a", "p1b", "p2a", "p2b"]);
}

#[test]
fn a_tie_is_settled_by_its_roll() {
    let four = || set("snorlax", 0, &["nastyplot"]);
    let state = started([four(), four()], [four(), four()]);
    let choices = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let order = vec![Position::P2B, Position::P1A, Position::P2A, Position::P1B];
    let chosen = BTreeMap::from([(
        "t1:start:move-order".parse().unwrap(),
        RollValue::Order(order.clone()),
    )]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let turn = step(&state, &choices, rolls).unwrap();
    // The first goes first. The rest are tied again before each move, and those ties
    // weren't chosen, so they go in the likeliest order.
    assert_eq!(users(&turn.log)[0], "p2b");
    let names: Vec<String> = turn.rolls.iter().map(|r| r.id.to_string()).collect();
    assert_eq!(
        names,
        [
            "t1:start:move-order",
            "t1:after-p2b:move-order",
            "t1:after-p1a:move-order",
        ]
    );
    assert!(turn.unused.is_empty());
}

#[test]
fn a_move_takes_pp_and_one_without_pp_cant_be_chosen() {
    let state = started(
        [
            set("snorlax", 0, &["recover", "nastyplot"]),
            set("garchomp", 0, &["nastyplot"]),
        ],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let mut state = state;
    let snorlax = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    // Recover has 8 PP in Champions.
    for left in (0..8).rev() {
        state = step(&state, &choices, Rolls::likeliest()).unwrap().state;
        assert_eq!(state.pokemon(snorlax).moves()[0].pp, left);
    }
    let error = step(&state, &choices, Rolls::likeliest()).unwrap_err();
    assert!(matches!(error, StepError::UnavailableChoice(_)), "{error}");
}

#[test]
fn accuracy_takes_a_number_and_can_miss() {
    let state = started(
        [
            set("snorlax", 0, &["screech"]),
            set("garchomp", 0, &["nastyplot"]),
        ],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves([(0, Some(Position::P2A)), (0, None)])),
        p2: Some(moves(SELF)),
    };
    let hit = step(&state, &choices, Rolls::list(&[0])).unwrap();
    assert_eq!(hit.consumed, 1);
    assert_eq!(hit.rolls[0].id.to_string(), "t1:p1a:screech:p2a:accuracy");
    let kangaskhan = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    assert_eq!(hit.state.pokemon(kangaskhan).boosts().def, -2);

    // Screech can't miss with 100% accuracy, but the roll is still made, and setting it
    // by name makes it miss.
    let chosen = BTreeMap::from([(hit.rolls[0].id, RollValue::Happens(false))]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let missed = step(&state, &choices, rolls).unwrap();
    assert_eq!(missed.state.pokemon(kangaskhan).boosts().def, 0);
    assert!(
        missed
            .log
            .iter()
            .any(|entry| matches!(entry, LogEntry::Line(line) if line.kind == LineKind::Miss))
    );
}

#[test]
fn what_isnt_supported_is_named() {
    let state = started(
        [
            set("snorlax", 0, &["bodyslam", "curse"]),
            set("garchomp", 0, &["nastyplot"]),
        ],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let with = |slot: (u8, Option<Position>)| Choices {
        p1: Some(moves([slot, (0, None)])),
        p2: Some(moves(SELF)),
    };
    let not_supported = |choices: &Choices| match step(&state, choices, Rolls::likeliest()) {
        Err(StepError::Unported(what)) => what.into_owned(),
        other => panic!("expected it to be unported, got {other:?}"),
    };
    assert_eq!(not_supported(&with((0, Some(Position::P2A)))), "attacks");
    assert_eq!(not_supported(&with((1, None))), "move: Curse");
    let switch = Choices {
        p1: Some(SideChoice::Slots(vec![
            SlotChoice::Switch(2),
            SlotChoice::Pass,
        ])),
        p2: Some(moves(SELF)),
    };
    assert!(step(&state, &switch, Rolls::likeliest()).is_err());
    // A move that needs a target has to be given one.
    let error = step(&state, &with((0, None)), Rolls::likeliest()).unwrap_err();
    assert!(matches!(error, StepError::InvalidChoice(_)), "{error}");
}
