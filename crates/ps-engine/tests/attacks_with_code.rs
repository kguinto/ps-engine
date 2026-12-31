//! Attacks with code of their own: Steel Beam's cost to its user, Pollen Puff healing an
//! ally, Super Fang halving its target's HP, Thunder's accuracy in rain and sun and Tri
//! Attack's random status, Throat Chop stopping sound moves, and Feint, whose breaking
//! of protection is in Showdown's battle engine.
//!
//! These check the engine's own rules and the names of its rolls. Whether it attacks
//! as Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::conditions::ThroatChop;
use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, ConditionId, Effect, GameType, Gender,
    ItemId, Line, LineKind, LogEntry, MoveId, NatureId, Pick, PlayerSpec, PokemonId, PokemonSet,
    Position, RegulationId, Rest, RollId, RollValue, Rolls, SideChoice, SideId, SlotChoice,
    SpeciesId, StatsTable, StatusId, StepError, StepOutput, Tag, step,
};

fn set(species: &str, moves: &[&str]) -> PokemonSet {
    with_ability(species, "honeygather", moves)
}

fn with_ability(species: &str, ability: &str, moves: &[&str]) -> PokemonSet {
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

fn snorlax() -> PokemonSet {
    set("snorlax", &["nastyplot"])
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
        game_type: GameType::Doubles,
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

/// A turn in which each Pokémon uses its first move, at these targets, with these
/// rolls chosen by name and the rest the likeliest.
fn play(
    state: &BattleState,
    targets: [[Option<Position>; 2]; 2],
    chosen: &[(&str, RollValue)],
) -> Result<StepOutput, StepError> {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let side = |[a, b]: [Option<Position>; 2]| Some(SideChoice::Slots(vec![aimed(a), aimed(b)]));
    let choices = Choices {
        p1: side(targets[0]),
        p2: side(targets[1]),
    };
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(state, &choices, rolls).map_err(|stopped| stopped.error)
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

fn names(output: &StepOutput) -> Vec<String> {
    output
        .rolls
        .iter()
        .map(|roll| roll.id.to_string())
        .collect()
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

const AT_P2A: [[Option<Position>; 2]; 2] = [[Some(Position::P2A), None], [None, None]];

#[test]
fn steel_beam_costs_half_its_users_hp_whether_it_hits_or_misses() {
    let state = started(
        vec![set("aggron", &["steelbeam"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let max = state.pokemon(P1A).stats().hp;
    let steel_beam = Effect::Condition(ConditionId::new("steelbeam").unwrap());
    let from = Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(steel_beam))));
    for hits in [true, false] {
        let accuracy = ("t1:p1a:steelbeam:p2a:accuracy", RollValue::Happens(hits));
        let turn = play(&state, AT_P2A, &[accuracy]).unwrap();
        assert_eq!(
            turn.state.pokemon(P1A).hp(),
            max - max.div_ceil(2),
            "hits: {hits}"
        );
        let damage = lines(&turn, LineKind::Damage);
        let cost = damage.last().unwrap();
        assert!(matches!(&cost.args[0], Arg::Pokemon(p) if p.id == P1A));
        assert_eq!(cost.args[2], from);
        assert_eq!(turn.state.pokemon(P2A).hp() < state.pokemon(P2A).hp(), hits);
    }
}

#[test]
fn pollen_puff_heals_an_ally_by_half_and_rolls_nothing_for_damage() {
    let state = started(
        vec![set("vileplume", &["pollenpuff"]), snorlax()],
        vec![set("pawmot", &["superfang"]), snorlax()],
    );
    let targets = [[Some(Position::P1B), None], [Some(Position::P1B), None]];
    let turn = play(&state, targets, &[]).unwrap();
    // Super Fang took half, and Pollen Puff gave half back.
    let max = state.pokemon(P1B).stats().hp;
    let after_fang = max - max / 2;
    assert_eq!(
        turn.state.pokemon(P1B).hp(),
        (after_fang + max / 2).min(max)
    );
    assert_eq!(lines(&turn, LineKind::Heal).len(), 1);
    let rolls = names(&turn);
    assert!(rolls.contains(&"t1:p1a:pollenpuff:p1b:accuracy".to_owned()));
    assert!(
        !rolls
            .iter()
            .any(|name| name.starts_with("t1:p1a:pollenpuff:p1b:crit"))
    );
    assert!(
        !rolls
            .iter()
            .any(|name| name.starts_with("t1:p1a:pollenpuff:p1b:damage"))
    );
    // Super Fang rolls only its accuracy.
    assert!(
        !rolls
            .iter()
            .any(|name| name.starts_with("t1:p2a:superfang:p1b:damage"))
    );
    assert_eq!(lines(&turn, LineKind::Damage).len(), 1);
}

#[test]
fn pollen_puff_does_nothing_to_an_ally_at_full_hp_and_hurts_a_foe() {
    let state = started(
        vec![set("vileplume", &["pollenpuff"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let at_ally = [[Some(Position::P1B), None], [None, None]];
    let turn = play(&state, at_ally, &[]).unwrap();
    assert!(lines(&turn, LineKind::Heal).is_empty());
    assert!(lines(&turn, LineKind::Fail).is_empty());
    assert!(lines(&turn, LineKind::Damage).is_empty());

    let turn = play(&state, AT_P2A, &[]).unwrap();
    assert!(turn.state.pokemon(P2A).hp() < state.pokemon(P2A).hp());
}

#[test]
fn tri_attack_picks_a_status_when_its_chance_comes_up() {
    let state = started(
        vec![set("porygonz", &["triattack"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let effect = ("t1:p1a:triattack:p2a:effect", RollValue::Happens(true));
    let status = |status| {
        (
            "t1:p1a:triattack:p2a:status",
            RollValue::Pick(Pick::Status(status)),
        )
    };
    let turn = play(&state, AT_P2A, &[effect.clone(), status(StatusId::Par)]).unwrap();
    assert_eq!(turn.state.pokemon(P2A).status(), Some(StatusId::Par));
    let picked = turn
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == "t1:p1a:triattack:p2a:status")
        .unwrap();
    assert_eq!(picked.options.len(), 3);

    let turn = play(&state, AT_P2A, &[effect.clone(), status(StatusId::Brn)]).unwrap();
    assert_eq!(turn.state.pokemon(P2A).status(), Some(StatusId::Brn));
    let turn = play(&state, AT_P2A, &[effect.clone(), status(StatusId::Frz)]).unwrap();
    assert_eq!(turn.state.pokemon(P2A).status(), Some(StatusId::Frz));

    // Usually its chance doesn't come up, and nothing is picked.
    let turn = play(&state, AT_P2A, &[]).unwrap();
    assert_eq!(turn.state.pokemon(P2A).status(), None);
    assert!(!names(&turn).iter().any(|name| name.ends_with(":status")));
}

#[test]
fn super_fang_takes_half_its_targets_hp_rounded_down() {
    let state = started(
        vec![set("pawmot", &["superfang"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let hp = state.pokemon(P2A).hp();
    let turn = play(&state, AT_P2A, &[]).unwrap();
    assert_eq!(turn.state.pokemon(P2A).hp(), hp - hp / 2);
    let rolls = names(&turn);
    assert!(
        !rolls
            .iter()
            .any(|name| name.contains(":superfang:p2a:crit"))
    );
}

#[test]
fn thunder_cant_miss_in_rain_and_hits_half_the_time_in_sun() {
    let odds = |partner: &str| {
        let state = started(
            vec![
                set("ampharos", &["thunder"]),
                with_ability("snorlax", partner, &["nastyplot"]),
            ],
            vec![snorlax(), snorlax()],
        );
        let turn = play(&state, AT_P2A, &[]).unwrap();
        turn.rolls
            .iter()
            .find(|roll| roll.id.to_string() == "t1:p1a:thunder:p2a:accuracy")
            .map(|roll| roll.options[0].odds.numerator)
    };
    assert_eq!(odds("honeygather"), Some(70));
    assert_eq!(odds("drizzle"), None);
    assert_eq!(odds("drought"), Some(50));
}

#[test]
fn feint_hits_with_nothing_to_break() {
    let state = started(
        vec![set("floette", &["feint"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let turn = play(&state, AT_P2A, &[]).unwrap();
    assert!(turn.state.pokemon(P2A).hp() < state.pokemon(P2A).hp());
    assert!(lines(&turn, LineKind::Activate).is_empty());
}

#[test]
fn super_fang_doesnt_affect_a_ghost_type() {
    let state = started(
        vec![set("pawmot", &["superfang"]), snorlax()],
        vec![set("gengar", &["nastyplot"]), snorlax()],
    );
    let turn = play(&state, AT_P2A, &[]).unwrap();
    assert_eq!(turn.state.pokemon(P2A).hp(), state.pokemon(P2A).hp());
    assert_eq!(lines(&turn, LineKind::Immune).len(), 1);
    assert!(!names(&turn).iter().any(|name| name.contains(":superfang:")));
}

#[test]
fn throat_chop_stops_and_disables_sound_moves_until_the_end_of_the_next_turn() {
    let state = started(
        vec![set("weavile", &["throatchop"]), snorlax()],
        vec![set("noivern", &["hypervoice", "dragonpulse"]), snorlax()],
    );
    // Noivern chose Hyper Voice before it was hit: it's stopped, without taking PP.
    let turn = play(&state, AT_P2A, &[]).unwrap();
    let cant = lines(&turn, LineKind::Cant);
    assert_eq!(cant.len(), 1);
    assert!(matches!(&cant[0].args[0], Arg::Pokemon(p) if p.id == P2A));
    let noivern = turn.state.pokemon(P2A);
    assert_eq!(noivern.moves()[0].pp, noivern.moves()[0].max_pp);
    let chop = noivern.volatiles().entry::<ThroatChop>().unwrap();
    assert_eq!(chop.duration(), Some(1));
    // Hyper Voice is disabled for the next turn, in sight; Dragon Pulse isn't.
    assert!(noivern.moves()[0].disabled && !noivern.moves()[0].hidden);
    assert!(!noivern.moves()[1].disabled);

    let move_at = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            move_at(0, Some(Position::P2A)),
            move_at(0, None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            move_at(1, Some(Position::P1B)),
            move_at(0, None),
        ])),
    };
    let next = step(&turn.state, &choices, Rolls::likeliest()).unwrap();
    // Hit again, it doesn't start again, and it ends as planned, saying so.
    assert!(lines(&next, LineKind::VolatileStart).is_empty());
    let end = lines(&next, LineKind::VolatileEnd);
    assert_eq!(end.len(), 1);
    assert!(matches!(&end[0].args[0], Arg::Pokemon(p) if p.id == P2A));
    let noivern = next.state.pokemon(P2A);
    assert!(noivern.volatiles().get::<ThroatChop>().is_none());
    assert!(!noivern.moves()[0].disabled);
}

#[test]
fn explosion_makes_its_user_faint_before_it_hits_and_faints_first() {
    let state = started(
        vec![set("snorlax", &["explosion"]), snorlax(), snorlax()],
        vec![
            set("gengar", &["nastyplot"]),
            set("pawmot", &["nastyplot"]),
            snorlax(),
        ],
    );
    let turn = play(&state, [[None, None], [None, None]], &[]).unwrap();
    assert_eq!(turn.state.pokemon(P1A).hp(), 0);
    // Gengar is immune; Pawmot and the user's partner are hit.
    assert!(turn.state.pokemon(P1B).hp() < state.pokemon(P1B).hp());
    let faints = lines(&turn, LineKind::Faint);
    assert!(matches!(&faints[0].args[0], Arg::Pokemon(p) if p.id == P1A));
}

#[test]
fn triple_axel_checks_accuracy_before_each_later_hit_and_stops_at_a_miss() {
    let state = started(
        vec![set("weavile", &["tripleaxel"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let all = play(&state, AT_P2A, &[]).unwrap();
    let rolls = names(&all);
    for name in [
        "t1:p1a:tripleaxel:p2a:accuracy",
        "t1:p1a:tripleaxel:p2a:hit2:accuracy",
        "t1:p1a:tripleaxel:p2a:hit3:accuracy",
    ] {
        assert!(rolls.contains(&name.to_owned()), "{name}");
    }
    let count = |turn: &StepOutput| lines(turn, LineKind::HitCount)[0].args[1].clone();
    assert_eq!(count(&all), Arg::Number(3));
    let miss = (
        "t1:p1a:tripleaxel:p2a:hit2:accuracy",
        RollValue::Happens(false),
    );
    let one = play(&state, AT_P2A, &[miss]).unwrap();
    assert_eq!(count(&one), Arg::Number(1));
    assert!(lines(&one, LineKind::Miss).is_empty());
    // Its power grows with each hit: 20, then 40 and 60 make up the rest.
    let first = state.pokemon(P2A).hp() - one.state.pokemon(P2A).hp();
    let total = state.pokemon(P2A).hp() - all.state.pokemon(P2A).hp();
    assert!(total > first * 4, "{first} then {total}");
}

#[test]
fn population_bomb_checks_accuracy_before_each_later_hit() {
    let state = started(
        vec![set("maushold", &["populationbomb"]), snorlax()],
        vec![snorlax(), snorlax()],
    );
    let count = |turn: &StepOutput| lines(turn, LineKind::HitCount)[0].args[1].clone();
    let all = play(&state, AT_P2A, &[]).unwrap();
    assert_eq!(count(&all), Arg::Number(10));
    let rolls = names(&all);
    assert!(rolls.contains(&"t1:p1a:populationbomb:p2a:hit10:accuracy".to_owned()));
    let miss = (
        "t1:p1a:populationbomb:p2a:hit5:accuracy",
        RollValue::Happens(false),
    );
    let four = play(&state, AT_P2A, &[miss]).unwrap();
    assert_eq!(count(&four), Arg::Number(4));
    assert!(lines(&four, LineKind::Miss).is_empty());
}

#[test]
fn keen_eye_ignores_evasion_for_later_hits_too() {
    // Snorlax's evasion is raised by Double Team before Triple Axel; Keen Eye ignores it,
    // so each later hit's accuracy stays at 90.
    let odds = |ability: &str| {
        let state = started(
            vec![with_ability("weavile", ability, &["tripleaxel"]), snorlax()],
            vec![set("snorlax", &["doubleteam"]), snorlax()],
        );
        let turn = play(&state, AT_P2A, &[]).unwrap();
        let second = play(&turn.state, AT_P2A, &[]).unwrap();
        second
            .rolls
            .iter()
            .find(|roll| roll.id.to_string() == "t2:p1a:tripleaxel:p2a:hit2:accuracy")
            .map(|roll| roll.options[0].odds.numerator)
    };
    assert_eq!(odds("keeneye"), Some(90));
    assert_eq!(odds("honeygather"), Some(68));
}

#[test]
fn an_effect_changes_a_later_hits_accuracy_only_when_the_stages_leave_it_whole() {
    // Snorlax holds Bright Powder, and raises its evasion with Double Team on the second
    // turn. Showdown's event runner applies Bright Powder's multiplier only to a whole
    // number: 90 becomes 81, but 90 divided by 4/3 stays 67.5, rounded up to 68.
    let mut powdered = set("snorlax", &["doubleteam"]);
    powdered.item = Some(ItemId::new("brightpowder").unwrap());
    let state = started(
        vec![set("weavile", &["tripleaxel"]), snorlax()],
        vec![powdered, snorlax()],
    );
    let odds = |turn: &StepOutput, name: &str| {
        turn.rolls
            .iter()
            .find(|roll| roll.id.to_string() == name)
            .map(|roll| roll.options[0].odds.numerator)
    };
    let first = play(&state, AT_P2A, &[]).unwrap();
    assert_eq!(
        odds(&first, "t1:p1a:tripleaxel:p2a:hit2:accuracy"),
        Some(81)
    );
    let second = play(&first.state, AT_P2A, &[]).unwrap();
    assert_eq!(
        odds(&second, "t2:p1a:tripleaxel:p2a:hit2:accuracy"),
        Some(68)
    );
}
