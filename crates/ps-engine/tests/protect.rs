//! Protect and Endure: Protect stops moves that reach its user this turn, Endure leaves
//! its user 1 HP, and using either again straight after rolls against the counter's odds.
//!
//! These check the engine's own rules and the names of its rolls. Whether it does them
//! as Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, Gender, LineKind, LogEntry, MoveId,
    NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollId, RollValue,
    Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput, step,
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

/// A battle at its first turn, each side bringing its whole team in order.
fn started(p1: Vec<PokemonSet>, p2: Vec<PokemonSet>) -> BattleState {
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let sizes = [p1.len(), p2.len()];
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        game_type: ps_engine::GameType::Doubles,
        patch: None,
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

fn snorlax(moves: &[&str]) -> PokemonSet {
    set("snorlax", "honeygather", moves)
}

/// The public lines, in order.
fn lines(output: &StepOutput) -> Vec<&ps_engine::Line> {
    output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .collect()
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

/// A turn: p1a uses its move, at no one, and p2a attacks it, with these rolls chosen.
fn turn(state: &BattleState, chosen: &[(&str, RollValue)]) -> StepOutput {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
        p2: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P1A)),
            aimed(None),
        ])),
    };
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
}

fn kinds(output: &StepOutput) -> Vec<LineKind> {
    lines(output).iter().map(|line| line.kind).collect()
}

#[test]
fn protect_stops_an_attack_and_works_again_only_against_the_odds() {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["protect"]),
            snorlax(&["nastyplot"]),
        ],
        vec![snorlax(&["bodyslam"]), snorlax(&["nastyplot"])],
    );
    let first = turn(&state, &[]);
    assert_eq!(first.state.pokemon(P1A).hp(), state.pokemon(P1A).hp());
    let protect = Arg::Effect(Effect::Move(MoveId::new("protect").unwrap()));
    let activate = lines(&first)
        .into_iter()
        .find(|line| line.kind == LineKind::Activate)
        .unwrap();
    assert_eq!(activate.args[1], protect);
    // The first use rolls nothing.
    assert!(
        !first
            .rolls
            .iter()
            .any(|roll| roll.id.to_string().ends_with(":works"))
    );

    let works = "t2:p1a:protect:works";
    let again = turn(&first.state, &[(works, RollValue::Happens(false))]);
    let roll = again
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == works)
        .unwrap();
    assert_eq!(roll.options[0].odds.denominator, 3);
    assert!(kinds(&again).contains(&LineKind::Fail));
    assert!(again.state.pokemon(P1A).hp() < state.pokemon(P1A).hp());
}

#[test]
fn protect_fails_when_no_one_is_left_to_act() {
    // Everyone uses Protect, so the slowest, Snorlax, goes last.
    let pikachu = || set("pikachu", "honeygather", &["protect"]);
    let state = started(
        vec![snorlax(&["protect"]), pikachu()],
        vec![
            set("gengar", "honeygather", &["protect"]),
            set("alakazam", "honeygather", &["protect"]),
        ],
    );
    let slots = || Some(SideChoice::Slots(vec![aimed(None), aimed(None)]));
    let choices = Choices {
        p1: slots(),
        p2: slots(),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let lines = lines(&output);
    let fail = lines
        .iter()
        .position(|line| line.kind == LineKind::Fail)
        .unwrap();
    assert!(matches!(&lines[fail].args[0], Arg::Pokemon(p) if p.id == P1A));
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.kind == LineKind::SingleTurn)
            .count(),
        3
    );
}

#[test]
fn endure_leaves_one_hp_against_a_knockout() {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["endure"]),
            snorlax(&["nastyplot"]),
        ],
        vec![
            set("machamp", "noguard", &["fissure"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let output = turn(&state, &[]);
    assert_eq!(output.state.pokemon(P1A).hp(), 1);
    let kinds = kinds(&output);
    let activate = kinds
        .iter()
        .position(|kind| *kind == LineKind::Activate)
        .unwrap();
    assert_eq!(kinds[activate + 1], LineKind::Damage);
}
