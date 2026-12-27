//! Conditions moves put on the whole field: Gravity grounds everyone, makes moves more
//! accurate and stops moves that need the air, and Wonder Room swaps the defending
//! stats. With both up, their `onModifyMove` handlers tie, which runs in the order found,
//! as does the tie between Heal Block's and Throat Chop's conditions on one Pokémon.
//!
//! These check the engine's own rules and the names of its rolls. Whether it does them
//! as Showdown does is checked against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId,
    SlotChoice, SpeciesId, StatsTable, StepOutput, step,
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

const P2B: PokemonId = PokemonId {
    side: SideId::P2,
    index: 1,
};

/// A turn: p1a uses its move number `index` (from 0) at `target`, and everyone else
/// their first move.
fn turn(state: &BattleState, index: u8, target: Option<Position>) -> StepOutput {
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            SlotChoice::Move {
                index,
                target,
                mega: false,
            },
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

fn kinds(output: &StepOutput) -> Vec<LineKind> {
    lines(output).iter().map(|line| line.kind).collect()
}

#[test]
fn gravity_grounds_flyers_raises_accuracy_and_fails_if_it_is_there() {
    let state = started(
        vec![
            snorlax(&["gravity", "earthquake", "highjumpkick"]),
            set("dragonite", "honeygather", &["nastyplot"]),
        ],
        vec![
            snorlax(&["nastyplot"]),
            set("dragonite", "honeygather", &["nastyplot"]),
        ],
    );
    let gravity = turn(&state, 0, None);
    assert!(kinds(&gravity).contains(&LineKind::FieldStart));
    // High Jump Kick needs the air: it's disabled.
    let user = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    assert!(gravity.state.pokemon(user).moves()[2].disabled);
    // Earthquake now reaches the Flying-type foe.
    let quake = turn(&gravity.state, 1, None);
    assert!(quake.state.pokemon(P2B).hp() < state.pokemon(P2B).hp());
    assert!(!kinds(&quake).contains(&LineKind::Immune));
    // Earthquake's accuracy of 100 is raised past it, and still rolled.
    let roll = quake
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == "t2:p1a:earthquake:p2b:accuracy")
        .unwrap();
    assert!(!roll.matters);
    // Gravity again fails.
    let again = turn(&quake.state, 0, None);
    assert!(kinds(&again).contains(&LineKind::Fail));
}

#[test]
fn wonder_room_swaps_defenses_and_ends_if_used_again() {
    let state = started(
        vec![
            snorlax(&["wonderroom", "bodyslam"]),
            snorlax(&["nastyplot"]),
        ],
        vec![
            set("aggron", "honeygather", &["nastyplot"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let p2a = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    let hp = state.pokemon(p2a).hp();
    let plain = hp - turn(&state, 1, Some(Position::P2A)).state.pokemon(p2a).hp();
    let room = turn(&state, 0, None);
    let swapped = hp
        - turn(&room.state, 1, Some(Position::P2A))
            .state
            .pokemon(p2a)
            .hp();
    // Aggron's Defense is far higher than its Special Defense.
    assert!(swapped > plain, "{swapped} against {plain}");
    let again = turn(&room.state, 0, None);
    assert!(kinds(&again).contains(&LineKind::FieldEnd));
}

#[test]
fn gravity_and_wonder_room_tie_in_the_order_found_as_a_move_is_used() {
    let state = started(
        vec![
            snorlax(&["gravity", "wonderroom", "bodypress"]),
            snorlax(&["nastyplot"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let gravity = turn(&state, 0, None);
    let rooms = turn(&gravity.state, 1, None);
    assert!(kinds(&rooms).contains(&LineKind::FieldStart));
    // Every move this turn meets both rooms' handlers, tied: Wonder Room's hints at Body
    // Press's stat, and Gravity's does nothing to it.
    let press = turn(&rooms.state, 2, Some(Position::P2A));
    let hint = lines(&press)
        .into_iter()
        .find(|line| line.kind == LineKind::Hint)
        .unwrap();
    let text = format!("{:?}", hint.args);
    assert!(
        text.contains("Body Press uses Def boosts when Wonder Room is active."),
        "{text}"
    );
    assert!(!kinds(&press).contains(&LineKind::Cant));
}

#[test]
fn heal_block_and_throat_chop_tie_in_the_order_found_as_a_move_is_used() {
    let state = started(
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
        vec![
            set("dragonite", "honeygather", &["throatchop"]),
            set("dragonite", "honeygather", &["psychicnoise"]),
        ],
    );
    // The faster foes put Throat Chop's and Heal Block's conditions on p1a, whose
    // handlers then tie as it uses its move, which neither stops.
    let at_p1a = || aimed(Some(Position::P1A));
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
        p2: Some(SideChoice::Slots(vec![at_p1a(), at_p1a()])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let p1a = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    let volatiles = format!("{:?}", output.state.pokemon(p1a).volatiles());
    assert!(volatiles.contains("HealBlock"), "{volatiles}");
    assert!(volatiles.contains("ThroatChop"), "{volatiles}");
    let boosts = lines(&output)
        .into_iter()
        .filter(|line| line.kind == LineKind::Boost)
        .count();
    assert_eq!(boosts, 2, "both Snorlax raise their Special Attack");
    assert!(!kinds(&output).contains(&LineKind::Cant));
}
