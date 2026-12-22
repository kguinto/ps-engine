//! Playing turns: the order of moves, speed ties, PP, accuracy and the end of the turn.
//!
//! These check the engine's own rules and what it refuses. Whether it plays turns as
//! Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, GameType, Gender, LineKind, LogEntry, MoveId,
    NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollValue, Rolls,
    SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepError, step,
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
        game_type: GameType::Doubles,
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
    assert_eq!(
        not_supported(&with((0, Some(Position::P2A)))),
        "move: Body Slam"
    );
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

fn with_ability(mut set: PokemonSet, ability: &str) -> PokemonSet {
    set.ability = AbilityId::new(ability).unwrap();
    set
}

fn kinds(log: &[LogEntry]) -> Vec<LineKind> {
    log.iter()
        .map(|entry| match entry {
            LogEntry::Line(line) => line.kind,
            LogEntry::Split { secret, .. } => secret.kind,
        })
        .collect()
}

#[test]
fn weather_counts_down_and_ends() {
    let mut state = started(
        [
            with_ability(set("torkoal", 0, &["nastyplot"]), "drought"),
            set("snorlax", 0, &["nastyplot"]),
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
    for left in (1..5).rev() {
        state = step(&state, &choices, Rolls::likeliest()).unwrap().state;
        assert_eq!(state.weather().unwrap().turns, left);
    }
    let last = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(last.state.weather(), None);
    let kinds = kinds(&last.log);
    let ended = kinds.iter().position(|k| *k == LineKind::Weather).unwrap();
    assert_eq!(kinds[ended + 1], LineKind::Upkeep);
}

#[test]
fn a_sandstorm_hurts_the_fastest_first_with_ties_named_for_its_step() {
    let snorlax = || set("snorlax", 0, &["nastyplot"]);
    let state = started(
        [
            with_ability(set("tyranitar", 0, &["nastyplot"]), "sandstream"),
            snorlax(),
        ],
        [snorlax(), snorlax()],
    );
    let choices = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let order = vec![Position::P2B, Position::P1B, Position::P2A];
    let chosen = BTreeMap::from([(
        "t1:end-1#2:effect-order".parse().unwrap(),
        RollValue::Order(order.clone()),
    )]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let turn = step(&state, &choices, rolls).unwrap();
    assert!(turn.unused.is_empty());
    let hurt: Vec<Position> = turn
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Split { secret, .. } if secret.kind == LineKind::Damage => {
                match &secret.args[0] {
                    ps_engine::Arg::Pokemon(pokemon) => pokemon.position,
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    // Tyranitar is a Rock type.
    assert_eq!(hurt, order);
    let p2a = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    let pokemon = turn.state.pokemon(p2a);
    assert_eq!(pokemon.hp(), pokemon.stats().hp - pokemon.stats().hp / 16);
}

#[test]
fn speed_boost_raises_speed_at_the_end_of_each_turn() {
    let state = started(
        [
            with_ability(set("blaziken", 0, &["nastyplot"]), "speedboost"),
            set("snorlax", 0, &["nastyplot"]),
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
    let blaziken = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    let pokemon = turn.state.pokemon(blaziken);
    assert_eq!(pokemon.boosts().spe, 1);
    // Its Speed is recorded at the end of the turn, before Speed Boost.
    assert_eq!(pokemon.recorded_speed(), i32::from(pokemon.stats().spe));
}

#[test]
fn spite_takes_pp_from_the_last_move_used() {
    let state = started(
        [
            set("gengar", 0, &["spite"]),
            set("snorlax", 0, &["nastyplot"]),
        ],
        [
            set("snorlax", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves([(0, Some(Position::P2A)), (0, None)])),
        p2: Some(moves(SELF)),
    };
    let target = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    // Ties between the two Snorlax take numbers too.
    // Gengar moves first, before its target has used anything, so it fails.
    let first = step(&state, &choices, Rolls::list(&[0; 20])).unwrap();
    assert!(kinds(&first.log).contains(&LineKind::Fail));
    assert_eq!(first.state.pokemon(target).moves()[0].pp, 19);
    let second = step(&first.state, &choices, Rolls::list(&[0; 20])).unwrap();
    assert!(kinds(&second.log).contains(&LineKind::Activate));
    assert_eq!(second.state.pokemon(target).moves()[0].pp, 14);
}

#[test]
fn helping_hand_lasts_until_the_end_of_the_turn() {
    let state = started(
        [
            set("snorlax", 32, &["helpinghand"]),
            set("garchomp", 0, &["nastyplot"]),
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
    assert!(kinds(&turn.log).contains(&LineKind::SingleTurn));
    let garchomp = PokemonId {
        side: SideId::P1,
        index: 1,
    };
    assert!(turn.state.pokemon(garchomp).volatiles().is_empty());
}

#[test]
fn trick_room_reverses_the_order_and_tailwind_doubles_speed() {
    let state = started(
        [
            set("alakazam", 0, &["trickroom", "nastyplot"]),
            set("pelipper", 0, &["tailwind", "nastyplot"]),
        ],
        [
            set("snorlax", 0, &["nastyplot"]),
            set("garchomp", 0, &["nastyplot"]),
        ],
    );
    let first = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let turn = step(&state, &first, Rolls::likeliest()).unwrap();
    assert_eq!(
        turn.state.field().values().copied().collect::<Vec<_>>(),
        [4]
    );
    assert_eq!(
        turn.state
            .side(SideId::P1)
            .conditions()
            .values()
            .copied()
            .collect::<Vec<_>>(),
        [3]
    );
    let second = Choices {
        p1: Some(moves([(1, None), (1, None)])),
        p2: Some(moves(SELF)),
    };
    let turn = step(&turn.state, &second, Rolls::likeliest()).unwrap();
    // Slowest first: Snorlax (50), Garchomp (122), then Tailwind's side, Pelipper (85,
    // doubled) and Alakazam (140, doubled).
    assert_eq!(users(&turn.log), ["p2a", "p2b", "p1b", "p1a"]);
}

#[test]
fn quick_claw_rolls_for_each_move() {
    let mut claw = set("snorlax", 0, &["nastyplot"]);
    claw.item = Some(ps_engine::ItemId::new("quickclaw").unwrap());
    let state = started(
        [claw, set("garchomp", 0, &["nastyplot"])],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let chosen = BTreeMap::from([(
        "t1:p1a:quickclaw:activates".parse().unwrap(),
        RollValue::Happens(true),
    )]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let turn = step(&state, &choices, rolls).unwrap();
    assert!(turn.unused.is_empty());
    assert_eq!(users(&turn.log)[0], "p1a");
    let unlucky = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(users(&unlucky.log)[0], "p1b");
}

#[test]
fn quick_claw_rolls_for_a_move_with_raised_priority_too() {
    // Showdown's check is on the fraction of priority so far, which starts at 0, not
    // on the move's priority (`parity/scenarios/item/quick-claw-rolls-for-a-priority-move`).
    let mut claw = set("snorlax", 0, &["helpinghand"]);
    claw.item = Some(ps_engine::ItemId::new("quickclaw").unwrap());
    let state = started(
        [claw, set("garchomp", 0, &["nastyplot"])],
        [
            set("kangaskhan", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves([(0, Some(Position::P1B)), (0, None)])),
        p2: Some(moves(SELF)),
    };
    let turn = step(&state, &choices, Rolls::list(&[u32::MAX])).unwrap();
    assert_eq!(turn.consumed, 1);
    assert_eq!(turn.rolls[0].id.to_string(), "t1:p1a:quickclaw:activates");
}

#[test]
fn a_choice_item_locks_its_holder_into_its_move() {
    let mut scarf = set("snorlax", 0, &["nastyplot", "swordsdance"]);
    scarf.item = Some(ps_engine::ItemId::new("choicescarf").unwrap());
    let state = started(
        [scarf, set("garchomp", 0, &["nastyplot"])],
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
    let holder = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    let slots = turn.state.pokemon(holder).moves();
    assert!(!slots[0].disabled && slots[1].disabled);
    let other = Choices {
        p1: Some(moves([(1, None), (0, None)])),
        p2: Some(moves(SELF)),
    };
    let error = step(&turn.state, &other, Rolls::likeliest()).unwrap_err();
    assert!(matches!(error, StepError::UnavailableChoice(_)), "{error}");
}

#[test]
fn tailwind_ending_on_both_sides_is_a_tie() {
    let tailwind = || set("pelipper", 0, &["tailwind"]);
    let state = started(
        [tailwind(), set("snorlax", 0, &["nastyplot"])],
        [tailwind(), set("garchomp", 0, &["nastyplot"])],
    );
    let choices = Choices {
        p1: Some(moves(SELF)),
        p2: Some(moves(SELF)),
    };
    let mut state = state;
    for _ in 0..3 {
        let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
        state = turn.state;
    }
    let last = step(&state, &choices, Rolls::likeliest()).unwrap();
    let names: Vec<String> = last.rolls.iter().map(|r| r.id.to_string()).collect();
    assert!(
        names.contains(&"t4:end-26:effect-order".to_owned()),
        "{names:?}"
    );
    assert!(last.state.side(SideId::P1).conditions().is_empty());
}

#[test]
fn prankster_at_a_dark_type_isnt_supported() {
    let state = started(
        [
            with_ability(set("snorlax", 0, &["screech"]), "prankster"),
            set("garchomp", 0, &["nastyplot"]),
        ],
        [
            set("tyranitar", 0, &["nastyplot"]),
            set("metagross", 0, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(moves([(0, Some(Position::P2A)), (0, None)])),
        p2: Some(moves(SELF)),
    };
    let error = step(&state, &choices, Rolls::likeliest()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "not supported yet: Prankster's move at a Dark type"
    );
}
