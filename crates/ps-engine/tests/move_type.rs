//! What changes a move's type or its effectiveness: the abilities that turn Normal moves
//! into another type, Liquid Voice, Aura Wheel, Freeze-Dry and Flying Press, and Storm
//! Drain drawing a move whose type Liquid Voice changed.
//!
//! Whether they act as Showdown's do is checked against recordings of Showdown, in
//! `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, CalculationStep, Choices, Effect, GameType,
    Gender, LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position,
    RegulationId, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput,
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

/// A doubles battle at its first turn, with these leads.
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

/// A turn in which `p1a` uses its first move at `p2a`, and everyone else their first
/// move, which needs no target.
fn turn(state: &BattleState) -> StepOutput {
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
    step(state, &choices, Rolls::likeliest()).unwrap()
}

/// `p1a`'s first move at `p2a`, with Snorlax using Nasty Plot beside each.
fn used(user: PokemonSet, target: PokemonSet) -> StepOutput {
    turn(&started([user, plot("snorlax")], [target, plot("snorlax")]))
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

/// The first damage calculation's step of this name.
fn calculation_step(output: &StepOutput, name: &str) -> CalculationStep {
    output
        .trace
        .iter()
        .find_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => calculation
                .steps
                .iter()
                .find(|step| step.name == name)
                .cloned(),
            _ => None,
        })
        .unwrap()
}

fn ability(id: &str) -> Effect {
    Effect::Ability(AbilityId::new(id).unwrap())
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
fn pixilate_makes_a_normal_move_fairy_and_powers_it_up() {
    // Quick Attack, now Fairy, is super effective against Dragon, with the same-type
    // bonus for Sylveon, and 40 × 4915/4096 = 48 power.
    let output = used(
        set("sylveon", "pixilate", &["quickattack"]),
        plot("garchomp"),
    );
    assert_eq!(lines(&output, LineKind::SuperEffective).len(), 1);
    let power = calculation_step(&output, "base-power");
    assert_eq!(power.to, 48);
    assert_eq!(power.modifier, Some(4915));
    assert_eq!(power.effects, [ability("pixilate")]);
    assert_eq!(calculation_step(&output, "stab").modifier, Some(6144));
}

#[test]
fn an_ate_ability_leaves_other_types_alone() {
    let output = used(set("sylveon", "pixilate", &["psychic"]), plot("snorlax"));
    let pixilate = output.trace.iter().any(|event| match event {
        TraceEvent::Damage { calculation, .. } => calculation
            .steps
            .iter()
            .any(|step| step.effects.contains(&ability("pixilate"))),
        _ => false,
    });
    assert!(!pixilate);
    assert_eq!(calculation_step(&output, "type").stage, Some(0));
}

#[test]
fn refrigerate_makes_a_normal_move_ice() {
    let output = used(
        set("glalie", "refrigerate", &["bodyslam"]),
        plot("garchomp"),
    );
    // Ice against Dragon and Ground: four times.
    assert_eq!(calculation_step(&output, "type").stage, Some(2));
}

#[test]
fn liquid_voice_makes_a_sound_move_water_which_storm_drain_draws() {
    let state = |ability: &str| {
        started(
            [set("primarina", ability, &["bugbuzz"]), plot("snorlax")],
            [
                plot("snorlax"),
                set("tatsugiri", "stormdrain", &["nastyplot"]),
            ],
        )
    };
    let drawn = turn(&state("liquidvoice"));
    assert_eq!(lost(&drawn, P2A), 0);
    assert_eq!(lost(&drawn, P2B), 0);
    let activate = lines(&drawn, LineKind::Activate);
    assert_eq!(activate.len(), 1);
    assert_eq!(activate[0][1], Arg::Effect(ability("stormdrain")));
    let moves = lines(&drawn, LineKind::Move);
    assert!(matches!(&moves[0][2], Arg::Pokemon(p) if p.looks_like == P2B));
    assert_eq!(drawn.state.pokemon(P2B).boosts().get(BoostStat::Spa), 3);

    let not_drawn = turn(&state("torrent"));
    assert!(lines(&not_drawn, LineKind::Activate).is_empty());
    assert!(lost(&not_drawn, P2A) > 0);
}

#[test]
fn aura_wheel_fails_for_anyone_but_morpeko() {
    let output = used(set("raichu", "static", &["aurawheel"]), plot("snorlax"));
    let fail = lines(&output, LineKind::Fail);
    assert_eq!(fail.len(), 1);
    assert_eq!(
        fail[0][1],
        Arg::Effect(Effect::Move(MoveId::new("aurawheel").unwrap()))
    );
    assert_eq!(lost(&output, P2A), 0);
}

#[test]
fn freeze_dry_is_super_effective_against_water() {
    let vaporeon = used(
        set("glaceon", "snowcloak", &["freezedry"]),
        plot("vaporeon"),
    );
    assert_eq!(calculation_step(&vaporeon, "type").stage, Some(1));
    // Water and Ground: super effective against both.
    let swampert = used(
        set("glaceon", "snowcloak", &["freezedry"]),
        plot("swampert"),
    );
    assert_eq!(calculation_step(&swampert, "type").stage, Some(2));
}

#[test]
fn flying_press_adds_flying_effectiveness_to_fighting() {
    // Against Grass and Poison, Fighting is resisted and Flying super effective: neutral.
    let venusaur = used(
        set("hawlucha", "limber", &["flyingpress"]),
        plot("venusaur"),
    );
    assert_eq!(calculation_step(&venusaur, "type").stage, Some(0));
    // Against Normal, Fighting is super effective and Flying neutral.
    let snorlax = used(set("hawlucha", "limber", &["flyingpress"]), plot("snorlax"));
    assert_eq!(calculation_step(&snorlax, "type").stage, Some(1));
    // Only Fighting decides immunity, so a Ghost type is immune.
    let gengar = used(set("hawlucha", "limber", &["flyingpress"]), plot("gengar"));
    assert_eq!(lost(&gengar, P2A), 0);
    assert_eq!(lines(&gengar, LineKind::Immune).len(), 1);
}
