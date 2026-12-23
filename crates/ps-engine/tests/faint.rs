//! Fainting: replacing Pokémon that fainted at the end of the turn, the choices that are
//! refused then, and the end of the battle.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, BattleResult, BattleSpec, BattleState, Choices, Gender, ItemId, MoveId, NatureId,
    Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Request, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, StepError, step,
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
        patch: None,
        game_type: ps_engine::GameType::Doubles,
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

fn slots(slots: &[SlotChoice]) -> SideChoice {
    SideChoice::Slots(slots.to_vec())
}

/// Red's lead uses Memento on Blue's lead, and faints.
fn after_memento(red: Vec<PokemonSet>) -> BattleState {
    let state = started(red, vec![set("snorlax", &["nastyplot"]); 2]);
    let choices = Choices {
        p1: Some(slots(&[aimed(Some(Position::P2A)), aimed(None)])),
        p2: Some(slots(&[aimed(None), aimed(None)])),
    };
    step(&state, &choices, Rolls::likeliest()).unwrap().state
}

#[test]
fn a_fainted_pokemon_is_replaced_at_the_end_of_the_turn() {
    let state = after_memento(vec![
        set("snorlax", &["memento"]),
        set("snorlax", &["nastyplot"]),
        set("alakazam", &["nastyplot"]),
    ]);
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("the battle goes on");
    };
    assert!(matches!(&requests.p1, Request::Switch { slots, .. } if slots == &[true, false]));
    assert!(matches!(requests.p2, Request::Wait { .. }));

    let refused = |p1, p2| match step(&state, &Choices { p1, p2 }, Rolls::likeliest())
        .map_err(|stopped| stopped.error)
    {
        Err(StepError::InvalidChoice(why)) => why,
        other => panic!("expected it to be refused, got {other:?}"),
    };
    // Red has someone to bring in, so it can't pass; Blue has nothing to choose.
    refused(Some(slots(&[SlotChoice::Pass])), None);
    refused(Some(slots(&[aimed(None)])), None);
    refused(
        Some(slots(&[SlotChoice::Switch(2)])),
        Some(slots(&[aimed(None)])),
    );

    let turn = state.turn();
    for choice in [SlotChoice::Switch(2), SlotChoice::Default] {
        let next = step(
            &state,
            &Choices {
                p1: Some(slots(&[choice])),
                p2: None,
            },
            Rolls::likeliest(),
        )
        .unwrap();
        assert_eq!(next.state.turn(), turn + 1);
        assert_eq!(next.state.side(ps_engine::SideId::P1).lineup(), [2, 1, 0]);
    }
}

#[test]
fn without_anyone_to_bring_in_the_slot_stays_empty() {
    let state = after_memento(vec![
        set("snorlax", &["memento"]),
        set("snorlax", &["nastyplot", "memento"]),
    ]);
    assert!(matches!(state.phase(), Phase::Awaiting(_)));
    let memento = SlotChoice::Move {
        index: 1,
        target: Some(Position::P2A),
        mega: false,
    };
    // The fainted Pokémon's slot can be passed or left out.
    for p1 in [
        Some(slots(&[memento])),
        Some(slots(&[SlotChoice::Pass, memento])),
    ] {
        let choices = Choices {
            p1,
            p2: Some(slots(&[aimed(None), aimed(None)])),
        };
        let end = step(&state, &choices, Rolls::likeliest()).unwrap();
        // Red's last Pokémon used Memento, so Blue wins.
        assert_eq!(
            end.state.phase(),
            Phase::Ended(BattleResult::Win(ps_engine::SideId::P2))
        );
        let refused =
            step(&end.state, &Choices::none(), Rolls::likeliest()).map_err(|stopped| stopped.error);
        assert!(matches!(refused, Err(StepError::InvalidChoice(_))));
    }
}

/// Red's Garchomp knocks out Blue's Pikachu with Dragon Claw, and the turn ends.
fn pikachu_knocked_out(pikachu: PokemonSet, red_partner: PokemonSet) -> BattleState {
    let state = started(
        vec![set("garchomp", &["dragonclaw"]), red_partner],
        vec![pikachu, set("snorlax", &["nastyplot"])],
    );
    let choices = Choices {
        p1: Some(slots(&[aimed(Some(Position::P2A)), aimed(None)])),
        p2: Some(slots(&[aimed(None), aimed(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let pikachu = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    assert_eq!(turn.state.pokemon(pikachu).hp(), 0);
    turn.state
}

#[test]
fn a_pokemon_knocked_out_doesnt_eat_its_sitrus_berry() {
    let mut pikachu = set("pikachu", &["nastyplot"]);
    pikachu.item = Some(ItemId::new("sitrusberry").unwrap());
    let state = pikachu_knocked_out(pikachu, set("snorlax", &["nastyplot"]));
    assert_eq!(state.turn(), 2);
}

#[test]
fn grassy_terrain_doesnt_heal_a_pokemon_knocked_out() {
    let mut rillaboom = set("rillaboom", &["nastyplot"]);
    rillaboom.ability = AbilityId::new("grassysurge").unwrap();
    let state = pikachu_knocked_out(set("pikachu", &["nastyplot"]), rillaboom);
    assert_eq!(state.turn(), 2);
}
