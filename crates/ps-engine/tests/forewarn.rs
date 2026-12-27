//! Forewarn's pick among the strongest moves of the foes: each move is an answer with its
//! user's position, so when two foes share the strongest move, a caller can set the roll
//! by name to either of them.
//!
//! Whether it picks as Showdown's does is checked against recordings of Showdown, in
//! `parity/` (`ability/forewarn-tie` and the scenarios beside it).

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, GameType, Gender, LineKind, LogEntry, MoveId,
    NatureId, Odds, Pick, PlayerSpec, PokemonSet, Position, RegulationId, Rest, RollId, RollValue,
    Rolls, SideChoice, SpeciesId, StatsTable, StepOutput, Tag, step,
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

/// The step in which everyone comes in, with Musharna's Forewarn facing two foes that
/// both have Close Combat, as in `ability/forewarn-tie`.
fn leads_come_in(rolls: Rolls<'_>) -> StepOutput {
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            player(
                "Red",
                vec![
                    set("musharna", "forewarn", &["nastyplot"]),
                    set("snorlax", "honeygather", &["nastyplot"]),
                ],
            ),
            player(
                "Blue",
                vec![
                    set("lucario", "honeygather", &["closecombat"]),
                    set("machamp", "honeygather", &["closecombat"]),
                ],
            ),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = || Some(SideChoice::Team(vec![0, 1]));
    let teams = Choices {
        p1: teams(),
        p2: teams(),
    };
    step(&preview.state, &teams, rolls).unwrap()
}

fn pick(position: Position) -> RollValue {
    RollValue::Pick(Pick::MoveOf {
        position,
        id: MoveId::new("closecombat").unwrap(),
    })
}

fn name() -> RollId {
    "t0:p1a:forewarn:move".parse().unwrap()
}

/// Who Forewarn's line says has the move it names.
fn warned_of(output: &StepOutput) -> Option<Position> {
    let line = output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .find(|line| line.kind == LineKind::Activate)
        .expect("Forewarn's line");
    match line.args.last() {
        Some(Arg::Tag(Tag::Of, Some(of))) => match of.as_ref() {
            Arg::Pokemon(pokemon) => pokemon.position,
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn each_foe_with_the_strongest_move_is_an_option_of_its_own() {
    let output = leads_come_in(Rolls::likeliest());
    let record = output
        .rolls
        .iter()
        .find(|record| record.id == name())
        .expect("Forewarn's roll");
    let half = Odds {
        numerator: 1,
        denominator: 2,
    };
    let options: Vec<_> = record
        .options
        .iter()
        .map(|o| (o.value.clone(), o.odds))
        .collect();
    assert_eq!(
        options,
        [(pick(Position::P2A), half), (pick(Position::P2B), half)]
    );
    assert_eq!(warned_of(&output), Some(Position::P2A));
}

#[test]
fn a_caller_can_set_the_pick_to_either_foe_by_name() {
    for position in [Position::P2A, Position::P2B] {
        let chosen = BTreeMap::from([(name(), pick(position))]);
        let output = leads_come_in(Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        });
        assert_eq!(warned_of(&output), Some(position));
        assert!(output.unused.is_empty());
    }
}
