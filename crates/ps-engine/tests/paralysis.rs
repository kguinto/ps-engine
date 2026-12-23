//! Paralysis: Thunder Wave giving it, the Pokémon it can't affect, its Speed drop and
//! the roll that stops a move.
//!
//! These check the engine's own rules and the names of its rolls. Whether it plays
//! paralysis as Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, Line, LineKind, LogEntry, MoveId,
    NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollId, RollValue,
    Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StatusId, StepOutput, step,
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

/// A battle at its first turn: Raichu with `ability` and Thunder Wave, and Milotic,
/// against `target` and Snorlax. Everyone else uses Nasty Plot.
fn started(ability: &str, target: &str) -> BattleState {
    let plot = |species| set(species, "honeygather", &["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [
            player(
                "Red",
                vec![set("raichu", ability, &["thunderwave"]), plot("milotic")],
            ),
            player("Blue", vec![plot(target), plot("snorlax")]),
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

/// Raichu uses Thunder Wave at the Pokémon in `p2a`, and everyone else Nasty Plot, with
/// these rolls chosen by name and the rest the likeliest.
fn play(state: &BattleState, chosen: &[(&str, RollValue)]) -> StepOutput {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(Some(Position::P2A)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    step(state, &choices, rolls).unwrap()
}

const TARGET: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

/// The lines of a kind, as everyone sees them.
fn lines(output: &StepOutput, kind: LineKind) -> Vec<Line> {
    output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .filter(|line| line.kind == kind)
        .cloned()
        .collect()
}

/// Who used a move, in order.
fn movers(output: &StepOutput) -> Vec<PokemonId> {
    lines(output, LineKind::Move)
        .iter()
        .map(|line| match &line.args[0] {
            Arg::Pokemon(pokemon) => pokemon.id,
            other => panic!("a move line starts with its user, not {other:?}"),
        })
        .collect()
}

fn pp(state: &BattleState, id: PokemonId) -> u8 {
    state.pokemon(id).moves()[0].pp
}

#[test]
fn paralysis_halves_speed_and_can_stop_a_move() {
    let state = started("honeygather", "weavile");
    let first = play(&state, &[]);
    assert_eq!(first.state.pokemon(TARGET).status(), Some(StatusId::Par));
    assert_eq!(lines(&first, LineKind::Status).len(), 1);
    // The leads' abilities took 0 to 3; the status's state takes the next number.
    assert_eq!(first.state.pokemon(TARGET).status_order().number(), 4);
    // Weavile, at 145, moved before Raichu, at 130.
    assert_eq!(movers(&first)[0], TARGET);

    let second = play(&first.state, &[]);
    // Halved to 72, it moves after Milotic, at 101, and before Snorlax, at 50.
    assert_eq!(movers(&second)[2], TARGET);
    let names: Vec<String> = second.rolls.iter().map(|r| r.id.to_string()).collect();
    assert!(
        names.contains(&"t2:p2a:par:stopped".to_owned()),
        "{names:?}"
    );
    // Thunder Wave fails on a Pokémon that's already paralyzed, naming the status.
    let failed = lines(&second, LineKind::Fail);
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].args[1], Arg::Text("par".into()));
    // A status that doesn't start takes no number.
    assert_eq!(second.state.pokemon(TARGET).status_order().number(), 4);

    let stopped = play(
        &first.state,
        &[("t2:p2a:par:stopped", RollValue::Happens(true))],
    );
    assert_eq!(lines(&stopped, LineKind::Cant).len(), 1);
    assert!(!movers(&stopped).contains(&TARGET));
    // A stopped move takes no PP.
    assert_eq!(pp(&stopped.state, TARGET), pp(&first.state, TARGET));
    assert_eq!(pp(&second.state, TARGET), pp(&first.state, TARGET) - 1);
}

#[test]
fn electric_types_cant_be_paralyzed() {
    let state = started("honeygather", "jolteon");
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(TARGET).status(), None);
    assert_eq!(lines(&output, LineKind::Immune).len(), 1);
    // The accuracy roll comes first.
    assert_eq!(output.rolls.len(), 1);
}

#[test]
fn ground_types_are_immune_to_thunder_wave_before_it_rolls() {
    let state = started("honeygather", "garchomp");
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(TARGET).status(), None);
    assert_eq!(lines(&output, LineKind::Immune).len(), 1);
    assert!(output.rolls.is_empty());
}

#[test]
fn dark_types_are_immune_to_a_move_made_faster_by_prankster() {
    let state = started("prankster", "weavile");
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(TARGET).status(), None);
    assert_eq!(lines(&output, LineKind::Hint).len(), 1);
    assert_eq!(lines(&output, LineKind::Immune).len(), 1);
    assert!(output.rolls.is_empty());
}
