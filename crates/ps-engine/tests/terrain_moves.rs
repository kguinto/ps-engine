//! The terrain moves, Grassy Terrain's healing at the end of the turn, and Misty
//! Terrain keeping Pokémon on the ground from statuses.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, Gender, LineKind, LogEntry, MoveId,
    NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId,
    SlotChoice, SpeciesId, StatsTable, StepOutput, Tag, step,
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

/// A turn: p1a uses its move number `index` (from 0), p2a its move number `foe` at
/// `target`, and the others their first moves.
fn turn(state: &BattleState, index: u8, foe: u8, target: Option<Position>) -> StepOutput {
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(index, None), slot(0, None)])),
        p2: Some(SideChoice::Slots(vec![slot(foe, target), slot(0, None)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

fn kinds(output: &StepOutput) -> Vec<LineKind> {
    lines(output).iter().map(|line| line.kind).collect()
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const P1B: PokemonId = PokemonId {
    side: SideId::P1,
    index: 1,
};

#[test]
fn grassy_terrain_heals_those_on_the_ground_by_a_sixteenth() {
    let state = started(
        vec![
            snorlax(&["grassyterrain", "nastyplot"]),
            set("dragonite", "honeygather", &["nastyplot"]),
        ],
        vec![
            snorlax(&["bodyslam"]),
            set("pikachu", "honeygather", &["bodyslam"]),
        ],
    );
    // Body Slam hurts p1a and Dragonite, then Grassy Terrain goes up and heals p1a at the
    // end of the turn.
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(0, None), slot(0, None)])),
        p2: Some(SideChoice::Slots(vec![
            slot(0, Some(Position::P1A)),
            slot(0, Some(Position::P1B)),
        ])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let heal = lines(&output)
        .into_iter()
        .find(|line| line.kind == LineKind::Heal)
        .unwrap();
    let terrain = Arg::BareEffect(Effect::Move(MoveId::new("grassyterrain").unwrap()));
    assert_eq!(heal.args[2], Arg::Tag(Tag::From, Some(Box::new(terrain))));
    let healed = lines(&output)
        .iter()
        .filter(|line| line.kind == LineKind::Heal)
        .count();
    // Dragonite was hurt too, but it flies, so only p1a was healed.
    assert_eq!(healed, 1);
    assert!(output.state.pokemon(P1B).hp() < state.pokemon(P1B).hp());
    // Grassy Terrain again fails.
    let again = step(&output.state, &choices, Rolls::likeliest()).unwrap();
    assert!(kinds(&again).contains(&LineKind::Fail));
}

#[test]
fn misty_terrain_stops_a_status_on_the_ground() {
    let state = started(
        vec![snorlax(&["mistyterrain"]), snorlax(&["nastyplot"])],
        vec![
            set("alakazam", "honeygather", &["nastyplot", "thunderwave"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let misty = turn(&state, 0, 0, None);
    assert!(kinds(&misty).contains(&LineKind::FieldStart));
    let wave = turn(&misty.state, 0, 1, Some(Position::P1A));
    assert_eq!(wave.state.pokemon(P1A).status(), None);
    let activate = lines(&wave)
        .into_iter()
        .find(|line| line.kind == LineKind::Activate)
        .unwrap();
    let terrain = Arg::Effect(Effect::Move(MoveId::new("mistyterrain").unwrap()));
    assert_eq!(activate.args[1], terrain);
}
