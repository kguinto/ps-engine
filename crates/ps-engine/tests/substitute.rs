//! Substitute: its user gives a quarter of its HP to make a substitute, which takes the
//! hits meant for it, and which status moves fail at.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollId, RollValue, Rolls,
    SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput, step,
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

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

/// A turn in which p1a uses its move number `index` (from 0), p2a its move number
/// `foe` at p1a unless it's Nasty Plot, and the others their first moves, with these
/// rolls chosen.
fn turn(state: &BattleState, index: u8, foe: u8, chosen: &[(&str, RollValue)]) -> StepOutput {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(index, None), slot(0, None)])),
        p2: Some(SideChoice::Slots(vec![
            slot(foe, aim(state, foe)),
            slot(0, None),
        ])),
    };
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
}

/// Where p2a aims its move number `index`: at p1a, unless it's Nasty Plot.
fn aim(state: &BattleState, index: u8) -> Option<Position> {
    let p2a = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    let id = state.pokemon(p2a).moves()[usize::from(index)].id;
    (id.as_str() != "nastyplot").then_some(Position::P1A)
}

fn kinds(output: &StepOutput) -> Vec<LineKind> {
    lines(output).iter().map(|line| line.kind).collect()
}

/// Snorlax with a substitute up after a first turn, against a slower Snorlax.
fn behind_substitute() -> (BattleState, u16) {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["substitute"]),
            snorlax(&["nastyplot"]),
        ],
        vec![
            snorlax(&["bodyslam", "thunderwave", "nastyplot", "bulletseed"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let max = state.pokemon(P1A).stats().hp;
    // Pikachu is faster, so its substitute is up before Snorlax's Nasty Plot.
    let first = turn(&state, 0, 2, &[]);
    assert_eq!(first.state.pokemon(P1A).hp(), max - max / 4);
    assert!(kinds(&first).contains(&LineKind::VolatileStart));
    (first.state, max)
}

#[test]
fn a_substitute_takes_a_hit_and_its_side_effect_does_nothing() {
    let (state, max) = behind_substitute();
    let paralyze = ("t2:p2a:bodyslam:p1a:par", RollValue::Happens(true));
    let hit = turn(&state, 0, 0, &[paralyze]);
    assert!(hit.unused.is_empty(), "{:?}", hit.unused);
    assert_eq!(hit.state.pokemon(P1A).hp(), max - max / 4);
    assert_eq!(hit.state.pokemon(P1A).status(), None);
    let kinds = kinds(&hit);
    // Using it again fails, then Body Slam breaks or dents the substitute.
    assert!(kinds.contains(&LineKind::Fail));
    assert!(kinds.contains(&LineKind::Activate) || kinds.contains(&LineKind::VolatileEnd));
    assert!(!kinds.contains(&LineKind::Status));
}

#[test]
fn a_status_move_fails_at_a_substitute() {
    let (state, _) = behind_substitute();
    let output = turn(&state, 0, 1, &[]);
    assert_eq!(output.state.pokemon(P1A).status(), None);
    assert_eq!(
        lines(&output)
            .iter()
            .filter(|line| line.kind == LineKind::Fail)
            .count(),
        2,
        "Substitute again, and Thunder Wave"
    );
}

#[test]
fn a_multi_hit_move_that_breaks_the_substitute_hits_its_holder_with_the_rest() {
    let (state, max) = behind_substitute();
    let hits = ("t2:p2a:bulletseed:hits", RollValue::Number(5));
    let output = turn(&state, 0, 3, &[hits]);
    let lines = lines(&output);
    let broke = lines
        .iter()
        .position(|line| line.kind == LineKind::VolatileEnd)
        .expect("the substitute breaks");
    // The hits after it reach Pikachu itself.
    assert!(
        lines[broke..]
            .iter()
            .any(|line| line.kind == LineKind::Damage)
    );
    assert!(output.state.pokemon(P1A).hp() < max - max / 4);
}

#[test]
fn an_attacks_own_stat_change_happens_behind_a_substitute() {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["substitute"]),
            snorlax(&["nastyplot"]),
        ],
        vec![
            snorlax(&["nastyplot", "flamecharge"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let up = turn(&state, 0, 0, &[]);
    let p2a = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    let hit = turn(&up.state, 0, 1, &[]);
    assert!(
        kinds(&hit).contains(&LineKind::Activate) || kinds(&hit).contains(&LineKind::VolatileEnd)
    );
    assert_eq!(hit.state.pokemon(p2a).boosts().spe, 1);
}
