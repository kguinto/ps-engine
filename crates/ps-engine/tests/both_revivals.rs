//! Revival Blessing asked of both sides in one request, after a player who passed on
//! it is asked again with the foe's own.
//!
//! Red's fast Pawmot uses Revival Blessing first with no one on the bench, so Red passes,
//! and is asked again after each action, until Blue's slower Pawmot uses its own. The
//! supported cases are checked against recordings of Showdown, in `parity/`; these tests
//! check what the recordings can't, or what the engine still refuses:
//!
//! - `both_players_passing_are_asked_again_together`: both pass, and the request that asks
//!   both again survives saving and loading the state as JSON, then both revive.
//! - `two_revived_where_they_fainted_at_once_switch_back_in_after_the_turn`: both revive a
//!   Pokémon that fainted in its slot, and both switch back in after the end of the turn.
//! - `passing_again_while_the_foe_revives_where_it_fainted`: Red is asked again while
//!   Blue's revived Glimmora waits in its slot, in a request that survives saving and
//!   loading. Passing once more, with Red's Snorlax still to move, plays that move while
//!   Glimmora waits, and asks Red again, in a request that survives saving and loading
//!   too, and passing then brings Glimmora back in after the end of the turn; reviving
//!   instead brings Glimmora back in ahead of Snorlax's move.
//! - `roar_forces_out_the_foe_waiting_in_its_slot`: passing once more with Red's
//!   Arcanine's Roar aimed at Blue's waiting Glimmora drags Blue's Snorlax in to the slot,
//!   leaving Glimmora on the bench, and Red is asked again in a request that survives
//!   saving and loading.
//! - `reviving_together_with_the_partner_through_copycat_is_not_supported`: Red asked
//!   again together with its own other Pokémon, which copied Revival Blessing with
//!   Copycat. Refused with a named `Unported` error only after the move, so Copycat and
//!   Revival Blessing are logged first, but before anyone else moves or is asked
//!   anything.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, Gender, Line, LineKind, LogEntry,
    MoveId, NatureId, Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Request,
    Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepError, step,
};

fn set(species: &str, moves: &[&str], spe: u16) -> PokemonSet {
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

fn player(name: &str, team: Vec<PokemonSet>) -> PlayerSpec {
    PlayerSpec {
        name: name.to_owned(),
        team,
    }
}

fn slots(slots: &[SlotChoice]) -> SideChoice {
    SideChoice::Slots(slots.to_vec())
}

fn using(index: u8, target: Option<Position>) -> SlotChoice {
    SlotChoice::Move {
        index,
        target,
        mega: false,
    }
}

/// Plays a step that has to succeed.
fn play(state: &BattleState, p1: Option<SideChoice>, p2: Option<SideChoice>) -> BattleState {
    step(state, &Choices { p1, p2 }, Rolls::likeliest())
        .unwrap()
        .state
}

/// The state once both sides are asked whom to revive. Each side brings its whole team
/// of three in order, with Pawmot on the left. On the first turn Red's Glimmora uses
/// Memento and faints, and is replaced by Red's third, as is Blue's if
/// `blue_faints_first` says so. On the second, Red's Pawmot, the fastest, uses Revival
/// Blessing and Red passes, as it does each time it's asked again, until Blue's Pawmot,
/// the slowest but for a Snorlax, uses Revival Blessing.
fn both_asked(red_third: (PokemonSet, SlotChoice), blue_faints_first: bool) -> BattleState {
    let (red_third, red_third_acts) = red_third;
    let pawmot = |spe| set("pawmot", &["revivalblessing", "nastyplot"], spe);
    let glimmora = set("glimmora", &["memento", "nastyplot"], 32);
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        game_type: ps_engine::GameType::Doubles,
        patch: None,
        players: [
            player("Red", vec![pawmot(32), glimmora.clone(), red_third]),
            player(
                "Blue",
                vec![pawmot(0), glimmora, set("snorlax", &["nastyplot"], 0)],
            ),
        ],
    })
    .unwrap();
    let preview = play(&state, None, None);
    let team = Some(SideChoice::Team(vec![0, 1, 2]));
    let mut state = play(&preview, team.clone(), team);
    let blue_glimmora = if blue_faints_first {
        using(0, Some(Position::P1A))
    } else {
        using(1, None)
    };
    state = play(
        &state,
        Some(slots(&[using(1, None), using(0, Some(Position::P2A))])),
        Some(slots(&[using(1, None), blue_glimmora])),
    );
    let replacement = Some(slots(&[SlotChoice::Switch(2)]));
    state = play(
        &state,
        replacement.clone(),
        blue_faints_first.then_some(replacement).flatten(),
    );
    // Blue's Glimmora, if it's still there, uses Memento on Red's Pawmot.
    let blue_right = if blue_faints_first {
        using(0, None)
    } else {
        using(0, Some(Position::P1A))
    };
    state = play(
        &state,
        Some(slots(&[using(0, None), red_third_acts])),
        Some(slots(&[using(0, None), blue_right])),
    );
    loop {
        let Phase::Awaiting(requests) = state.phase() else {
            panic!("the battle goes on");
        };
        match (&requests.p1, &requests.p2) {
            (Request::Switch { .. }, Request::Switch { .. }) => return state,
            (Request::Switch { .. }, Request::Wait { .. }) => {
                state = play(&state, Some(slots(&[SlotChoice::Pass])), None);
            }
            other => panic!("Red is asked whom to revive: {other:?}"),
        }
    }
}

/// Red's third: a Snorlax, slower than Blue's Pawmot, which doesn't act before the
/// request.
fn snorlax() -> (PokemonSet, SlotChoice) {
    (set("snorlax", &["nastyplot"], 0), using(0, None))
}

#[test]
fn both_players_passing_are_asked_again_together() {
    // Blue's Glimmora fainted on the first turn, so Blue has no one to bring in either,
    // and can pass. Red's Snorlax, the slowest, moves next, after which both are asked
    // again, in one request that survives saving and loading.
    let state = both_asked(snorlax(), true);
    let state = play(
        &state,
        Some(slots(&[SlotChoice::Pass])),
        Some(slots(&[SlotChoice::Pass])),
    );
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("the battle goes on");
    };
    assert!(
        matches!(
            (&requests.p1, &requests.p2),
            (Request::Switch { .. }, Request::Switch { .. })
        ),
        "both are asked whom to revive: {requests:?}"
    );
    let saved = serde_json::to_string(&state).unwrap();
    let loaded: BattleState = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, state);
    // Both revive their Glimmora, Red's faster Pawmot first, and the turn ends.
    let next = play(
        &loaded,
        Some(slots(&[SlotChoice::Switch(2)])),
        Some(slots(&[SlotChoice::Switch(2)])),
    );
    assert!(
        matches!(next.phase(), Phase::Awaiting(requests) if matches!(requests.p1, Request::Move { .. })),
        "the next turn starts: {:?}",
        next.phase()
    );
}

#[test]
fn two_revived_where_they_fainted_at_once_switch_back_in_after_the_turn() {
    // Red's Whimsicott, faster than Blue's Pawmot, and Blue's Glimmora use Memento on the
    // second turn, and faint in their slots before the request. Each is second in its
    // side's lineup, Whimsicott since it took the place of the Glimmora it replaced.
    let whimsicott = set("whimsicott", &["memento"], 0);
    let state = both_asked((whimsicott, using(0, Some(Position::P2A))), false);
    let next = step(
        &state,
        &Choices {
            p1: Some(slots(&[SlotChoice::Switch(1)])),
            p2: Some(slots(&[SlotChoice::Switch(1)])),
        },
        Rolls::likeliest(),
    )
    .unwrap();
    // With no move left, both switch back in after the end of the turn, in the order of
    // the revivals, the faster user's first.
    let switched: Vec<&str> = next
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Split { secret, .. } if secret.kind == LineKind::Switch => {
                match secret.args.first() {
                    Some(Arg::Pokemon(pokemon)) => Some(pokemon.species.as_str()),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    assert_eq!(switched, ["whimsicott", "glimmora"]);
    assert!(
        matches!(next.state.phase(), Phase::Awaiting(requests) if matches!(requests.p1, Request::Move { .. })),
        "the next turn starts: {:?}",
        next.state.phase()
    );
}

#[test]
fn passing_again_while_the_foe_revives_where_it_fainted() {
    // Blue's Glimmora uses Memento on the second turn, and faints in its slot before the
    // request. Red passes again while Blue revives it, so Red is asked again, alone,
    // while Blue's Glimmora waits in its slot, off the field, a request that survives
    // saving and loading.
    let state = both_asked(snorlax(), false);
    let state = play(
        &state,
        Some(slots(&[SlotChoice::Pass])),
        Some(slots(&[SlotChoice::Switch(1)])),
    );
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("the battle goes on");
    };
    assert!(
        matches!(
            (&requests.p1, &requests.p2),
            (Request::Switch { .. }, Request::Wait { .. })
        ),
        "Red is asked again whom to revive: {requests:?}"
    );
    assert_eq!(
        state.at(Position::P2B),
        None,
        "Blue's Glimmora is off the field"
    );
    let saved = serde_json::to_string(&state).unwrap();
    let loaded: BattleState = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, state);
    // Passing once more plays Red's Snorlax's move while Glimmora waits, and Red is
    // asked again after it, with Glimmora still off the field, in a request that also
    // survives saving and loading. Passing then ends the turn, and only then does
    // Glimmora switch back in.
    let after_move = play(&loaded, Some(slots(&[SlotChoice::Pass])), None);
    let Phase::Awaiting(requests) = after_move.phase() else {
        panic!("the battle goes on");
    };
    assert!(
        matches!(
            (&requests.p1, &requests.p2),
            (Request::Switch { .. }, Request::Wait { .. })
        ),
        "Red is asked again after Snorlax's move: {requests:?}"
    );
    assert_eq!(after_move.at(Position::P2B), None, "Glimmora still waits");
    let saved = serde_json::to_string(&after_move).unwrap();
    let reloaded: BattleState = serde_json::from_str(&saved).unwrap();
    assert_eq!(reloaded, after_move);
    let ended = step(
        &reloaded,
        &Choices {
            p1: Some(slots(&[SlotChoice::Pass])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let logged = moves_logged(&ended.log);
    assert!(
        !logged.contains(&Some("nastyplot")),
        "Snorlax has moved already: {:?}",
        ended.log
    );
    assert!(
        ended.state.at(Position::P2B).is_some(),
        "Glimmora is back in after the turn"
    );
    assert!(
        matches!(ended.state.phase(), Phase::Awaiting(requests) if matches!(requests.p1, Request::Move { .. })),
        "the next turn starts: {:?}",
        ended.state.phase()
    );
    // Reviving Red's own Glimmora, which fainted on the first turn, off the field:
    // Blue's Glimmora switches back in ahead of Red's Snorlax's move, and the turn ends.
    let next = step(
        &loaded,
        &Choices {
            p1: Some(slots(&[SlotChoice::Switch(2)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    // Both counted in the log without its spacers, as `moves_logged` counts.
    let switch_back = next
        .log
        .iter()
        .filter(|entry| !matches!(entry, LogEntry::Line(line) if line.kind == LineKind::Spacer))
        .position(|entry| {
            matches!(entry, LogEntry::Split { secret, .. } if secret.kind == LineKind::Switch)
        })
        .expect("Blue's Glimmora switches back in");
    let snorlax_moves = moves_logged(&next.log)
        .iter()
        .position(|id| *id == Some("nastyplot"))
        .expect("Red's Snorlax moves");
    assert!(
        switch_back < snorlax_moves,
        "the switch back in comes first: {:?}",
        next.log
    );
    assert!(
        next.state.at(Position::P2B).is_some(),
        "Glimmora is back in"
    );
    assert!(
        matches!(next.state.phase(), Phase::Awaiting(requests) if matches!(requests.p1, Request::Move { .. })),
        "the next turn starts: {:?}",
        next.state.phase()
    );
}

#[test]
fn roar_forces_out_the_foe_waiting_in_its_slot() {
    // Red's Arcanine aims Roar at Blue's Glimmora, which faints in its slot before the
    // request. Blue revives it while Red passes, and Red passes once more, so Roar goes
    // at Glimmora while it waits in its slot, not active, and drags Blue's Snorlax in to
    // its slot. Glimmora stays on the bench, with the HP its revival gave it, and
    // doesn't switch back in.
    let state = both_asked(
        (set("arcanine", &["roar"], 0), using(0, Some(Position::P2B))),
        false,
    );
    let state = play(
        &state,
        Some(slots(&[SlotChoice::Pass])),
        Some(slots(&[SlotChoice::Switch(1)])),
    );
    let next = step(
        &state,
        &Choices {
            p1: Some(slots(&[SlotChoice::Pass])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    assert!(
        moves_logged(&next.log).contains(&Some("roar")),
        "Arcanine roars: {:?}",
        next.log
    );
    let dragged = next.log.iter().any(
        |entry| matches!(entry, LogEntry::Split { secret, .. } if secret.kind == LineKind::Drag),
    );
    assert!(dragged, "someone is dragged in: {:?}", next.log);
    let snorlax = next
        .state
        .at(Position::P2B)
        .expect("someone is in the slot");
    assert_eq!(next.state.pokemon(snorlax).species().as_str(), "snorlax");
    // Blue's second, as Blue brought its team in order.
    let glimmora = PokemonId {
        side: SideId::P2,
        index: 1,
    };
    assert_eq!(next.state.pokemon(glimmora).species().as_str(), "glimmora");
    assert_eq!(
        next.state.position(glimmora),
        None,
        "Glimmora is off the field"
    );
    assert!(
        next.state.pokemon(glimmora).hp() > 0,
        "Glimmora keeps its HP on the bench"
    );
    // Red, still marked as having passed, is asked again, in a request that survives
    // saving and loading, then passes, and the turn ends with no one switching back in.
    let saved = serde_json::to_string(&next.state).unwrap();
    let loaded: BattleState = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, next.state);
    let mut state = loaded;
    loop {
        let Phase::Awaiting(requests) = state.phase() else {
            panic!("the battle goes on");
        };
        match &requests.p1 {
            Request::Switch { .. } => {
                state = play(&state, Some(slots(&[SlotChoice::Pass])), None);
            }
            Request::Move { .. } => break,
            other => panic!("Red is asked again, or the next turn starts: {other:?}"),
        }
    }
    assert_eq!(state.at(Position::P2B), Some(snorlax), "Snorlax stays in");
}

/// The moves named in a log's `move` lines, in order, with any other line as `None`.
fn moves_logged(log: &[LogEntry]) -> Vec<Option<&str>> {
    log.iter()
        .filter(|entry| !matches!(entry, LogEntry::Line(line) if line.kind == LineKind::Spacer))
        .map(|entry| match entry {
            LogEntry::Line(Line {
                kind: LineKind::Move,
                args,
                ..
            }) => match args.get(1) {
                Some(Arg::Effect(Effect::Move(id))) => Some(id.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn reviving_together_with_the_partner_through_copycat_is_not_supported() {
    // Red brings Pawmot, Glimmora and Jolteon, in order, against three slow Pokémon that
    // only use Nasty Plot. On the first turn Red's Glimmora uses Memento and faints, and
    // Jolteon takes its place. On the second, Pawmot, the fastest, uses Revival Blessing
    // and Red passes. Jolteon, next, copies it with Copycat, so Red would be asked whom
    // to revive for both slots at once.
    let jolteon = set("jolteon", &["copycat"], 0);
    let slow = |species| set(species, &["nastyplot"], 0);
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        game_type: ps_engine::GameType::Doubles,
        patch: None,
        players: [
            player(
                "Red",
                vec![
                    set("pawmot", &["revivalblessing", "nastyplot"], 32),
                    set("glimmora", &["memento"], 32),
                    jolteon,
                ],
            ),
            player(
                "Blue",
                vec![slow("pawmot"), slow("snorlax"), slow("glimmora")],
            ),
        ],
    })
    .unwrap();
    let preview = play(&state, None, None);
    let team = Some(SideChoice::Team(vec![0, 1, 2]));
    let mut state = play(&preview, team.clone(), team);
    let blue = Some(slots(&[using(0, None), using(0, None)]));
    state = play(
        &state,
        Some(slots(&[using(1, None), using(0, Some(Position::P2A))])),
        blue.clone(),
    );
    state = play(&state, Some(slots(&[SlotChoice::Switch(2)])), None);
    state = play(&state, Some(slots(&[using(0, None), using(0, None)])), blue);
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("the battle goes on");
    };
    assert!(
        matches!(
            (&requests.p1, &requests.p2),
            (Request::Switch { .. }, Request::Wait { .. })
        ),
        "Red is asked whom to revive: {requests:?}"
    );
    let stopped = step(
        &state,
        &Choices {
            p1: Some(slots(&[SlotChoice::Pass])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .map(|_| ())
    .unwrap_err();
    // It stops once Jolteon's move is done, before Blue's Pokémon move or anyone is asked
    // anything.
    assert_eq!(
        moves_logged(&stopped.log),
        [Some("copycat"), Some("revivalblessing")],
        "{:?}",
        stopped.log
    );
    match stopped.error {
        StepError::Unported(what) => assert_eq!(
            what,
            "a Pokémon asked whom to revive with Revival Blessing together with its partner"
        ),
        other => panic!("not supported yet: {other:?}"),
    }
}
