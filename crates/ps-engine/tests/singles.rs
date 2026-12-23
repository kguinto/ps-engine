//! Singles: one Pokémon on each side, three brought from team preview, and moves that
//! need no target.
//!
//! These check the engine's own rules and what it refuses. Whether it plays singles as
//! Showdown does is checked against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, GameType, Gender, LineKind, LogEntry, MoveId,
    NatureId, Phase, PlayerSpec, PokemonSet, Position, RegulationId, Request, Rolls, SideChoice,
    SlotChoice, SpeciesId, StatsTable, StepError, Tag, step,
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

/// A singles battle that hasn't started, with four Pokémon on each side.
fn singles(p1_moves: &[&str]) -> BattleState {
    let team = |first: PokemonSet| {
        vec![
            first,
            set("garchomp", &["nastyplot"]),
            set("metagross", &["nastyplot"]),
            set("gardevoir", &["nastyplot"]),
        ]
    };
    BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Singles,
        players: [
            PlayerSpec {
                name: "Red".to_owned(),
                team: team(set("snorlax", p1_moves)),
            },
            PlayerSpec {
                name: "Blue".to_owned(),
                team: team(set("kangaskhan", &["nastyplot"])),
            },
        ],
    })
    .unwrap()
}

/// The battle at its first turn, each side having brought its first three.
fn started(p1_moves: &[&str]) -> BattleState {
    let preview = step(&singles(p1_moves), &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = Choices {
        p1: Some(SideChoice::Team(vec![0])),
        p2: Some(SideChoice::Team(vec![0])),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn texts(log: &[LogEntry], kind: LineKind) -> Vec<&Arg> {
    log.iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) if line.kind == kind => line.args.first(),
            _ => None,
        })
        .collect()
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

fn first_move(target: Option<Position>) -> SlotChoice {
    SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    }
}

#[test]
fn each_side_brings_three_and_sends_out_one() {
    let preview = step(
        &singles(&["nastyplot"]),
        &Choices::none(),
        Rolls::likeliest(),
    )
    .unwrap();
    let game_type = texts(&preview.log, LineKind::GameType);
    assert_eq!(game_type, [&Arg::Text("singles".into())]);
    let tier = texts(&preview.log, LineKind::Tier);
    assert_eq!(tier, [&Arg::Text("[Gen 9 Champions] BSS Reg M-D".into())]);
    let Phase::Awaiting(requests) = preview.state.phase() else {
        panic!("it's at team preview");
    };
    assert!(matches!(requests.p1, Request::TeamPreview { bring: 3, .. }));

    let state = started(&["nastyplot"]);
    assert_eq!(state.side(ps_engine::SideId::P1).lineup(), [0, 1, 2]);
    let on_field: Vec<Position> = state.active().into_iter().map(|(at, _)| at).collect();
    assert_eq!(on_field, [Position::P1A, Position::P2A]);
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("it's at the first turn");
    };
    let Request::Move { active, side, .. } = requests.p1 else {
        panic!("it asks for moves");
    };
    assert_eq!(active.len(), 1);
    let shown: Vec<bool> = side.pokemon.iter().map(|pokemon| pokemon.active).collect();
    assert_eq!(shown, [true, false, false]);
}

#[test]
fn a_move_at_one_pokemon_goes_at_the_foe_with_or_without_a_target() {
    let state = started(&["charm"]);
    for target in [None, Some(Position::P2A)] {
        let turn = step(&state, &choices(first_move(target)), Rolls::likeliest()).unwrap();
        let charm = turn.log.iter().find_map(|entry| match entry {
            LogEntry::Line(line) if line.kind == LineKind::Move => match &line.args[..] {
                [Arg::Pokemon(user), _, Arg::Pokemon(target)]
                    if user.position == Some(Position::P1A) =>
                {
                    target.position
                }
                _ => None,
            },
            _ => None,
        });
        assert_eq!(charm, Some(Position::P2A), "{target:?}");
    }
    // Places a singles battle doesn't have, and the user itself.
    for target in [Position::P2B, Position::P1B, Position::P1A] {
        let result = step(
            &state,
            &choices(first_move(Some(target))),
            Rolls::likeliest(),
        )
        .map_err(|stopped| stopped.error);
        assert!(
            matches!(result, Err(StepError::InvalidChoice(_))),
            "{target}: {result:?}"
        );
    }
}

#[test]
fn a_move_at_an_ally_has_nobody_to_go_at() {
    let state = started(&["helpinghand"]);
    let turn = step(&state, &choices(first_move(None)), Rolls::likeliest()).unwrap();
    let lines: Vec<_> = turn
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { .. } => None,
        })
        .collect();
    let used = lines
        .iter()
        .position(|line| {
            line.kind == LineKind::Move
                && line.args.get(1)
                    == Some(&Arg::Effect(ps_engine::Effect::Move(
                        MoveId::new("helpinghand").unwrap(),
                    )))
        })
        .expect("Helping Hand is used");
    assert_eq!(lines[used].args[2], Arg::Text("null".into()));
    assert_eq!(lines[used].args[3], Arg::Tag(Tag::NoTarget, None));
    assert_eq!(lines[used + 1].kind, LineKind::Fail);
}

#[test]
fn a_spread_move_names_the_foe_without_a_roll() {
    let state = started(&["earthquake"]);
    let output = step(&state, &choices(first_move(None)), Rolls::likeliest()).unwrap();
    assert!(
        !output
            .rolls
            .iter()
            .any(|roll| roll.id.to_string().ends_with(":shown-target"))
    );
    let named = output.log.iter().find_map(|entry| match entry {
        LogEntry::Line(line) if line.kind == LineKind::Move => match &line.args[..] {
            [_, _, Arg::Pokemon(target), ..] => target.position,
            _ => None,
        },
        _ => None,
    });
    assert_eq!(named, Some(Position::P2A));
}
