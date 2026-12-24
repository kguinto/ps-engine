//! Imprison: the moves it blocks, what the request says of them, and a blocked move
//! chosen before it was used.
//!
//! These check the engine's own rules. Whether it blocks moves as Showdown does is
//! checked against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, ActiveOptions, Arg, BattleSpec, BattleState, Choices, Effect, Gender, ItemId,
    LineKind, LogEntry, MoveId, NatureId, Phase, PlayerSpec, PokemonId, PokemonSet, RegulationId,
    Request, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, step,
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

/// A battle at its first turn: two Snorlax that know Nasty Plot and Swords Dance, and a
/// faster Gengar that knows Imprison and Nasty Plot with a Snorlax.
fn started() -> BattleState {
    with_team(snorlax_set(), snorlax_set())
}

fn snorlax_set() -> PokemonSet {
    set("snorlax", &["nastyplot", "swordsdance"])
}

/// The same, with another Pokémon in p1a.
fn with_p1a(p1a: PokemonSet) -> BattleState {
    with_team(p1a, snorlax_set())
}

/// The same, with another Pokémon in p2b.
fn with_p2b(p2b: PokemonSet) -> BattleState {
    with_team(snorlax_set(), p2b)
}

fn with_team(p1a: PokemonSet, p2b: PokemonSet) -> BattleState {
    let mut gengar = set("gengar", &["imprison", "nastyplot"]);
    gengar.ability = AbilityId::new("cursedbody").unwrap();
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [
            player("Red", vec![p1a, snorlax_set()]),
            player("Blue", vec![gengar, p2b]),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = || Some(SideChoice::Team(vec![0, 1]));
    let teams = Choices {
        p1: team(),
        p2: team(),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn chosen(index: u8) -> SlotChoice {
    SlotChoice::Move {
        index,
        target: None,
        mega: false,
    }
}

/// Everyone uses their first move: Imprison for p2a, Nasty Plot for the rest.
fn imprison_turn() -> Choices {
    let first_moves = || Some(SideChoice::Slots(vec![chosen(0), chosen(0)]));
    Choices {
        p1: first_moves(),
        p2: first_moves(),
    }
}

fn p1_active(state: &BattleState) -> Vec<ActiveOptions> {
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("expected a request");
    };
    let Request::Move { active, .. } = requests.p1 else {
        panic!("expected a move request");
    };
    active
}

fn lines(log: &[LogEntry]) -> Vec<(LineKind, Vec<Arg>)> {
    log.iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some((line.kind, line.args.clone())),
            LogEntry::Split { .. } => None,
        })
        .collect()
}

fn snorlax(index: u8) -> PokemonId {
    PokemonId {
        side: SideId::P1,
        index,
    }
}

#[test]
fn a_move_chosen_before_imprison_is_stopped_without_taking_pp() {
    let turn = step(&started(), &imprison_turn(), Rolls::likeliest()).unwrap();
    let nasty_plot = Effect::Move(MoveId::new("nastyplot").unwrap());
    let imprison = Effect::Move(MoveId::new("imprison").unwrap());
    let stopped: Vec<_> = lines(&turn.log)
        .into_iter()
        .filter(|(kind, _)| *kind == LineKind::Cant)
        .collect();
    assert_eq!(stopped.len(), 2);
    for (_, args) in stopped {
        assert_eq!(args[1..], [Arg::Effect(imprison), Arg::Effect(nasty_plot)]);
    }
    for index in [0, 1] {
        let slot = turn.state.pokemon(snorlax(index)).moves()[0];
        assert_eq!(slot.pp, slot.max_pp);
    }
    // p2b's Nasty Plot isn't blocked: Imprison is on its ally.
    assert!(
        lines(&turn.log)
            .iter()
            .any(|(kind, args)| *kind == LineKind::Move && args[1] == Arg::Effect(nasty_plot))
    );
}

#[test]
fn imprison_disables_the_moves_its_user_knows_out_of_sight_of_the_last() {
    let state = step(&started(), &imprison_turn(), Rolls::likeliest())
        .unwrap()
        .state;
    let active = p1_active(&state);
    // p1a has its ally, so it's told.
    assert!(active[0].moves[0].disabled && !active[0].maybe_disabled);
    assert!(!active[0].moves[1].disabled);
    // p1b is the last, so it's told only that a move might be disabled.
    assert!(!active[1].moves[0].disabled);
    assert!(active[1].maybe_disabled && active[1].maybe_locked);
    for index in [0, 1] {
        let slot = state.pokemon(snorlax(index)).moves()[0];
        assert!(slot.disabled && slot.hidden);
    }

    // Using Imprison again fails.
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![chosen(1), chosen(1)])),
        ..imprison_turn()
    };
    let again = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert!(
        lines(&again.log)
            .iter()
            .any(|(kind, _)| *kind == LineKind::Fail)
    );
}

#[test]
fn a_move_disabled_for_another_reason_too_is_shown_disabled() {
    // p1a's Choice Scarf locks it into Swords Dance, used as Imprison starts.
    let mut scarfed = snorlax_set();
    scarfed.item = Some(ItemId::new("choicescarf").unwrap());
    let state = with_p1a(scarfed);
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![chosen(1), chosen(0)])),
        ..imprison_turn()
    };
    let state = step(&state, &choices, Rolls::likeliest()).unwrap().state;
    let nasty_plot = state.pokemon(snorlax(0)).moves()[0];
    assert!(nasty_plot.disabled && !nasty_plot.hidden);
    // p1b's is disabled by Imprison alone.
    let nasty_plot = state.pokemon(snorlax(1)).moves()[0];
    assert!(nasty_plot.disabled && nasty_plot.hidden);
}

#[test]
fn with_two_foes_imprison_blocks_what_either_knows() {
    let state = with_p2b(set("gengar", &["imprison", "swordsdance"]));
    let turn = step(&state, &imprison_turn(), Rolls::likeliest()).unwrap();
    // Each Snorlax's Nasty Plot, chosen before, is stopped once, by one line.
    let stopped = lines(&turn.log)
        .into_iter()
        .filter(|(kind, _)| *kind == LineKind::Cant)
        .count();
    assert_eq!(stopped, 2);
    // Then the first Gengar's Nasty Plot and the second's Swords Dance are both disabled.
    for index in [0, 1] {
        let moves = turn.state.pokemon(snorlax(index)).moves();
        assert!(moves[0].disabled && moves[1].disabled);
    }
}
