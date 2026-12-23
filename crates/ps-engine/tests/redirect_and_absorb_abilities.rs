//! Abilities that take or draw moves of a type, Volt Absorb, Lightning Rod and Storm
//! Drain, and Hustle, which trades accuracy for Attack.
//!
//! Whether they act as Showdown's do is checked against recordings of Showdown, in
//! `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, Choices, Effect, GameType, Gender,
    LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position,
    RegulationId, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput, Tag,
    TraceEvent, step,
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

/// A turn in which `p1a` uses its move `index` at `p2a`, and everyone else their first
/// move, which needs no target.
fn turn(state: &BattleState, index: u8) -> StepOutput {
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(index, Some(Position::P2A)),
            slot(0, None),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(0, None), slot(0, None)])),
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

fn ability(id: &str) -> Effect {
    Effect::Ability(AbilityId::new(id).unwrap())
}

fn from(id: &str) -> Arg {
    Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(ability(id)))))
}

const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};
const P2B: PokemonId = PokemonId {
    side: SideId::P2,
    index: 1,
};

fn lost(output: &StepOutput, id: PokemonId) -> u16 {
    let pokemon = output.state.pokemon(id);
    pokemon.stats().hp - pokemon.hp()
}

#[test]
fn volt_absorb_heals_from_electric_moves_and_is_immune_at_full_hp() {
    // Body Slam first, then Thunderbolt.
    let state = started(
        [
            set("kangaskhan", "honeygather", &["bodyslam", "thunderbolt"]),
            plot("snorlax"),
        ],
        [
            set("jolteon", "voltabsorb", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    let full = turn(&state, 1);
    assert_eq!(lost(&full, P2A), 0);
    let immune = lines(&full, LineKind::Immune);
    assert_eq!(immune.len(), 1);
    assert_eq!(immune[0][1], from("voltabsorb"));

    let hurt = turn(&state, 0);
    let before = lost(&hurt, P2A);
    assert!(before > 0);
    let healed = turn(&hurt.state, 1);
    let max = healed.state.pokemon(P2A).stats().hp;
    assert_eq!(lost(&healed, P2A), before.saturating_sub(max / 4));
    let heal = lines(&healed, LineKind::Heal);
    assert_eq!(heal.len(), 1);
    assert_eq!(heal[0][2], from("voltabsorb"));
    assert!(matches!(heal[0][3], Arg::Tag(Tag::Of, Some(_))));
}

#[test]
fn lightning_rod_draws_an_electric_move_and_raises_special_attack() {
    let state = started(
        [
            set("kangaskhan", "honeygather", &["thunderbolt"]),
            plot("snorlax"),
        ],
        [
            plot("snorlax"),
            set("raichu", "lightningrod", &["nastyplot"]),
        ],
    );
    let output = turn(&state, 0);
    assert_eq!(lost(&output, P2A), 0);
    assert_eq!(lost(&output, P2B), 0);
    let activate = lines(&output, LineKind::Activate);
    assert_eq!(activate.len(), 1);
    assert_eq!(activate[0][1], Arg::Effect(ability("lightningrod")));
    // Thunderbolt's line names Raichu, and Nasty Plot then raises it by two more.
    let moves = lines(&output, LineKind::Move);
    assert!(matches!(&moves[0][2], Arg::Pokemon(p) if p.looks_like == P2B));
    assert_eq!(output.state.pokemon(P2B).boosts().get(BoostStat::Spa), 3);
}

#[test]
fn storm_drain_draws_a_water_move_but_not_other_types() {
    let with = |moves: &[&str]| {
        let state = started(
            [set("kangaskhan", "honeygather", moves), plot("snorlax")],
            [
                plot("snorlax"),
                set("tatsugiri", "stormdrain", &["nastyplot"]),
            ],
        );
        turn(&state, 0)
    };
    let water = with(&["hydropump"]);
    assert_eq!(lines(&water, LineKind::Activate).len(), 1);
    assert_eq!(water.state.pokemon(P2B).boosts().get(BoostStat::Spa), 3);
    let normal = with(&["bodyslam"]);
    assert!(lines(&normal, LineKind::Activate).is_empty());
    assert!(lost(&normal, P2A) > 0);
}

#[test]
fn hustle_raises_attack_and_lowers_physical_accuracy() {
    let with = |moves: &[&str]| {
        let state = started(
            [set("kangaskhan", "hustle", moves), plot("snorlax")],
            [plot("snorlax"), plot("snorlax")],
        );
        turn(&state, 0)
    };
    let odds = |output: &StepOutput, id: &str| {
        let name = format!("t1:p1a:{id}:p2a:accuracy");
        output
            .rolls
            .iter()
            .find(|roll| roll.id.to_string() == name)
            .map(|roll| roll.options[0].odds.numerator)
            .unwrap()
    };
    let physical = with(&["stoneedge"]);
    // 80 × 3277/4096 = 64.0.
    assert_eq!(odds(&physical, "stoneedge"), 64);
    let attack = physical
        .trace
        .iter()
        .find_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => calculation
                .steps
                .iter()
                .find(|step| step.name == "attack")
                .cloned(),
            _ => None,
        })
        .unwrap();
    // Hustle changes the stat itself, so no multiplier is chained.
    assert_eq!(attack.modifier, None);
    assert_eq!(attack.to, (attack.from.unwrap() * 6144 + 2047) / 4096);
    assert_eq!(attack.effects, [ability("hustle")]);
    let special = with(&["focusblast"]);
    assert_eq!(odds(&special, "focusblast"), 70);
}

#[test]
fn hustle_changes_attack_before_other_effects_chain_theirs() {
    // Thick Fat halves the Attack of a Fire move. Showdown applies Hustle's ×1.5 to the
    // stat straight away, then the chain: Attack 101 becomes 151, then 75. Chaining both
    // would give ×0.75 and 76.
    let mut sylveon = set("sylveon", "hustle", &["firepunch"]);
    sylveon.stat_points.atk = 16;
    let state = started(
        [sylveon, plot("snorlax")],
        [set("snorlax", "thickfat", &["nastyplot"]), plot("garchomp")],
    );
    let output = turn(&state, 0);
    let steps = output
        .trace
        .iter()
        .find_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => Some(calculation.steps.clone()),
            _ => None,
        })
        .unwrap();
    let stat = steps
        .iter()
        .find(|step| step.name == "attack-stat")
        .unwrap()
        .to;
    assert_eq!(stat, 101);
    let attack = steps.iter().find(|step| step.name == "attack").unwrap();
    assert_eq!(attack.to, 75);
    assert_eq!(attack.effects, [ability("hustle"), ability("thickfat")]);
}

#[test]
fn lightning_rod_draws_a_move_aimed_at_a_partner_that_fainted() {
    // Raichu goes first, then Machamp knocks out Aggron, and Snorlax's Thunderbolt,
    // aimed at Aggron, is drawn to Raichu instead of failing.
    let state = started(
        [
            set("snorlax", "honeygather", &["thunderbolt"]),
            plot("aggron"),
        ],
        [
            set("machamp", "honeygather", &["closecombat"]),
            set("raichu", "lightningrod", &["nastyplot"]),
        ],
    );
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(Some(Position::P1B)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            slot(Some(Position::P1B)),
            slot(None),
        ])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let aggron = PokemonId {
        side: SideId::P1,
        index: 1,
    };
    assert_eq!(output.state.pokemon(aggron).hp(), 0);
    let activate = lines(&output, LineKind::Activate);
    assert_eq!(activate.len(), 1);
    assert_eq!(activate[0][1], Arg::Effect(ability("lightningrod")));
    assert!(matches!(&activate[0][0], Arg::Pokemon(p) if p.looks_like == P2B));
    // Nasty Plot's two, and one more from Lightning Rod.
    assert_eq!(output.state.pokemon(P2B).boosts().get(BoostStat::Spa), 3);
}

#[test]
fn psychic_terrain_stops_a_move_before_volt_absorb_would() {
    let state = started(
        [
            set("kangaskhan", "prankster", &["thunderwave"]),
            set("indeedee", "psychicsurge", &["nastyplot"]),
        ],
        [
            set("jolteon", "voltabsorb", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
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
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let terrain = Arg::Effect(Effect::Move(MoveId::new("psychicterrain").unwrap()));
    let lines: Vec<_> = output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { .. } => None,
        })
        .collect();
    assert!(
        lines
            .iter()
            .any(|line| line.kind == LineKind::Activate && line.args[1] == terrain)
    );
    // Volt Absorb didn't get to act.
    assert!(lines.iter().all(|line| line.kind != LineKind::Immune));
}

#[test]
fn of_two_lightning_rods_the_faster_draws_the_move() {
    // Thunderbolt is aimed at Snorlax, whose Lightning Rod would keep it, but Raichu's is
    // faster and draws it.
    let state = started(
        [
            set("kangaskhan", "honeygather", &["thunderbolt"]),
            plot("snorlax"),
        ],
        [
            set("snorlax", "lightningrod", &["nastyplot"]),
            set("raichu", "lightningrod", &["nastyplot"]),
        ],
    );
    let output = turn(&state, 0);
    let activate = lines(&output, LineKind::Activate);
    assert_eq!(activate.len(), 1);
    assert!(matches!(&activate[0][0], Arg::Pokemon(p) if p.looks_like == P2B));
    assert_eq!(output.state.pokemon(P2B).boosts().get(BoostStat::Spa), 3);
    assert_eq!(output.state.pokemon(P2A).boosts().get(BoostStat::Spa), 2);
}
