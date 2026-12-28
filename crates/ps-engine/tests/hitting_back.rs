//! Moves that hit back at whoever last hurt their user: Counter and Mirror Coat, for
//! twice the HP a physical or special attack took this turn, and Comeuppance and Metal
//! Burst, for one and a half times.
//!
//! These check the engine's own rules and the names of its rolls. Whether it does them
//! as Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, GameType, Gender, Line, LineKind, LogEntry,
    MoveId, NatureId, Pick, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest,
    RollId, RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput,
    step,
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

/// A doubles battle at its first turn, each side bringing its whole team in order.
fn started(p1: Vec<PokemonSet>, p2: Vec<PokemonSet>) -> BattleState {
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        game_type: GameType::Doubles,
        patch: None,
        players: [player("Red", p1), player("Blue", p2)],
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

/// A turn in which each Pokémon uses its first move, Blue's at these targets, with these
/// rolls chosen by name and the rest the likeliest.
fn play(state: &BattleState, p2: [Option<Position>; 2], chosen: &[(&str, Position)]) -> StepOutput {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|&(name, at)| (name.parse().unwrap(), RollValue::Pick(Pick::Position(at))))
        .collect();
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
        p2: Some(SideChoice::Slots(vec![slot(p2[0]), slot(p2[1])])),
    };
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
}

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

fn hp(state: &BattleState, id: PokemonId) -> u16 {
    state.pokemon(id).hp()
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};
const P2B: PokemonId = PokemonId {
    side: SideId::P2,
    index: 1,
};

#[test]
fn counter_hits_the_foe_that_hit_its_user_for_twice_the_damage() {
    let state = started(
        vec![set("machamp", &["counter"]), set("snorlax", &["nastyplot"])],
        vec![
            set("garchomp", &["dragonclaw"]),
            set("snorlax", &["nastyplot"]),
        ],
    );
    // Counter is picked to be aimed at Blue's Snorlax, but goes to the Garchomp that hit
    // its user.
    let turn = play(
        &state,
        [Some(Position::P1A), None],
        &[("t1:p1a:counter:target", Position::P2B)],
    );
    let taken = hp(&state, P1A) - hp(&turn.state, P1A);
    assert_eq!(hp(&state, P2A) - hp(&turn.state, P2A), 2 * taken);
    assert_eq!(hp(&turn.state, P2B), hp(&state, P2B));
    let counter = lines(&turn, LineKind::Move).pop().unwrap();
    assert!(
        matches!(counter.args[2], Arg::Pokemon(ref shown) if shown.position == Some(Position::P2A))
    );
    // Its condition lasts only the turn.
    assert!(!turn.state.pokemon(P1A).volatiles().contains("counter"));
}

#[test]
fn counter_fails_after_a_special_attack() {
    let state = started(
        vec![set("machamp", &["counter"]), set("snorlax", &["nastyplot"])],
        vec![
            set("garchomp", &["dragonpulse"]),
            set("snorlax", &["nastyplot"]),
        ],
    );
    let turn = play(&state, [Some(Position::P1A), None], &[]);
    assert_eq!(lines(&turn, LineKind::Fail).len(), 1);
    assert_eq!(hp(&turn.state, P2A), hp(&state, P2A));
}

#[test]
fn mirror_coat_hits_back_at_a_special_attack() {
    let state = started(
        vec![
            set("milotic", &["mirrorcoat"]),
            set("snorlax", &["nastyplot"]),
        ],
        vec![
            set("garchomp", &["dragonpulse"]),
            set("snorlax", &["nastyplot"]),
        ],
    );
    let turn = play(
        &state,
        [Some(Position::P1A), None],
        &[("t1:p1a:mirrorcoat:target", Position::P2B)],
    );
    let taken = hp(&state, P1A) - hp(&turn.state, P1A);
    assert_eq!(hp(&state, P2A) - hp(&turn.state, P2A), 2 * taken);
}

#[test]
fn comeuppance_returns_half_again_and_only_in_the_same_turn() {
    let state = started(
        vec![
            set("mabosstiff", &["comeuppance"]),
            set("snorlax", &["nastyplot"]),
        ],
        vec![
            set("snorlax", &["nastyplot"]),
            set("weavile", &["slash", "nastyplot"]),
        ],
    );
    let turn = play(
        &state,
        [None, Some(Position::P1A)],
        &[("t1:p1a:comeuppance:target", Position::P2A)],
    );
    let taken = hp(&state, P1A) - hp(&turn.state, P1A);
    assert_eq!(hp(&state, P2B) - hp(&turn.state, P2B), taken * 3 / 2);
    assert_eq!(hp(&turn.state, P2A), hp(&state, P2A));

    // Next turn nobody hits it first, so it fails.
    let chosen: BTreeMap<RollId, RollValue> = BTreeMap::new();
    let slot = |index| SlotChoice::Move {
        index,
        target: None,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(0), slot(0)])),
        p2: Some(SideChoice::Slots(vec![slot(0), slot(1)])),
    };
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let next = step(&turn.state, &choices, rolls).unwrap();
    assert_eq!(lines(&next, LineKind::Fail).len(), 1);
}

/// The names of the speed ties in a turn of two Mirror Coat users and two Snorlax using
/// Nasty Plot, all at the same Speed as their counterpart, with these rolls chosen.
fn tied_mirror_coats(chosen: &BTreeMap<RollId, RollValue>) -> StepOutput {
    let team = || {
        vec![
            set("milotic", &["mirrorcoat"]),
            set("snorlax", &["nastyplot"]),
        ]
    };
    let state = started(team(), team());
    let slot = || SlotChoice::Move {
        index: 0,
        target: None,
        mega: false,
    };
    let side = || Some(SideChoice::Slots(vec![slot(), slot()]));
    let choices = Choices {
        p1: side(),
        p2: side(),
    };
    let rolls = Rolls {
        chosen,
        rest: Rest::Likeliest,
    };
    step(&state, &choices, rolls).unwrap()
}

#[test]
fn tied_mirror_coat_users_start_in_the_order_rolled() {
    let names = |turn: &StepOutput| -> Vec<String> {
        turn.rolls
            .iter()
            .map(|roll| roll.id.to_string())
            .filter(|name| name.ends_with("-order") && !name.ends_with("effect-order"))
            .collect()
    };
    // By default the first in position goes first, so the moves are first sorted after
    // the other.
    let turn = tied_mirror_coats(&BTreeMap::new());
    let roll = &turn.rolls[0];
    assert_eq!(roll.id.to_string(), "t1:start:before-turn-order");
    assert_eq!(roll.options.len(), 2);
    assert_eq!(
        roll.default,
        RollValue::Order(vec![Position::P1A, Position::P2A])
    );
    assert_eq!(
        names(&turn)[..2],
        ["t1:start:before-turn-order", "t1:after-p2a:move-order"]
    );

    let chosen = BTreeMap::from([(
        "t1:start:before-turn-order".parse().unwrap(),
        RollValue::Order(vec![Position::P2A, Position::P1A]),
    )]);
    let turn = tied_mirror_coats(&chosen);
    assert!(turn.unused.is_empty());
    assert_eq!(
        names(&turn)[..2],
        ["t1:start:before-turn-order", "t1:after-p1a:move-order"]
    );
}
