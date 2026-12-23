//! Being trapped by a foe's Shadow Tag: who it traps, what the request says of it, and
//! how a switch is refused.
//!
//! These check the engine's own rules. Whether it traps as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, ActiveOptions, BattleSpec, BattleState, Choices, Gender, MoveId, NatureId, Phase,
    PlayerSpec, PokemonSet, RegulationId, Request, Rolls, SideChoice, SlotChoice, SpeciesId,
    StatsTable, StepError, step,
};

fn set(species: &str, ability: &str) -> PokemonSet {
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
        moves: vec![MoveId::new("nastyplot").unwrap()],
    }
}

fn snorlax() -> PokemonSet {
    set("snorlax", "honeygather")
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

/// What player 1's Pokémon on the field are told, from the left.
fn p1_active(state: &BattleState) -> Vec<ActiveOptions> {
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("expected a request");
    };
    let Request::Move { active, .. } = requests.p1 else {
        panic!("expected a move request");
    };
    active
}

const NASTY_PLOT: SlotChoice = SlotChoice::Move {
    index: 0,
    target: None,
    mega: false,
};

fn p1_chooses(p1: &[SlotChoice]) -> Choices {
    Choices {
        p1: Some(SideChoice::Slots(p1.to_vec())),
        p2: Some(SideChoice::Slots(vec![NASTY_PLOT, NASTY_PLOT])),
    }
}

/// Whether the request says a Pokémon is trapped, and whether it might be.
fn told(options: &ActiveOptions) -> (bool, bool) {
    (options.trapped, options.maybe_trapped)
}

#[test]
fn shadow_tag_traps_foes_and_the_last_is_told_only_that_it_might_be() {
    let state = started(
        vec![snorlax(), snorlax(), snorlax()],
        vec![set("gengar", "shadowtag"), snorlax()],
    );
    let active = p1_active(&state);
    assert_eq!(told(&active[0]), (true, false));
    assert_eq!(told(&active[1]), (false, true));

    // p1b's switch shows it's trapped, so the request changes.
    let StepError::UnavailableChoice(refused) = step(
        &state,
        &p1_chooses(&[NASTY_PLOT, SlotChoice::Switch(2)]),
        Rolls::likeliest(),
    )
    .unwrap_err()
    .error
    else {
        panic!("expected it to be unavailable");
    };
    let active = p1_active(&refused.state);
    assert_eq!(told(&active[1]), (true, false));

    // p1a was told already, and p1b now has been, so trying either again is invalid.
    for choice in [
        [SlotChoice::Switch(2), NASTY_PLOT],
        [NASTY_PLOT, SlotChoice::Switch(2)],
    ] {
        let again = step(&refused.state, &p1_chooses(&choice), Rolls::likeliest())
            .map_err(|stopped| stopped.error);
        assert!(matches!(again, Err(StepError::InvalidChoice(_))));
    }

    // It can still use a move.
    step(
        &refused.state,
        &p1_chooses(&[NASTY_PLOT, NASTY_PLOT]),
        Rolls::likeliest(),
    )
    .unwrap();
}

#[test]
fn ghost_types_and_shadow_tag_holders_arent_trapped() {
    let state = started(
        vec![
            set("gengar", "cursedbody"),
            set("snorlax", "shadowtag"),
            snorlax(),
        ],
        vec![set("gengar", "shadowtag"), snorlax()],
    );
    for options in p1_active(&state) {
        assert_eq!(told(&options), (false, false));
    }
    step(
        &state,
        &p1_chooses(&[SlotChoice::Switch(2), NASTY_PLOT]),
        Rolls::likeliest(),
    )
    .unwrap();
}

#[test]
fn nothing_is_said_of_being_trapped_with_no_one_to_switch_to() {
    let state = started(
        vec![snorlax(), snorlax()],
        vec![set("gengar", "shadowtag"), snorlax()],
    );
    for options in p1_active(&state) {
        assert_eq!(told(&options), (false, false));
    }
}
