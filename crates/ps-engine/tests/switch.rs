//! Switching during a turn: the order switches go in, what a Pokémon leaving loses, the
//! lineup the next request shows, and the switches that are refused.
//!
//! These check the engine's own rules. Whether it switches as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, Choices, Gender, ItemId, LineKind,
    LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest,
    RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepError, step,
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

/// A battle at its first turn, each side bringing its whole team in order.
fn started(p1: Vec<PokemonSet>, p2: Vec<PokemonSet>) -> BattleState {
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let sizes = [p1.len(), p2.len()];
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [player("Red", p1), player("Blue", p2)],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = |size: usize| Some(SideChoice::Team((0..).take(size.min(4)).collect()));
    let teams = Choices {
        p1: team(sizes[0]),
        p2: team(sizes[1]),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn snorlax() -> PokemonSet {
    set("snorlax", 0, &["nastyplot"])
}

const FIRST_MOVE: SlotChoice = SlotChoice::Move {
    index: 0,
    target: None,
    mega: false,
};

fn slots(slots: &[SlotChoice]) -> SideChoice {
    SideChoice::Slots(slots.to_vec())
}

/// The kind of each line, and the position of the Pokémon it's about.
fn lines(log: &[LogEntry]) -> Vec<(LineKind, Option<String>)> {
    log.iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .filter(|line| matches!(line.kind, LineKind::Switch | LineKind::Move))
        .map(|line| {
            let position = match line.args.first() {
                Some(Arg::Pokemon(pokemon)) => pokemon.position.map(|p| p.to_string()),
                _ => None,
            };
            (line.kind, position)
        })
        .collect()
}

#[test]
fn switches_go_before_moves_and_the_lineup_follows() {
    let state = started(
        vec![
            set("snorlax", 0, &["nastyplot"]),
            snorlax(),
            set("alakazam", 0, &["nastyplot"]),
        ],
        vec![snorlax(), snorlax()],
    );
    let choices = Choices {
        p1: Some(slots(&[FIRST_MOVE, SlotChoice::Switch(2)])),
        p2: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(lines(&turn.log)[0], (LineKind::Switch, Some("p1b".into())));
    let alakazam = PokemonId {
        side: SideId::P1,
        index: 2,
    };
    assert_eq!(turn.state.position(alakazam), Some(Position::P1B));
    assert_eq!(turn.state.side(SideId::P1).lineup(), [0, 2, 1]);
    assert_eq!(turn.state.turn(), 2);
    // The moves are put in order once Alakazam is in, so the tie between the three
    // Snorlax is named after that moment.
    let names: Vec<String> = turn.rolls.iter().map(|roll| roll.id.to_string()).collect();
    assert_eq!(names[0], "t1:switch-in:move-order");
}

#[test]
fn a_pokemon_leaving_loses_its_stat_changes() {
    let state = started(
        vec![snorlax(), snorlax(), set("alakazam", 0, &["nastyplot"])],
        vec![snorlax(), snorlax()],
    );
    let both_move = Choices {
        p1: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
        p2: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
    };
    let boosted = step(&state, &both_move, Rolls::likeliest()).unwrap().state;
    let first = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    assert_eq!(boosted.pokemon(first).boosts().get(BoostStat::Spa), 2);
    let switch = Choices {
        p1: Some(slots(&[SlotChoice::Switch(2), FIRST_MOVE])),
        p2: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
    };
    let turn = step(&boosted, &switch, Rolls::likeliest()).unwrap();
    let pokemon = turn.state.pokemon(first);
    assert_eq!(pokemon.boosts().get(BoostStat::Spa), 0);
    assert_eq!(pokemon.last_move(), None);
    assert_eq!(turn.state.position(first), None);
    // Its PP stays used.
    assert_eq!(pokemon.moves()[0].pp, pokemon.moves()[0].max_pp - 1);
}

#[test]
fn switches_tied_on_speed_are_settled_by_their_roll() {
    let state = started(
        vec![
            snorlax(),
            snorlax(),
            set("alakazam", 0, &["nastyplot"]),
            set("garchomp", 0, &["nastyplot"]),
        ],
        vec![snorlax(), snorlax()],
    );
    let choices = Choices {
        p1: Some(slots(&[SlotChoice::Switch(2), SlotChoice::Switch(3)])),
        p2: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
    };
    let chosen = BTreeMap::from([(
        "t1:start:switch-order".parse().unwrap(),
        RollValue::Order(vec![Position::P1B, Position::P1A]),
    )]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let turn = step(&state, &choices, rolls).unwrap();
    assert!(turn.unused.is_empty());
    let switches: Vec<_> = lines(&turn.log)
        .into_iter()
        .filter(|(kind, _)| *kind == LineKind::Switch)
        .map(|(_, position)| position.unwrap())
        .collect();
    assert_eq!(switches, ["p1b", "p1a"]);
}

#[test]
fn switches_that_cant_be_made_are_refused_as_invalid() {
    let state = started(
        vec![snorlax(), snorlax(), set("alakazam", 0, &["nastyplot"])],
        vec![snorlax(), snorlax()],
    );
    let refused = |p1: &[SlotChoice]| {
        let choices = Choices {
            p1: Some(slots(p1)),
            p2: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
        };
        match step(&state, &choices, Rolls::likeliest()).map_err(|stopped| stopped.error) {
            Err(StepError::InvalidChoice(why)) => why,
            other => panic!("expected it to be refused, got {other:?}"),
        }
    };
    // To a Pokémon on the field, to one that isn't there, and to the same one twice.
    refused(&[SlotChoice::Switch(1), FIRST_MOVE]);
    refused(&[SlotChoice::Switch(3), FIRST_MOVE]);
    let twice = refused(&[SlotChoice::Switch(2), SlotChoice::Switch(2)]);
    assert!(twice.contains("only switch in once"), "{twice}");
}

#[test]
fn a_choice_lock_ends_when_its_holder_leaves_the_field() {
    let mut kangaskhan = set("kangaskhan", 0, &["quickattack", "crunch"]);
    kangaskhan.item = Some(ItemId::new("choiceband").unwrap());
    let state = started(
        vec![kangaskhan, snorlax(), set("alakazam", 0, &["nastyplot"])],
        vec![snorlax(), snorlax()],
    );
    let first = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    let play = |state: &BattleState, p1a: SlotChoice| {
        let choices = Choices {
            p1: Some(slots(&[p1a, FIRST_MOVE])),
            p2: Some(slots(&[FIRST_MOVE, FIRST_MOVE])),
        };
        step(state, &choices, Rolls::likeliest()).unwrap().state
    };
    let quick_attack = SlotChoice::Move {
        index: 0,
        target: Some(Position::P2A),
        mega: false,
    };
    let locked = play(&state, quick_attack);
    let disabled = |state: &BattleState| {
        state
            .pokemon(first)
            .moves()
            .iter()
            .map(|slot| slot.disabled)
            .collect::<Vec<_>>()
    };
    assert_eq!(disabled(&locked), [false, true]);
    // Out and back in (the third in the lineup is Kangaskhan once it has gone out), it can
    // use either move again.
    let out = play(&locked, SlotChoice::Switch(2));
    let back = play(&out, SlotChoice::Switch(2));
    assert_eq!(back.position(first), Some(Position::P1A));
    assert_eq!(disabled(&back), [false, false]);
}
