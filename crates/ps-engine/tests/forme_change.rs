//! Changes of forme that last while a Pokémon is on the field: what they change, what the
//! request shows, and going back as the Pokémon leaves.
//!
//! These check the engine's own rules, with Stance Change as the example. Whether it plays
//! them as Showdown does is checked against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    Phase, PlayerSpec, PokemonId, PokemonSet, RegulationId, Request, Rolls, SideChoice, SideId,
    SlotChoice, SpeciesId, StatsTable, step,
};

fn set(species: &str, ability: &str, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new(ability).unwrap(),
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

/// A singles battle at its first turn: Aegislash and Snorlax against two Snorlax.
fn started() -> BattleState {
    let snorlax = || set("snorlax", "honeygather", &["nastyplot"]);
    let aegislash = set("aegislash", "stancechange", &["ironhead", "swordsdance"]);
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Singles,
        players: [
            PlayerSpec {
                name: "Red".to_owned(),
                team: vec![aegislash, snorlax()],
            },
            PlayerSpec {
                name: "Blue".to_owned(),
                team: vec![snorlax(), snorlax()],
            },
        ],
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

fn choices(p1: SlotChoice) -> Choices {
    let nasty_plot = SlotChoice::Move {
        index: 0,
        target: None,
        mega: false,
    };
    Choices {
        p1: Some(SideChoice::Slots(vec![p1])),
        p2: Some(SideChoice::Slots(vec![nasty_plot])),
    }
}

const AEGISLASH: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

#[test]
fn a_forme_for_while_on_the_field_changes_stats_and_goes_back_as_it_leaves() {
    let state = started();
    let shield = state.pokemon(AEGISLASH).clone();
    let iron_head = SlotChoice::Move {
        index: 0,
        target: None,
        mega: false,
    };
    let attacked = step(&state, &choices(iron_head), Rolls::likeliest()).unwrap();
    let blade = attacked.state.pokemon(AEGISLASH);
    assert_eq!(blade.species().as_str(), "aegislashblade");
    assert_eq!(blade.base_species(), shield.species());
    assert!(blade.stats().atk > shield.stats().atk);
    assert_eq!(blade.stats().hp, shield.stats().hp);
    assert_eq!(blade.ability(), shield.ability());

    // The log says `-formechange`, with an empty message and no `[from]`, as Champions'
    // `formeChange` has no source for Stance Change's call.
    let forme_lines: Vec<_> = attacked
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) if line.kind == LineKind::FormeChange => Some(&line.args),
            _ => None,
        })
        .collect();
    assert_eq!(forme_lines.len(), 1);
    assert!(matches!(
        forme_lines[0].as_slice(),
        [Arg::Pokemon(_), Arg::Species(species), Arg::Text(message)]
            if species.as_str() == "aegislashblade" && message.is_empty()
    ));

    // The request shows its details, which keep its base forme, and its stats now.
    let Phase::Awaiting(requests) = attacked.state.phase() else {
        panic!("the battle goes on");
    };
    let Request::Move { side, .. } = requests.side(SideId::P1) else {
        panic!("Red chooses a move");
    };
    assert_eq!(side.pokemon[0].species, shield.species());
    assert_eq!(side.pokemon[0].stats, *blade.stats());

    let switched = step(
        &attacked.state,
        &choices(SlotChoice::Switch(1)),
        Rolls::likeliest(),
    )
    .unwrap();
    let back = switched.state.pokemon(AEGISLASH);
    assert_eq!(back.species(), shield.species());
    assert_eq!(back.base_species(), shield.species());
    assert_eq!(back.stats(), shield.stats());
    assert_eq!(back.types(), shield.types());
}
