//! Protect and Endure: Protect stops moves that reach its user this turn, Endure leaves
//! its user 1 HP, and using either again straight after rolls against the counter's odds,
//! which they share. Psychic Terrain, which stops moves in the same step as Protect,
//! stops a priority move only at a grounded foe.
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

#[test]
fn the_counter_triples_up_to_729_and_endure_shares_it() {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["protect", "endure"]),
            snorlax(&["nastyplot"]),
        ],
        vec![snorlax(&["bodyslam"]), snorlax(&["nastyplot"])],
    );
    let slot = |index| SlotChoice::Move {
        index,
        target: None,
        mega: false,
    };
    let mut state = turn(&state, &[]).state;
    let mut odds = Vec::new();
    for turn_number in 2..=8_u32 {
        // Alternate Protect and Endure: they share the counter.
        let (index, id) = if turn_number % 2 == 0 {
            (1, "endure")
        } else {
            (0, "protect")
        };
        let name = format!("t{turn_number}:p1a:{id}:works");
        let chosen = BTreeMap::from([(name.parse::<RollId>().unwrap(), RollValue::Happens(true))]);
        let choices = Choices {
            p1: Some(SideChoice::Slots(vec![slot(index), aimed(None)])),
            p2: Some(SideChoice::Slots(vec![
                aimed(Some(Position::P1A)),
                aimed(None),
            ])),
        };
        let rolls = Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        };
        let output = step(&state, &choices, rolls).unwrap();
        let roll = output
            .rolls
            .iter()
            .find(|roll| roll.id.to_string() == name)
            .unwrap();
        odds.push(roll.options[0].odds.denominator);
        state = output.state;
    }
    assert_eq!(odds, [3, 9, 27, 81, 243, 729, 729]);
}

#[test]
fn psychic_terrain_stops_a_priority_move_at_a_grounded_foe_only() {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["quickattack"]),
            set("indeedee", "psychicsurge", &["nastyplot"]),
        ],
        vec![
            snorlax(&["nastyplot"]),
            set("dragonite", "honeygather", &["nastyplot"]),
        ],
    );
    let at = |target| Choices {
        p1: Some(SideChoice::Slots(vec![aimed(Some(target)), aimed(None)])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let grounded = step(&state, &at(Position::P2A), Rolls::likeliest()).unwrap();
    let terrain = Arg::Effect(Effect::Move(MoveId::new("psychicterrain").unwrap()));
    let activate = lines(&grounded)
        .into_iter()
        .find(|line| line.kind == LineKind::Activate)
        .unwrap();
    assert_eq!(activate.args[1], terrain);
    assert!(!kinds(&grounded).contains(&LineKind::Damage));
    // Dragonite flies, so the move reaches it, with a hint.
    let flying = step(&state, &at(Position::P2B), Rolls::likeliest()).unwrap();
    let kinds = kinds(&flying);
    assert!(kinds.contains(&LineKind::Hint));
    assert!(kinds.contains(&LineKind::Damage));
    assert!(!kinds.contains(&LineKind::Activate));
}

#[test]
fn feint_breaks_protect_and_ends_the_counter() {
    let state = started(
        vec![
            set("pikachu", "honeygather", &["protect"]),
            snorlax(&["nastyplot"]),
        ],
        vec![
            set("floette", "honeygather", &["feint"]),
            snorlax(&["nastyplot"]),
        ],
    );
    // Protect goes first (priority 4), then Feint (2) breaks it and hits.
    let output = turn(&state, &[]);
    assert!(output.state.pokemon(P1A).hp() < state.pokemon(P1A).hp());
    let feint = Arg::Effect(Effect::Move(MoveId::new("feint").unwrap()));
    let activate = lines(&output)
        .into_iter()
        .find(|line| line.kind == LineKind::Activate)
        .unwrap();
    assert_eq!(activate.args[1], feint);
    assert_eq!(activate.args.len(), 2);
    // The counter is gone, so Protect next turn works without a roll.
    let next = turn(&output.state, &[]);
    assert!(
        !next
            .rolls
            .iter()
            .any(|roll| roll.id.to_string().ends_with(":works"))
    );
}
