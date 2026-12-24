//! Abilities that change an attack's damage at the end, or how many times it hits:
//! Solid Rock, Friend Guard and Parental Bond.
//!
//! Each test reads the damage calculations from the step's trace. Whether the abilities
//! act as Showdown's do is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, CalculationStep, Choices, DamageCalculation, Effect,
    EffectName, GameType, Gender, ItemId, LineKind, LogEntry, MoveId, NatureId, PlayerSpec,
    PokemonSet, Position, RegulationId, Rest, RollId, RollValue, Rolls, SideChoice, SlotChoice,
    SpeciesId, StatsTable, StepOutput, TraceEvent, step,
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

/// A turn in which everyone uses their first move, `p1a`, `p1b` and `p2b` at these
/// targets, if their moves need one.
fn turn_aimed(
    state: &BattleState,
    p1a: Option<Position>,
    p1b: Option<Position>,
    p2b: Option<Position>,
) -> StepOutput {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(p1a), slot(p1b)])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(p2b)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

/// A turn in which `p1a` uses its first move at `p2a`, and everyone else uses their
/// first move, which needs no target.
fn turn(state: &BattleState) -> StepOutput {
    turn_aimed(state, Some(Position::P2A), None, None)
}

/// The damage calculations of a turn, in order.
fn calculations(output: &StepOutput) -> Vec<&DamageCalculation> {
    output
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => Some(calculation),
            _ => None,
        })
        .collect()
}

/// The first calculation's step of this name.
fn calculation_step<'a>(output: &'a StepOutput, name: &str) -> &'a CalculationStep {
    calculations(output)[0]
        .steps
        .iter()
        .find(|step| step.name == name)
        .unwrap_or_else(|| panic!("no {name} step"))
}

fn ability(id: &str) -> Effect {
    Effect::Ability(AbilityId::new(id).unwrap())
}

/// The multiplier of a step, in 4096ths, and the effects that made it.
fn modified(output: &StepOutput, name: &str) -> (Option<u32>, Vec<Effect>) {
    let step = calculation_step(output, name);
    (step.modifier, step.effects.clone())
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

/// A calculation's step of this name.
fn step_of<'a>(calculation: &'a DamageCalculation, name: &str) -> &'a CalculationStep {
    calculation
        .steps
        .iter()
        .find(|step| step.name == name)
        .unwrap_or_else(|| panic!("no {name} step"))
}

#[test]
fn solid_rock_weakens_only_super_effective_hits() {
    let with = |moves: &[&str]| {
        turn(&started(
            [set("machamp", "honeygather", moves), plot("snorlax")],
            [set("aggron", "solidrock", &["nastyplot"]), plot("snorlax")],
        ))
    };
    let strong = with(&["closecombat"]);
    assert_eq!(
        modified(&strong, "final"),
        (Some(3072), vec![ability("solidrock")])
    );
    let resisted = with(&["bodyslam"]);
    assert_eq!(modified(&resisted, "final"), (None, Vec::new()));
}

#[test]
fn friend_guard_weakens_hits_on_its_allies_but_not_itself() {
    let state = started(
        [
            set("kangaskhan", "honeygather", &["hypervoice"]),
            plot("snorlax"),
        ],
        [
            plot("snorlax"),
            set("clefable", "friendguard", &["nastyplot"]),
        ],
    );
    let output = turn_aimed(&state, None, None, None);
    let calculations = calculations(&output);
    assert_eq!(calculations.len(), 2);
    let on_ally = step_of(calculations[0], "final");
    assert_eq!(on_ally.modifier, Some(3072));
    assert_eq!(on_ally.effects, [ability("friendguard")]);
    assert_eq!(step_of(calculations[1], "final").modifier, None);
}

#[test]
fn parental_bond_hits_twice_the_second_time_at_a_quarter() {
    let output = turn(&started(
        [
            set("kangaskhan", "parentalbond", &["bodyslam"]),
            plot("snorlax"),
        ],
        [plot("snorlax"), plot("snorlax")],
    ));
    let calculations = calculations(&output);
    assert_eq!(calculations.len(), 2);
    assert!(
        calculations[0]
            .steps
            .iter()
            .all(|step| step.name != "spread")
    );
    assert_eq!(step_of(calculations[1], "spread").modifier, Some(1024));
    let names: Vec<String> = output.rolls.iter().map(|r| r.id.to_string()).collect();
    assert!(
        names.contains(&"t1:p1a:bodyslam:p2a:hit2:damage".to_owned()),
        "{names:?}"
    );
    let count = lines(&output, LineKind::HitCount);
    assert_eq!(count.len(), 1);
    assert_eq!(count[0][1], Arg::Number(2));
}

#[test]
fn parental_bond_leaves_spread_and_multi_hit_moves_alone() {
    let state = started(
        [
            set("kangaskhan", "parentalbond", &["hypervoice"]),
            plot("snorlax"),
        ],
        [plot("snorlax"), plot("snorlax")],
    );
    let spread = turn_aimed(&state, None, None, None);
    // One calculation for each foe, once.
    assert_eq!(calculations(&spread).len(), 2);
    assert!(lines(&spread, LineKind::HitCount).is_empty());

    let multi = turn(&started(
        [
            set("kangaskhan", "parentalbond", &["doublehit"]),
            plot("snorlax"),
        ],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(calculations(&multi).len(), 2);
    assert!(
        calculations(&multi)
            .iter()
            .all(|calculation| calculation.steps.iter().all(|step| step.name != "spread"))
    );
}

fn holding(mut pokemon: PokemonSet, item: &str) -> PokemonSet {
    pokemon.item = Some(ps_engine::ItemId::new(item).unwrap());
    pokemon
}

const TARGET: ps_engine::PokemonId = ps_engine::PokemonId {
    side: ps_engine::SideId::P2,
    index: 0,
};

#[test]
fn ripen_halves_a_hit_again_after_a_resist_berry_and_says_so() {
    let with = |ability| {
        turn(&started(
            [
                set("machamp", "honeygather", &["closecombat"]),
                plot("snorlax"),
            ],
            [
                holding(set("snorlax", ability, &["nastyplot"]), "chopleberry"),
                plot("garchomp"),
            ],
        ))
    };
    let plain = with("honeygather");
    assert_eq!(
        modified(&plain, "final"),
        (
            Some(2048),
            vec![Effect::Item(ps_engine::ItemId::new("chopleberry").unwrap())]
        )
    );
    assert!(lines(&plain, LineKind::Activate).is_empty());

    let ripened = with("ripen");
    let (modifier, effects) = modified(&ripened, "final");
    assert_eq!(modifier, Some(1024));
    assert_eq!(effects.len(), 2);
    assert_eq!(effects[1], ability("ripen"));
    let activate = lines(&ripened, LineKind::Activate);
    assert_eq!(activate.len(), 1);
    assert_eq!(activate[0][1], Arg::Effect(ability("ripen")));
}

#[test]
fn ripen_doubles_what_a_sitrus_berry_heals() {
    let with = |ability| {
        let output = turn(&started(
            [
                set("machamp", "honeygather", &["drainpunch"]),
                plot("snorlax"),
            ],
            [
                holding(set("snorlax", ability, &["nastyplot"]), "sitrusberry"),
                plot("garchomp"),
            ],
        ));
        let healed = lines(&output, LineKind::Heal)
            .into_iter()
            .find(|args| matches!(&args[0], Arg::Pokemon(p) if p.looks_like == TARGET))
            .expect("the berry heals");
        let Arg::Hp(hp) = &healed[1] else { panic!() };
        (hp.hp, hp.max_hp)
    };
    let (plain, max) = with("honeygather");
    let (ripened, _) = with("ripen");
    assert_eq!(ripened - plain, max / 4);
}

#[test]
fn a_tie_between_final_modifiers_is_settled_by_its_roll() {
    // Snorlax, Snorlax and Slowbro are equally fast, so Solid Rock and Friend Guard tie,
    // and Showdown orders them at random. Life Orb, an item, comes after them.
    let state = started(
        [
            holding(set("snorlax", "honeygather", &["closecombat"]), "lifeorb"),
            plot("garchomp"),
        ],
        [
            set("snorlax", "solidrock", &["nastyplot"]),
            set("slowbro", "friendguard", &["nastyplot"]),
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
    let name: RollId = "t1:p1a:closecombat:p2a:damage-order".parse().unwrap();
    let effect = |id: &str| EffectName::new(id).unwrap();
    let order = vec![
        (Position::P2B, effect("friendguard")),
        (Position::P2A, effect("solidrock")),
    ];
    let chosen = BTreeMap::from([(name, RollValue::EffectOrder(order))]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let output = step(&state, &choices, rolls).unwrap();
    let record = output
        .rolls
        .iter()
        .find(|r| r.id == name)
        .expect("the tie is rolled");
    assert_eq!(record.options.len(), 2);
    assert!(record.chosen);
    let (_, effects) = modified(&output, "final");
    let item = Effect::Item(ItemId::new("lifeorb").unwrap());
    assert_eq!(
        effects,
        [ability("friendguard"), ability("solidrock"), item]
    );
}
