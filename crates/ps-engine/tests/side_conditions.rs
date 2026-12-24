//! Conditions moves put on a side: Safeguard keeps foes from giving the side a status,
//! and Reflect and Light Screen weaken attacks on it, each for a number of turns.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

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

/// A turn in which each uses its move number `which` (from 0), p2a at p1a unless it's
/// Nasty Plot, with these rolls chosen and the rest the likeliest.
fn turn(state: &BattleState, which: [u8; 4], chosen: &[(&str, RollValue)]) -> StepOutput {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let slot = |index: u8, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(which[0], None),
            slot(which[1], None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            slot(which[2], aim(state, which[2])),
            slot(which[3], None),
        ])),
    };
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
}

/// Where p2a aims its move number `index`.
fn aim(state: &BattleState, index: u8) -> Option<Position> {
    let p2a = PokemonId {
        side: SideId::P2,
        index: 0,
    };
    let id = state.pokemon(p2a).moves()[usize::from(index)].id;
    (id.as_str() != "nastyplot").then_some(Position::P1A)
}

fn effect(id: &str) -> Arg {
    Arg::Effect(Effect::Move(MoveId::new(id).unwrap()))
}

#[test]
fn safeguard_stops_a_foes_status_and_fails_if_it_is_there() {
    let state = started(
        vec![snorlax(&["safeguard"]), snorlax(&["nastyplot"])],
        vec![
            set("pikachu", "honeygather", &["thunderwave", "nastyplot"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let first = turn(&state, [0, 0, 1, 0], &[]);
    assert!(
        lines(&first)
            .iter()
            .any(|line| line.kind == LineKind::SideStart)
    );
    // Pikachu is faster, but Safeguard is up from the last turn.
    let second = turn(&first.state, [0, 0, 0, 0], &[]);
    assert_eq!(second.state.pokemon(P1A).status(), None);
    let all = lines(&second);
    let activate = all
        .iter()
        .find(|line| line.kind == LineKind::Activate)
        .unwrap();
    assert_eq!(activate.args[1], effect("safeguard"));
    // Safeguard again fails.
    assert!(all.iter().any(|line| line.kind == LineKind::Fail));
}

#[test]
fn safeguard_stops_a_side_effects_status_saying_nothing() {
    let state = started(
        vec![snorlax(&["safeguard"]), snorlax(&["nastyplot"])],
        vec![snorlax(&["nastyplot", "bodyslam"]), snorlax(&["nastyplot"])],
    );
    let first = turn(&state, [0, 0, 0, 0], &[]);
    let paralyze = ("t2:p2a:bodyslam:p1a:par", RollValue::Happens(true));
    let second = turn(&first.state, [0, 0, 1, 0], &[paralyze]);
    // The side effect came up, and was stopped.
    assert!(second.unused.is_empty(), "{:?}", second.unused);
    assert_eq!(second.state.pokemon(P1A).status(), None);
    assert!(
        !lines(&second)
            .iter()
            .any(|line| line.kind == LineKind::Activate)
    );
}

#[test]
fn reflect_weakens_physical_hits_but_not_critical_ones_and_ends() {
    let state = started(
        vec![snorlax(&["reflect", "nastyplot"]), snorlax(&["nastyplot"])],
        vec![snorlax(&["nastyplot", "bodyslam"]), snorlax(&["nastyplot"])],
    );
    let screened = turn(&state, [0, 0, 0, 0], &[]);
    let lost = |before: &BattleState, after: &StepOutput| {
        before.pokemon(P1A).hp() - after.state.pokemon(P1A).hp()
    };
    let plain = lost(&state, &turn(&state, [1, 0, 1, 0], &[]));
    let weakened = lost(&screened.state, &turn(&screened.state, [1, 0, 1, 0], &[]));
    assert!(weakened < plain, "{weakened} against {plain}");
    let crit = |turn: u8| {
        (
            format!("t{turn}:p2a:bodyslam:p1a:crit"),
            RollValue::Happens(true),
        )
    };
    let (name, value) = crit(2);
    let screened_crit = turn(&screened.state, [1, 0, 1, 0], &[(&name, value)]);
    let (name, value) = crit(1);
    let plain_crit = turn(&state, [1, 0, 1, 0], &[(&name, value)]);
    assert_eq!(
        lost(&screened.state, &screened_crit),
        lost(&state, &plain_crit)
    );
    // It lasts 5 turns, this one included.
    let mut state = screened.state;
    for _ in 0..3 {
        state = turn(&state, [1, 0, 0, 0], &[]).state;
    }
    let fifth = turn(&state, [1, 0, 0, 0], &[]);
    let end = lines(&fifth)
        .into_iter()
        .find(|line| line.kind == LineKind::SideEnd)
        .unwrap();
    assert_eq!(
        end.args[1],
        Arg::BareEffect(Effect::Move(MoveId::new("reflect").unwrap()))
    );
}

#[test]
fn safeguard_stops_a_partners_status_too() {
    // p1b uses Thunder Wave on p1a the turn after Safeguard went up.
    let state = started(
        vec![
            snorlax(&["safeguard", "nastyplot"]),
            snorlax(&["nastyplot", "thunderwave"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let first = turn(&state, [0, 0, 0, 0], &[]);
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(1, None),
            slot(1, Some(Position::P1A)),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(0, None), slot(0, None)])),
    };
    let second = step(&first.state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(second.state.pokemon(P1A).status(), None);
    let activate = lines(&second)
        .into_iter()
        .find(|line| line.kind == LineKind::Activate)
        .unwrap();
    assert_eq!(activate.args[1], effect("safeguard"));
}

#[test]
fn toxic_spikes_add_a_second_layer_and_fail_on_a_third() {
    let state = started(
        vec![snorlax(&["toxicspikes"]), snorlax(&["nastyplot"])],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let kinds = |output: &StepOutput| -> Vec<LineKind> {
        lines(output)
            .iter()
            .map(|line| line.kind)
            .filter(|kind| matches!(kind, LineKind::SideStart | LineKind::Fail))
            .collect()
    };
    let first = turn(&state, [0; 4], &[]);
    assert_eq!(kinds(&first), [LineKind::SideStart]);
    // The second layer is announced as the first was.
    let second = turn(&first.state, [0; 4], &[]);
    assert_eq!(kinds(&second), [LineKind::SideStart]);
    // There are never more than two.
    let third = turn(&second.state, [0; 4], &[]);
    assert_eq!(kinds(&third), [LineKind::Fail]);
}
