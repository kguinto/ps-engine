//! One-hit knockout moves: their accuracy, the knockout, and Sheer Cold against Ice
//! types.
//!
//! These check the engine's own rules and the names of its rolls. Whether they work as
//! Showdown's do is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollId, RollValue, Rolls,
    SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput, Tag, step,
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

/// Kangaskhan uses `attack` at `target` in p2a, at the first turn; everyone else uses
/// Nasty Plot. Each side has a third Pokémon, so the battle goes on after a knockout.
fn attack(attack: &str, target: &str, rolls: &[(&str, RollValue)]) -> StepOutput {
    attack_by(set("kangaskhan", &[attack]), target, rolls)
}

/// The same, with another attacker, which uses its first move.
fn attack_by(attacker: PokemonSet, target: &str, rolls: &[(&str, RollValue)]) -> StepOutput {
    let plot = |species| set(species, &["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [
            player("Red", vec![attacker, plot("metagross"), plot("snorlax")]),
            player(
                "Blue",
                vec![plot(target), plot("garchomp"), plot("alakazam")],
            ),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = || Some(SideChoice::Team(vec![0, 1, 2]));
    let teams = Choices {
        p1: team(),
        p2: team(),
    };
    let state = step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state;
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
    let chosen: BTreeMap<RollId, RollValue> = rolls
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(&state, &choices, rolls).unwrap()
}

fn lines(log: &[LogEntry]) -> Vec<(LineKind, Vec<Arg>)> {
    log.iter()
        .map(|entry| match entry {
            LogEntry::Line(line) => (line.kind, line.args.clone()),
            LogEntry::Split { secret, .. } => (secret.kind, secret.args.clone()),
        })
        .collect()
}

const TARGET: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

#[test]
fn fissure_hits_30_times_in_100_and_knocks_out_without_crit_or_damage_rolls() {
    let hit = attack(
        "fissure",
        "snorlax",
        &[("t1:p1a:fissure:p2a:accuracy", RollValue::Happens(true))],
    );
    let names: Vec<String> = hit.rolls.iter().map(|r| r.id.to_string()).collect();
    assert!(
        names
            .iter()
            .all(|name| !name.contains(":crit") && !name.contains(":damage"))
    );
    let accuracy = hit
        .rolls
        .iter()
        .find(|r| r.id.to_string() == "t1:p1a:fissure:p2a:accuracy")
        .unwrap();
    assert_eq!(accuracy.options[0].odds.numerator, 30);
    assert_eq!(hit.state.pokemon(TARGET).hp(), 0);
    let kinds: Vec<LineKind> = lines(&hit.log).into_iter().map(|(kind, _)| kind).collect();
    let faint = kinds.iter().position(|k| *k == LineKind::Faint).unwrap();
    let ohko = kinds.iter().position(|k| *k == LineKind::Ohko).unwrap();
    assert!(faint < ohko);
}

#[test]
fn a_one_hit_knockout_move_that_misses_says_nothing_more() {
    let missed = attack("fissure", "snorlax", &[]);
    assert!(missed.state.pokemon(TARGET).hp() > 0);
    assert!(
        lines(&missed.log)
            .iter()
            .all(|(kind, _)| *kind != LineKind::Ohko)
    );
}

#[test]
fn sheer_cold_hits_20_times_in_100_for_a_user_that_isnt_an_ice_type() {
    let hit = attack("sheercold", "snorlax", &[]);
    let accuracy = hit
        .rolls
        .iter()
        .find(|r| r.id.to_string() == "t1:p1a:sheercold:p2a:accuracy")
        .unwrap();
    assert_eq!(accuracy.options[0].odds.numerator, 20);
}

#[test]
fn sheer_cold_doesnt_affect_ice_types() {
    let immune = attack("sheercold", "abomasnow", &[]);
    assert!(
        immune
            .rolls
            .iter()
            .all(|r| !r.id.to_string().contains("sheercold"))
    );
    assert!(lines(&immune.log).iter().any(|(kind, args)| {
        *kind == LineKind::Immune && args.get(1) == Some(&Arg::Tag(Tag::Ohko, None))
    }));
}

/// The accuracy of a roll, out of 100, if it was made.
fn accuracy(output: &StepOutput, name: &str) -> Option<u32> {
    output
        .rolls
        .iter()
        .find(|r| r.id.to_string() == name)
        .map(|r| r.options[0].odds.numerator)
}

#[test]
fn sheer_cold_hits_30_times_in_100_for_an_ice_type_user() {
    let hit = attack_by(set("abomasnow", &["sheercold"]), "snorlax", &[]);
    assert_eq!(accuracy(&hit, "t1:p1a:sheercold:p2a:accuracy"), Some(30));
}

#[test]
fn no_guard_makes_a_one_hit_knockout_move_hit() {
    let mut machamp = set("machamp", &["fissure"]);
    machamp.ability = AbilityId::new("noguard").unwrap();
    let hit = attack_by(machamp, "snorlax", &[]);
    assert_eq!(hit.state.pokemon(TARGET).hp(), 0);
    let roll = hit
        .rolls
        .iter()
        .find(|r| r.id.to_string() == "t1:p1a:fissure:p2a:accuracy");
    assert!(roll.is_none_or(|r| !r.matters));
}
