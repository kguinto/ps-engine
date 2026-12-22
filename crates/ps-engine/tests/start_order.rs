//! The numbers Showdown gives effects' states as they're made (`effectOrder`), which the
//! engine copies: when each Pokémon's ability and item states are numbered, which
//! conditions take a number, and that volatile conditions count though they aren't kept
//! with their numbers yet.
//!
//! Nothing the engine plays reads the numbers yet, so recordings of Showdown don't check
//! them; these check the rules in `numbering.rs` and `conditions/lifecycle.rs`.

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, GameType, Gender, ItemId, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, PseudoWeather, RegulationId, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, Tailwind, step,
};

fn set(species: &str, spe: u16, item: Option<&str>, moves: &[&str]) -> PokemonSet {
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
            spe,
        },
        moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
    }
}

/// A battle at its first turn, each side bringing its whole team, the first two leading.
fn started(p1: Vec<PokemonSet>, p2: Vec<PokemonSet>) -> BattleState {
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let (p1_size, p2_size) = (p1.len(), p2.len());
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [player("Red", p1), player("Blue", p2)],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = |size: usize| Some(SideChoice::Team((0..).take(size).collect()));
    let teams = Choices {
        p1: team(p1_size),
        p2: team(p2_size),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn pokemon(side: SideId, index: u8) -> PokemonId {
    PokemonId { side, index }
}

const fn first_move(target: Option<Position>) -> SlotChoice {
    SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    }
}

#[test]
fn leads_number_their_ability_then_any_item_side_by_side() {
    let state = started(
        vec![
            set("snorlax", 0, Some("choicescarf"), &["nastyplot"]),
            set("garchomp", 0, None, &["nastyplot"]),
        ],
        vec![
            set("kangaskhan", 0, None, &["nastyplot"]),
            set("metagross", 0, Some("choicescarf"), &["nastyplot"]),
        ],
    );
    let orders = |side, index| {
        let pokemon = state.pokemon(pokemon(side, index));
        (
            pokemon.ability_order().number(),
            pokemon.item_order().number(),
        )
    };
    // Showdown's first number is 0, and an empty item takes none.
    assert_eq!(orders(SideId::P1, 0), (0, 1));
    assert_eq!(orders(SideId::P1, 1), (2, 0));
    assert_eq!(orders(SideId::P2, 0), (3, 0));
    assert_eq!(orders(SideId::P2, 1), (4, 5));
}

#[test]
fn volatile_and_side_conditions_take_numbers_and_the_field_doesnt() {
    // Snorlax helps Garchomp, then Garchomp sets Tailwind; Kangaskhan sets Trick Room.
    let state = started(
        vec![
            set("snorlax", 0, None, &["helpinghand"]),
            set("garchomp", 0, None, &["tailwind"]),
        ],
        vec![
            set("kangaskhan", 0, None, &["trickroom"]),
            set("metagross", 0, None, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            first_move(Some(Position::P1B)),
            first_move(None),
        ])),
        p2: Some(SideChoice::Slots(vec![first_move(None), first_move(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    // The leads took 0 to 3 and Helping Hand's state 4, so Tailwind's is 5.
    let tailwind = turn
        .state
        .side(SideId::P1)
        .conditions()
        .entry::<Tailwind>()
        .unwrap();
    assert_eq!(tailwind.order().number(), 5);
    let room = turn
        .state
        .field()
        .pseudo_weather()
        .find("trickroom")
        .unwrap();
    assert_eq!(room.order().number(), 0);
    assert!(turn.state.field().has(PseudoWeather::TrickRoom));
}

#[test]
fn a_pokemon_coming_in_numbers_its_states_anew_and_one_leaving_keeps_its_own() {
    let state = started(
        vec![
            set("snorlax", 0, None, &["nastyplot"]),
            set("garchomp", 0, None, &["nastyplot"]),
            set("metagross", 0, Some("choicescarf"), &["nastyplot"]),
        ],
        vec![
            set("kangaskhan", 0, None, &["nastyplot"]),
            set("metagross", 0, None, &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            SlotChoice::Switch(2),
            first_move(None),
        ])),
        p2: Some(SideChoice::Slots(vec![first_move(None), first_move(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let coming = turn.state.pokemon(pokemon(SideId::P1, 2));
    assert_eq!(coming.ability_order().number(), 4);
    assert_eq!(coming.item_order().number(), 5);
    let left = turn.state.pokemon(pokemon(SideId::P1, 0));
    assert_eq!(left.ability_order().number(), 0);
}
