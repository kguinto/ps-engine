//! Abilities that stop stats being lowered, or turn the drop back: Clear Body, Hyper
//! Cutter and Mirror Armor.
//!
//! Whether they act as Showdown's do is checked against recordings of Showdown, in
//! `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, Choices, GameType, Gender, LineKind,
    LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls,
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

fn plot(species: &str) -> PokemonSet {
    set(species, "honeygather", &["nastyplot"])
}

/// A battle at its first turn, with these leads.
fn started(p1: [PokemonSet; 2], p2: [PokemonSet; 2]) -> BattleState {
    let player = |name: &str, team: [PokemonSet; 2]| PlayerSpec {
        name: name.to_owned(),
        team: team.to_vec(),
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [player("Red", p1), player("Blue", p2)],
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

/// A turn in which `p1a` uses its first move, at `p2a` if `aimed`, and everyone else
/// their first move, which needs no target.
fn turn(state: &BattleState, aimed: bool) -> StepOutput {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(aimed.then_some(Position::P2A)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

/// The lines of a kind, as everyone sees them.
fn lines(output: &StepOutput, kind: LineKind) -> Vec<Vec<Arg>> {
    output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .filter(|line| line.kind == kind)
        .map(|line| line.args.clone())
        .collect()
}

fn boost(output: &StepOutput, side: SideId, index: u8, stat: BoostStat) -> i8 {
    output
        .state
        .pokemon(PokemonId { side, index })
        .boosts()
        .get(stat)
}

#[test]
fn clear_body_keeps_a_drop_off_its_holder_and_says_so() {
    let state = started(
        [set("mawile", "honeygather", &["charm"]), plot("snorlax")],
        [
            set("regirock", "clearbody", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    let output = turn(&state, true);
    assert_eq!(boost(&output, SideId::P2, 0, BoostStat::Atk), 0);
    let fails = lines(&output, LineKind::Fail);
    assert_eq!(fails.len(), 1);
    assert_eq!(fails[0][1], Arg::Text("unboost".into()));
}

#[test]
fn clear_body_doesnt_stop_a_drop_its_holder_makes_itself() {
    let state = started(
        [
            set("regirock", "clearbody", &["superpower"]),
            plot("snorlax"),
        ],
        [plot("snorlax"), plot("snorlax")],
    );
    let output = turn(&state, true);
    assert_eq!(boost(&output, SideId::P1, 0, BoostStat::Atk), -1);
    assert_eq!(boost(&output, SideId::P1, 0, BoostStat::Def), -1);
    assert!(lines(&output, LineKind::Fail).is_empty());
}

#[test]
fn hyper_cutter_stops_only_attack_drops() {
    let state = started(
        [set("mawile", "honeygather", &["tickle"]), plot("snorlax")],
        [
            set("pinsir", "hypercutter", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    let output = turn(&state, true);
    assert_eq!(boost(&output, SideId::P2, 0, BoostStat::Atk), 0);
    assert_eq!(boost(&output, SideId::P2, 0, BoostStat::Def), -1);
}

#[test]
fn mirror_armor_turns_a_drop_back_on_whoever_caused_it() {
    let state = started(
        [set("mawile", "honeygather", &["charm"]), plot("snorlax")],
        [
            set("corviknight", "mirrorarmor", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    let output = turn(&state, true);
    assert_eq!(boost(&output, SideId::P2, 0, BoostStat::Atk), 0);
    assert_eq!(boost(&output, SideId::P1, 0, BoostStat::Atk), -2);
    assert_eq!(lines(&output, LineKind::Ability).len(), 1);
}

#[test]
fn mirror_armor_doesnt_turn_back_a_drop_another_mirror_armor_turned_back() {
    let state = started(
        [
            set("corviknight", "mirrorarmor", &["charm"]),
            plot("snorlax"),
        ],
        [
            set("corviknight", "mirrorarmor", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    let output = turn(&state, true);
    assert_eq!(boost(&output, SideId::P2, 0, BoostStat::Atk), 0);
    assert_eq!(boost(&output, SideId::P1, 0, BoostStat::Atk), -2);
    assert_eq!(lines(&output, LineKind::Ability).len(), 1);
}
