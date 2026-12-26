//! Mega Evolution: when it happens, what it changes, and the choices of it that are
//! refused.
//!
//! These check the engine's own rules. Whether it plays them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, ActiveOptions, Arg, BattleSpec, BattleState, Choices, Gender, ItemId, LineKind,
    LogEntry, MoveId, NatureId, Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId,
    Request, Rest, RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable,
    StepError, TypeName, step,
};

fn set(species: &str, item: Option<&str>) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new("honeygather").unwrap(),
        item: item.map(|id| ItemId::new(id).unwrap()),
        nature: NatureId::new("serious").unwrap(),
        stat_points: StatsTable {
            hp: 0,
            atk: 0,
            def: 0,
            spa: 0,
            spd: 0,
            spe: 0,
        },
        moves: vec![MoveId::new("nastyplot").unwrap()],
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
        game_type: ps_engine::GameType::Doubles,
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

/// Nasty Plot from both, each Mega Evolving or not.
fn nasty_plot(mega: [bool; 2]) -> SideChoice {
    SideChoice::Slots(
        mega.iter()
            .map(|&mega| SlotChoice::Move {
                index: 0,
                target: None,
                mega,
            })
            .collect(),
    )
}

fn active(state: &BattleState, side: SideId) -> Vec<ActiveOptions> {
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("expected a request");
    };
    let Request::Move { active, .. } = requests.side(side).clone() else {
        panic!("expected a move request");
    };
    active
}

fn kinds(log: &[LogEntry]) -> Vec<LineKind> {
    log.iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line.kind),
            LogEntry::Split { .. } => None,
        })
        .collect()
}

const ABOMASNOW: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

#[test]
fn a_mega_evolution_comes_before_every_move_and_changes_the_pokemon() {
    let state = started(
        [
            set("abomasnow", Some("abomasite")),
            set("aggron", Some("aggronite")),
        ],
        [set("snorlax", None), set("snorlax", None)],
    );
    let offered: Vec<bool> = active(&state, SideId::P1)
        .iter()
        .map(|options| options.can_mega)
        .collect();
    assert_eq!(offered, [true, true]);
    assert!(active(&state, SideId::P2).iter().all(|o| !o.can_mega));

    let choices = Choices {
        p1: Some(nasty_plot([true, false])),
        p2: Some(nasty_plot([false, false])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    // Abomasnow is the slowest, but Mega Evolves first; its new Snow Warning starts.
    assert_eq!(
        kinds(&turn.log)[..5],
        [
            LineKind::Spacer,
            LineKind::DetailsChange,
            LineKind::Mega,
            LineKind::Weather,
            LineKind::Move
        ]
    );
    let LogEntry::Line(mega) = &turn.log[2] else {
        panic!("expected a line");
    };
    assert_eq!(
        mega.args[1..],
        [
            Arg::Species(SpeciesId::new("abomasnow").unwrap()),
            Arg::Effect(ps_engine::Effect::Item(ItemId::new("abomasite").unwrap())),
        ]
    );

    let pokemon = turn.state.pokemon(ABOMASNOW);
    assert_eq!(pokemon.species(), SpeciesId::new("abomasnowmega").unwrap());
    assert_eq!(*pokemon.types(), [TypeName::Grass, TypeName::Ice]);
    assert_eq!(pokemon.ability(), AbilityId::new("snowwarning").unwrap());
    assert_eq!(pokemon.base_ability(), pokemon.ability());
    // Base 132 Attack and 30 Speed, from 92 and 60; HP is the same.
    assert_eq!(pokemon.stats().atk, 152);
    assert_eq!(pokemon.stats().spe, 50);
    assert_eq!(pokemon.stats().hp, 165);
    assert!(
        turn.state
            .field()
            .weather_is(ps_engine::conditions::Weather::Snowscape)
    );
    // The leads' abilities and items took 0 to 5, and the new ability's state the next
    // number. Showdown doesn't number weather.
    assert_eq!(pokemon.ability_order().number(), 6);
    assert_eq!(turn.state.field().weather().unwrap().order().number(), 0);
    // Only one on a side can, ever.
    assert!(active(&turn.state, SideId::P1).iter().all(|o| !o.can_mega));
    assert_eq!(
        turn.state
            .pokemon(PokemonId {
                side: SideId::P1,
                index: 1
            })
            .can_mega_evolve(),
        None
    );
}

#[test]
fn mega_evolutions_go_fastest_first_and_ties_are_rolled() {
    let state = started(
        [set("abomasnow", Some("abomasite")), set("snorlax", None)],
        [set("abomasnow", Some("abomasite")), set("snorlax", None)],
    );
    let choices = Choices {
        p1: Some(nasty_plot([true, false])),
        p2: Some(nasty_plot([true, false])),
    };
    let chosen = BTreeMap::from([(
        "t1:start:mega-order".parse().unwrap(),
        RollValue::Order(vec![Position::P2A, Position::P1A]),
    )]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let turn = step(&state, &choices, rolls).unwrap();
    assert!(turn.unused.is_empty());
    let megas: Vec<Position> = turn
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) if line.kind == LineKind::Mega => match &line.args[0] {
                Arg::Pokemon(pokemon) => pokemon.position,
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(megas, [Position::P2A, Position::P1A]);
    // The first move is ordered after the last Mega Evolution.
    let names: Vec<String> = turn.rolls.iter().map(|r| r.id.to_string()).collect();
    assert_eq!(
        names[..2],
        ["t1:start:mega-order", "t1:after-p1a:move-order"]
    );
}

#[test]
fn mega_evolution_that_cant_happen_is_refused_or_unported() {
    let state = started(
        [
            set("abomasnow", Some("abomasite")),
            set("excadrill", Some("excadrite")),
        ],
        [set("snorlax", None), set("snorlax", None)],
    );
    let try_p1 = |mega| {
        let choices = Choices {
            p1: Some(nasty_plot(mega)),
            p2: Some(nasty_plot([false, false])),
        };
        step(&state, &choices, Rolls::likeliest()).map_err(|stopped| stopped.error)
    };
    assert!(matches!(
        try_p1([true, true]),
        Err(StepError::InvalidChoice(_))
    ));
    // Mega Excadrill's Piercing Drill isn't ported.
    let Err(StepError::Unported(what)) = try_p1([false, true]) else {
        panic!("expected it to be unported");
    };
    assert_eq!(what, "ability: Piercing Drill");

    let choices = Choices {
        p1: Some(nasty_plot([false, false])),
        p2: Some(nasty_plot([true, false])),
    };
    assert!(matches!(
        step(&state, &choices, Rolls::likeliest()).map_err(|stopped| stopped.error),
        Err(StepError::InvalidChoice(_))
    ));

    // Once one has, it can't again, nor can the other.
    let choices = Choices {
        p1: Some(nasty_plot([true, false])),
        p2: Some(nasty_plot([false, false])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    for mega in [[true, false], [false, true]] {
        let choices = Choices {
            p1: Some(nasty_plot(mega)),
            p2: Some(nasty_plot([false, false])),
        };
        assert!(matches!(
            step(&turn.state, &choices, Rolls::likeliest()).map_err(|stopped| stopped.error),
            Err(StepError::InvalidChoice(_))
        ));
    }
}
