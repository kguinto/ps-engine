//! A battle at its first turn, for the crate's unit tests that need a `Battle` to call
//! an effect's code on directly. Only built for tests.
//!
//! Both sides are doubles teams of Snorlax and Garchomp, started through the public
//! `step` as a game would, with a Milotic on each bench if a test needs one. The first
//! Pokémon of side 1 holds `item`, so a test can try an item's code without playing a
//! move.

use crate::{
    AbilityId, BattleSpec, BattleState, Choices, GameType, Gender, ItemId, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId, Slot,
    SpeciesId, StatsTable, step,
};

fn set(species: &str, item: Option<&str>) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).expect("a species"),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new("honeygather").expect("an ability"),
        item: item.map(|id| ItemId::new(id).expect("an item")),
        nature: NatureId::new("serious").expect("a nature"),
        stat_points: StatsTable {
            hp: 0,
            atk: 0,
            def: 0,
            spa: 0,
            spd: 0,
            spe: 0,
        },
        moves: vec![MoveId::new("nastyplot").expect("a move")],
    }
}

/// A battle at its first turn, where side 1's first Pokémon holds `item`.
pub(crate) fn holding(item: &str) -> BattleState {
    started(item, false)
}

/// The battle [`holding`] gives, with a Milotic off the field on each side, brought to the
/// battle, so that a Pokémon can be dragged in.
pub(crate) fn with_benches(item: &str) -> BattleState {
    started(item, true)
}

fn started(item: &str, benches: bool) -> BattleState {
    let player = |name: &str, first: PokemonSet| {
        let mut team = vec![first, set("garchomp", None)];
        if benches {
            team.push(set("milotic", None));
        }
        PlayerSpec {
            name: name.to_owned(),
            team,
        }
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").expect("a regulation"),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            player("Red", set("snorlax", Some(item))),
            player("Blue", set("snorlax", None)),
        ],
    })
    .expect("a valid battle");
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).expect("team preview");
    let lineup = if benches { vec![0, 1, 2] } else { vec![0, 1] };
    let team = || Some(SideChoice::Team(lineup.clone()));
    let teams = Choices {
        p1: team(),
        p2: team(),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .expect("the battle starts")
        .state
}

/// The battle [`holding`] gives, with p1a, p1b, p2a and p2b given the recorded speeds
/// `speeds`, in that order, and the ids of the Pokémon in those places, for tests of how
/// Pokémon tied on Speed are put in order.
pub(crate) fn at_speeds(item: &str, speeds: [i32; 4]) -> (BattleState, [PokemonId; 4]) {
    let mut state = holding(item);
    let active = state.active();
    let ids = [
        Position::new(SideId::P1, Slot::A),
        Position::new(SideId::P1, Slot::B),
        Position::new(SideId::P2, Slot::A),
        Position::new(SideId::P2, Slot::B),
    ]
    .map(|at| {
        active
            .iter()
            .find(|(position, _)| *position == at)
            .expect("both sides have two on the field")
            .1
    });
    for (id, speed) in ids.into_iter().zip(speeds) {
        state.pokemon_for_test(id).set_recorded_speed(speed);
    }
    (state, ids)
}
