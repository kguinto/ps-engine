//! Poison and freeze, and the effects that give them or end them: Poison Powder,
//! Corrosion, Tri Attack, Scald and Fire attacks.
//!
//! These check the engine's own rules and the names of its rolls. Whether it plays them as
//! Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, Line, LineKind, LogEntry, MoveId,
    NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollId, RollValue,
    Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StatusId, StepOutput, Tag, step,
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

/// A battle at its first turn, with these four leads, and a Snorlax in reserve on each
/// side.
fn started(leads: [PokemonSet; 4]) -> BattleState {
    let [p1a, p1b, p2a, p2b] = leads;
    let reserve = || set("snorlax", "honeygather", &["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [
            player("Red", vec![p1a, p1b, reserve()]),
            player("Blue", vec![p2a, p2b, reserve()]),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = || Some(SideChoice::Team(vec![0, 1, 2]));
    let teams = Choices {
        p1: teams(),
        p2: teams(),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

fn plot(species: &str) -> PokemonSet {
    set(species, "honeygather", &["nastyplot"])
}

/// Everyone uses their first move, `p1a` at `p2a` and `p2a` at `p1a`, with these rolls
/// chosen by name and the rest the likeliest.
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
    let aimed = |user: PokemonId, target| {
        let moves = state.pokemon(user).moves();
        let id = moves[0].id.as_str();
        let needs = !matches!(id, "nastyplot" | "rest" | "safeguard");
        slot(needs.then_some(target))
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(P1A, Position::P2A),
            aimed(P1B, Position::P2A),
        ])),
        p2: Some(SideChoice::Slots(vec![
            aimed(P2A, Position::P1A),
            aimed(P2B, Position::P1A),
        ])),
    };
    step(state, &choices, rolls).unwrap()
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const P1B: PokemonId = PokemonId {
    side: SideId::P1,
    index: 1,
};
const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};
const P2B: PokemonId = PokemonId {
    side: SideId::P2,
    index: 1,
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

fn names(output: &StepOutput) -> Vec<String> {
    output.rolls.iter().map(|r| r.id.to_string()).collect()
}

fn hp(state: &BattleState, id: PokemonId) -> u16 {
    state.pokemon(id).hp()
}

/// Porygon-Z's Tri Attack freezes `p2a`.
const FREEZE: [(&str, RollValue); 2] = [
    ("t1:p1a:triattack:p2a:effect", RollValue::Happens(true)),
    (
        "t1:p1a:triattack:p2a:status",
        RollValue::Pick(ps_engine::Pick::Status(StatusId::Frz)),
    ),
];

/// Whether a line names `who` first.
fn about(line: &Line, who: PokemonId) -> bool {
    matches!(&line.args[0], Arg::Pokemon(p) if p.id == who)
}

#[test]
fn poison_powder_poisons_and_poison_hurts_an_eighth() {
    let state = started([
        set("venusaur", "honeygather", &["poisonpowder"]),
        plot("milotic"),
        plot("snorlax"),
        plot("garchomp"),
    ]);
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), Some(StatusId::Psn));
    let max = output.state.pokemon(P2A).stats().hp;
    assert_eq!(hp(&output.state, P2A), max - max / 8);
    let second = play(&output.state, &[]);
    // It fails on a Pokémon that's poisoned already, and poison doesn't grow.
    let failed = lines(&second, LineKind::Fail);
    assert_eq!(failed.len(), 1);
    assert_eq!(hp(&second.state, P2A), max - 2 * (max / 8));
}

#[test]
fn corrosion_poisons_a_steel_type() {
    let leads = |ability| {
        [
            set("salazzle", ability, &["poisonpowder"]),
            plot("milotic"),
            plot("metagross"),
            plot("garchomp"),
        ]
    };
    let output = play(&started(leads("corrosion")), &[]);
    assert_eq!(output.state.pokemon(P2A).status(), Some(StatusId::Psn));
    let output = play(&started(leads("honeygather")), &[]);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    assert_eq!(lines(&output, LineKind::Immune).len(), 1);
}

#[test]
fn freeze_stops_moves_for_at_most_three_tries() {
    let state = started([
        set("porygonz", "honeygather", &["triattack"]),
        plot("milotic"),
        // Slower than Porygon-Z, so it's frozen before it moves.
        plot("snorlax"),
        plot("garchomp"),
    ]);
    let first = play(&state, &FREEZE);
    assert_eq!(first.state.pokemon(P2A).status(), Some(StatusId::Frz));
    assert!(names(&first).contains(&"t1:p2a:frz:thaw".to_owned()));
    let cant = lines(&first, LineKind::Cant);
    assert!(cant.len() == 1 && about(&cant[0], P2A));
    let second = play(&first.state, &[]);
    assert!(names(&second).contains(&"t2:p2a:frz:thaw".to_owned()));
    assert_eq!(lines(&second, LineKind::Cant).len(), 1);
    // The third try thaws it without a roll, and it moves.
    let third = play(&second.state, &[]);
    assert!(!names(&third).iter().any(|name| name.ends_with(":frz:thaw")));
    assert_eq!(third.state.pokemon(P2A).status(), None);
    assert!(lines(&third, LineKind::Cant).is_empty());
    let cured = lines(&third, LineKind::CureStatus);
    assert!(cured.len() == 1 && cured[0].args.contains(&Arg::Tag(Tag::Msg, None)));

    // The roll can thaw it sooner.
    let thawed = [
        FREEZE[0].clone(),
        FREEZE[1].clone(),
        ("t1:p2a:frz:thaw", RollValue::Happens(true)),
    ];
    let first = play(&state, &thawed);
    assert_eq!(first.state.pokemon(P2A).status(), None);
    assert!(lines(&first, LineKind::Cant).is_empty());
}

#[test]
fn a_frozen_pokemon_using_scald_thaws_itself() {
    let state = started([
        set("porygonz", "honeygather", &["triattack"]),
        plot("milotic"),
        set("milotic", "honeygather", &["scald"]),
        plot("garchomp"),
    ]);
    let output = play(&state, &FREEZE);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    assert!(
        !names(&output)
            .iter()
            .any(|name| name.ends_with(":frz:thaw"))
    );
    let cured = lines(&output, LineKind::CureStatus);
    assert_eq!(cured.len(), 1);
    assert!(matches!(
        cured[0].args.last(),
        Some(Arg::Tag(Tag::From, Some(_)))
    ));
}

#[test]
fn a_fire_attack_or_scald_thaws_its_target() {
    // Charizard is faster than Porygon-Z, so it thaws Snorlax in the second turn; Milotic
    // is slower, so in the first.
    for (species, attack) in [("charizard", "flamethrower"), ("milotic", "scald")] {
        let state = started([
            set("porygonz", "honeygather", &["triattack"]),
            set(species, "honeygather", &[attack]),
            plot("snorlax"),
            plot("garchomp"),
        ]);
        let first = play(&state, &FREEZE);
        let second = play(&first.state, &[]);
        assert_eq!(second.state.pokemon(P2A).status(), None, "{attack}");
        let mut cured = lines(&first, LineKind::CureStatus);
        cured.extend(lines(&second, LineKind::CureStatus));
        assert!(cured.len() == 1 && about(&cured[0], P2A), "{attack}");
        assert!(
            cured[0].args.contains(&Arg::Tag(Tag::Msg, None)),
            "{attack}"
        );
    }
}
