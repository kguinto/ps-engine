//! The trace each step gives back: which effects' handlers ran, what changed, and the
//! rolls, each placed in the step's log, and that it can be turned off.

use std::collections::BTreeMap;

use ps_engine::Moment;
use ps_engine::conditions::{ConditionKind, Weather};
use ps_engine::{
    AbilityId, BattleSpec, BattleState, BoostStat, Change, Choices, ConditionChange, Effect,
    Gender, Handler, Holder, ItemId, LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonSet,
    Position, RegulationId, Rest, RollValue, Rolls, SideChoice, SlotChoice, SpeciesId, StatsTable,
    StepError, StepOptions, StepOutput, StoppedStep, TraceEvent, Visibility, step, step_with,
};

fn set(species: &str, ability: &str, item: Option<&str>, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new(ability).unwrap(),
        item: item.map(|id| ItemId::new(id).unwrap()),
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

/// A battle at team preview.
fn preview(p1: [PokemonSet; 2], p2: [PokemonSet; 2]) -> BattleState {
    let player = |name: &str, team: [PokemonSet; 2]| PlayerSpec {
        name: name.to_owned(),
        team: team.to_vec(),
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: ps_engine::GameType::Doubles,
        players: [player("Red", p1), player("Blue", p2)],
    })
    .unwrap();
    step(&state, &Choices::none(), Rolls::likeliest())
        .unwrap()
        .state
}

fn teams() -> Choices {
    let team = || Some(SideChoice::Team(vec![0, 1]));
    Choices {
        p1: team(),
        p2: team(),
    }
}

fn own_moves() -> Choices {
    let both = || {
        Some(SideChoice::Slots(vec![
            SlotChoice::Move {
                index: 0,
                target: None,
                mega: false,
            };
            2
        ]))
    };
    Choices {
        p1: both(),
        p2: both(),
    }
}

/// Intimidate against a White Herb, as everyone comes in.
fn intimidated() -> BattleState {
    preview(
        [
            set("arcanine", "intimidate", None, &["agility"]),
            set("metagross", "lightmetal", None, &["nastyplot"]),
        ],
        [
            set("garchomp", "sandveil", Some("whiteherb"), &["nastyplot"]),
            set("snorlax", "honeygather", None, &["nastyplot"]),
        ],
    )
}

fn handlers(output: &StepOutput) -> Vec<(Effect, Handler)> {
    output
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Handler {
                effect, handler, ..
            } => Some((*effect, *handler)),
            _ => None,
        })
        .collect()
}

fn changes(output: &StepOutput) -> Vec<&Change> {
    output
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Change { change, .. } => Some(change),
            _ => None,
        })
        .collect()
}

/// Whether a change is to the same value, which isn't recorded.
fn to_the_same(change: &Change) -> bool {
    match change {
        Change::Boost { from, to, .. } => from == to,
        Change::Hp { from, to, .. } => from == to,
        Change::Pp { from, to, .. } => from == to,
        _ => false,
    }
}

fn line_kind(entry: &LogEntry) -> LineKind {
    match entry {
        LogEntry::Line(line) => line.kind,
        LogEntry::Split { secret, .. } => secret.kind,
    }
}

#[test]
fn handlers_and_changes_are_traced_in_order_and_placed_in_the_log() {
    let output = step(&intimidated(), &teams(), Rolls::likeliest()).unwrap();
    let intimidate = Effect::Ability(AbilityId::new("intimidate").unwrap());
    let white_herb = Effect::Item(ItemId::new("whiteherb").unwrap());
    assert_eq!(
        handlers(&output),
        [
            (intimidate, Handler::Start),
            (white_herb, Handler::AnySwitchIn)
        ]
    );
    // Intimidate's handler comes just before the line it writes.
    let TraceEvent::Handler { at, holder, .. } = output
        .trace
        .iter()
        .find(|event| matches!(event, TraceEvent::Handler { .. }))
        .unwrap()
    else {
        unreachable!()
    };
    assert_eq!(line_kind(&output.log[*at]), LineKind::Ability);
    let Holder::Pokemon(arcanine) = holder else {
        panic!("{holder:?}")
    };
    assert_eq!(arcanine.position, Some(Position::P1A));

    let changes = changes(&output);
    let boosts: Vec<_> = changes
        .iter()
        .filter_map(|change| match change {
            Change::Boost {
                pokemon,
                stat: BoostStat::Atk,
                from,
                to,
            } => Some((pokemon.position, *from, *to)),
            _ => None,
        })
        .collect();
    assert_eq!(
        boosts,
        [
            (Some(Position::P2A), 0, -1),
            (Some(Position::P2B), 0, -1),
            (Some(Position::P2A), -1, 0)
        ]
    );
    // The last change in the log is White Herb used up; what comes after it, such as its
    // state's number, only Showdown sees.
    assert!(matches!(
        changes.iter().rfind(|change| change.visibility() == Visibility::Log),
        Some(Change::ItemUsedUp { item, .. }) if item.as_str() == "whiteherb"
    ));
    assert!(output.trace.iter().all(|event| match event {
        TraceEvent::Handler { at, .. }
        | TraceEvent::Change { at, .. }
        | TraceEvent::Order { at, .. }
        | TraceEvent::Tie { at, .. }
        | TraceEvent::Roll { at, .. } => *at <= output.log.len(),
        _ => false,
    }));
    // Each handler says which moment it ran at.
    assert!(output.trace.iter().all(|event| match event {
        TraceEvent::Handler { moment, .. } => *moment == Moment::SwitchIn,
        _ => true,
    }));
}

#[test]
fn each_sort_is_traced_with_its_ties_before_their_roll() {
    let snorlax = || set("snorlax", "honeygather", None, &["nastyplot"]);
    let state = preview([snorlax(), snorlax()], [snorlax(), snorlax()]);
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let turn = step(&state, &own_moves(), Rolls::likeliest()).unwrap();
    let all = [Position::P1A, Position::P1B, Position::P2A, Position::P2B];

    // Nobody reacts to the turn's first check for waiting effects, so its tie isn't
    // rolled, but it's there, under the name it would have.
    let ties: Vec<_> = turn
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Tie {
                name, tied, rolled, ..
            } => Some((name.to_string(), tied.clone(), *rolled)),
            _ => None,
        })
        .collect();
    assert!(
        ties.contains(&(
            "t1:start:effect-order".to_owned(),
            vec![all.to_vec()],
            false
        )),
        "{ties:?}"
    );

    // The moves are tied, so the tie comes first, then its roll, then the order.
    let first = turn
        .trace
        .iter()
        .position(|event| {
            matches!(event, TraceEvent::Tie { name, rolled: true, .. } if name.to_string() == "t1:start:move-order")
        })
        .expect("the moves' tie is traced");
    let TraceEvent::Roll { roll, .. } = &turn.trace[first + 1] else {
        panic!("{:?}", turn.trace[first + 1])
    };
    assert_eq!(turn.rolls[*roll].id.to_string(), "t1:start:move-order");
    let TraceEvent::Order { name, entries, .. } = &turn.trace[first + 2] else {
        panic!("{:?}", turn.trace[first + 2])
    };
    assert_eq!(name.to_string(), "t1:start:move-order");
    let RollValue::Order(order) = &turn.rolls[*roll].value else {
        panic!("{:?}", turn.rolls[*roll])
    };
    let positions: Vec<_> = entries.iter().map(|entry| entry.position).collect();
    assert_eq!(&positions, order);
    let nasty_plot = Effect::Move(MoveId::new("nastyplot").unwrap());
    for entry in entries {
        assert_eq!(entry.what, Some(nasty_plot));
        assert_eq!(entry.priority, Some(0));
        assert_eq!(entry.fraction, Some(0));
        assert_eq!(entry.speed, entries[0].speed);
        assert_eq!(entry.sub_order, None);
    }

    // Before each later move, the queue is sorted again, with fewer in it.
    let orders: Vec<usize> = turn
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Order { name, entries, .. }
                if name.question == ps_engine::Question::MoveOrder =>
            {
                Some(entries.len())
            }
            _ => None,
        })
        .collect();
    assert_eq!(orders, [4, 3, 2]);
}

#[test]
fn turning_the_trace_off_leaves_it_empty_and_changes_nothing_else() {
    let state = intimidated();
    let on = step(&state, &teams(), Rolls::likeliest()).unwrap();
    let off = step_with(
        &state,
        &teams(),
        Rolls::likeliest(),
        StepOptions::default().with_trace(false),
    )
    .unwrap();
    assert!(!on.trace.is_empty());
    assert!(off.trace.is_empty());
    assert_eq!(
        StepOutput {
            trace: Vec::new(),
            ..on
        },
        off
    );
    assert!(StepOptions::default().trace, "it's on by default");
}

#[test]
fn turning_the_trace_off_on_a_turn_with_a_rolled_tie_changes_no_roll() {
    // Four Snorlax are tied on Speed, so their move order is rolled and named.
    let snorlax = || set("snorlax", "honeygather", None, &["nastyplot"]);
    let state = preview([snorlax(), snorlax()], [snorlax(), snorlax()]);
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let on = step(&state, &own_moves(), Rolls::likeliest()).unwrap();
    let off = step_with(
        &state,
        &own_moves(),
        Rolls::likeliest(),
        StepOptions::default().with_trace(false),
    )
    .unwrap();
    assert!(
        on.rolls
            .iter()
            .any(|roll| roll.id.to_string() == "t1:start:move-order")
    );
    assert!(off.trace.is_empty());
    assert_eq!(
        StepOutput {
            trace: Vec::new(),
            ..on
        },
        off
    );
}

#[test]
fn each_roll_points_to_its_record_and_says_whether_it_was_drawn() {
    let snorlax = || set("snorlax", "honeygather", None, &["nastyplot"]);
    let state = preview([snorlax(), snorlax()], [snorlax(), snorlax()]);
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let rolls = |output: &StepOutput| -> Vec<(usize, bool)> {
        output
            .trace
            .iter()
            .filter_map(|event| match event {
                TraceEvent::Roll { roll, drawn, .. } => Some((*roll, *drawn)),
                _ => None,
            })
            .collect()
    };

    let numbers = [0; 16];
    let drawn = step(&state, &own_moves(), Rolls::list(&numbers)).unwrap();
    assert!(!drawn.rolls.is_empty());
    let expected: Vec<_> = (0..drawn.rolls.len()).map(|i| (i, true)).collect();
    assert_eq!(rolls(&drawn), expected);

    let order = drawn.rolls[0].clone();
    let chosen = BTreeMap::from([(order.id, order.value)]);
    let given = Rolls {
        chosen: &chosen,
        rest: Rest::List(&numbers),
    };
    let output = step(&state, &own_moves(), given).unwrap();
    assert_eq!(rolls(&output)[0], (0, false));
    assert!(output.rolls[0].chosen);
    assert!(matches!(output.rolls[0].value, RollValue::Order(_)));
}

#[test]
fn the_weather_counting_down_is_traced_with_its_handler() {
    let state = preview(
        [
            set("pelipper", "drizzle", None, &["nastyplot"]),
            set("metagross", "lightmetal", None, &["nastyplot"]),
        ],
        [
            set("garchomp", "sandveil", None, &["nastyplot"]),
            set("snorlax", "honeygather", None, &["nastyplot"]),
        ],
    );
    let started = step(&state, &teams(), Rolls::likeliest()).unwrap();
    let rain = Weather::RainDance.effect();
    assert!(changes(&started).iter().any(|change| matches!(
        change,
        Change::Condition {
            on: Holder::Field,
            effect,
            what: ConditionChange::Started,
            left: Some(5),
            ..
        } if *effect == rain
    )));

    let turn = step(&started.state, &own_moves(), Rolls::likeliest()).unwrap();
    assert!(!changes(&turn).into_iter().any(to_the_same));
    let field = handlers(&turn)
        .into_iter()
        .position(|(_, handler)| handler == Handler::FieldResidual);
    assert!(field.is_some(), "{:?}", turn.trace);
    assert!(changes(&turn).iter().any(|change| matches!(
        change,
        Change::Condition {
            on: Holder::Field,
            effect,
            what: ConditionChange::CountedDown,
            left: Some(4),
            order,
            ..
        } if *effect == rain && order.number() == 0
    )));
    // A move's PP is taken through the same operations.
    assert!(
        changes(&turn).iter().any(|change| matches!(
            change,
            Change::Pp {
                from: 20,
                to: 19,
                ..
            }
        )),
        "{:?}",
        changes(&turn)
    );
}

#[test]
fn a_damage_calculation_is_traced_step_by_step() {
    let state = preview(
        [
            set("garchomp", "roughskin", None, &["aerialace"]),
            set("metagross", "lightmetal", None, &["nastyplot"]),
        ],
        [
            set("snorlax", "honeygather", None, &["nastyplot"]),
            set("kangaskhan", "earlybird", None, &["nastyplot"]),
        ],
    );
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let mut choices = own_moves();
    choices.p1 = Some(SideChoice::Slots(vec![
        SlotChoice::Move {
            index: 0,
            target: Some(Position::P2A),
            mega: false,
        },
        SlotChoice::Move {
            index: 0,
            target: None,
            mega: false,
        },
    ]));
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert!(!changes(&turn).into_iter().any(to_the_same));
    let calculation = turn
        .trace
        .iter()
        .find_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => Some(calculation),
            _ => None,
        })
        .expect("Aerial Ace's damage is traced");
    assert_eq!(calculation.id.as_str(), "aerialace");
    assert_eq!(calculation.target.position, Some(Position::P2A));
    let names: Vec<_> = calculation.steps.iter().map(|step| step.name).collect();
    assert_eq!(
        names,
        [
            "crit-stage",
            "base-power",
            "attack-stat",
            "attack",
            "defense-stat",
            "defense",
            "base-damage",
            "add-2",
            "weather",
            "random",
            "stab",
            "type",
            "final"
        ]
    );
    // From the base damage, each step starts where the last ended, at the damage dealt.
    let from_base = &calculation.steps[6..];
    for pair in from_base.windows(2) {
        assert_eq!(pair[1].from, Some(pair[0].to), "{pair:?}");
    }
    assert_eq!(from_base.last().unwrap().to, calculation.damage);
    let hp = changes(&turn).into_iter().find_map(|change| match change {
        Change::Hp { from, to, .. } => Some(u32::from(from - to)),
        _ => None,
    });
    assert_eq!(hp, Some(calculation.damage));

    let off = step_with(
        &state,
        &choices,
        Rolls::likeliest(),
        StepOptions::default().with_trace(false),
    )
    .unwrap();
    assert!(off.trace.is_empty());
    assert_eq!(off.state, turn.state);
}

#[test]
fn a_status_is_a_change() {
    let state = preview(
        [
            set("raichu", "honeygather", None, &["thunderwave"]),
            set("milotic", "honeygather", None, &["nastyplot"]),
        ],
        [
            set("snorlax", "honeygather", None, &["nastyplot"]),
            set("kangaskhan", "earlybird", None, &["nastyplot"]),
        ],
    );
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let mut choices = own_moves();
    choices.p1 = Some(SideChoice::Slots(vec![
        SlotChoice::Move {
            index: 0,
            target: Some(Position::P2A),
            mega: false,
        },
        SlotChoice::Move {
            index: 0,
            target: None,
            mega: false,
        },
    ]));
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert!(
        changes(&turn).iter().any(|change| matches!(
            change,
            Change::Status { pokemon, status: ps_engine::StatusId::Par, .. }
                if pokemon.position == Some(Position::P2A)
        )),
        "{:?}",
        changes(&turn)
    );
}

/// The ties a step's trace has: each one's name, groups, and whether it was rolled.
fn ties(output: &StepOutput) -> Vec<(String, Vec<Vec<Position>>, bool)> {
    output
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Tie {
                name, tied, rolled, ..
            } => Some((name.to_string(), tied.clone(), *rolled)),
            _ => None,
        })
        .collect()
}

#[test]
fn pokemon_coming_in_with_nothing_to_do_are_tied_but_not_rolled() {
    let snorlax = || set("snorlax", "honeygather", None, &["nastyplot"]);
    let state = preview([snorlax(), snorlax()], [snorlax(), snorlax()]);
    let output = step(&state, &teams(), Rolls::likeliest()).unwrap();
    let all = vec![Position::P1A, Position::P1B, Position::P2A, Position::P2B];
    assert!(
        ties(&output).contains(&("t0:switch-in:effect-order".to_owned(), vec![all], false)),
        "{:?}",
        ties(&output)
    );
    assert!(output.rolls.is_empty());
}

#[test]
fn the_weathers_ties_are_traced_whether_or_not_they_are_rolled() {
    let snorlax = || set("snorlax", "honeygather", None, &["nastyplot"]);
    let tied = vec![vec![Position::P2A, Position::P2B]];

    // The weather's event on everyone is its step's second moment, `end-1#2`. Rain does
    // nothing to anyone, so its tie isn't rolled.
    let rain = preview(
        [
            set("pelipper", "drizzle", None, &["nastyplot"]),
            set("metagross", "lightmetal", None, &["nastyplot"]),
        ],
        [snorlax(), snorlax()],
    );
    let rain = step(&rain, &teams(), Rolls::likeliest()).unwrap().state;
    let turn = step(&rain, &own_moves(), Rolls::likeliest()).unwrap();
    assert!(
        ties(&turn).contains(&("t1:end-1#2:effect-order".to_owned(), tied.clone(), false)),
        "{:?}",
        ties(&turn)
    );

    // A sandstorm hurts both, so it rolls for their order.
    let sand = preview(
        [
            set("tyranitar", "sandstream", None, &["nastyplot"]),
            set("metagross", "lightmetal", None, &["nastyplot"]),
        ],
        [snorlax(), snorlax()],
    );
    let sand = step(&sand, &teams(), Rolls::likeliest()).unwrap().state;
    let turn = step(&sand, &own_moves(), Rolls::likeliest()).unwrap();
    assert!(
        ties(&turn).contains(&("t1:end-1#2:effect-order".to_owned(), tied, true)),
        "{:?}",
        ties(&turn)
    );
    assert!(
        turn.rolls
            .iter()
            .any(|roll| roll.id.to_string() == "t1:end-1#2:effect-order")
    );
}

#[test]
fn conditions_that_run_out_together_are_tied_but_not_rolled() {
    let helper = || set("snorlax", "honeygather", None, &["helpinghand"]);
    let state = preview([helper(), helper()], [helper(), helper()]);
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let ally = |target| SlotChoice::Move {
        index: 0,
        target: Some(target),
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            ally(Position::P1B),
            ally(Position::P1A),
        ])),
        p2: Some(SideChoice::Slots(vec![
            ally(Position::P2B),
            ally(Position::P2A),
        ])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let lasting: Vec<_> = ties(&turn)
        .into_iter()
        .filter(|(name, _, _)| name == "t1:end:effect-order")
        .collect();
    assert_eq!(lasting.len(), 1, "{:?}", ties(&turn));
    let (_, tied, rolled) = &lasting[0];
    assert!(!rolled);
    assert_eq!(tied.len(), 1);
    assert_eq!(tied[0].len(), 2, "{tied:?}");
    assert!(
        !turn
            .rolls
            .iter()
            .any(|roll| roll.id.to_string() == "t1:end:effect-order")
    );
}

#[test]
fn a_step_that_stops_gives_back_its_trace_as_far_as_it_got() {
    let state = preview(
        [
            set("garchomp", "roughskin", None, &["aerialace"]),
            set("metagross", "lightmetal", None, &["nastyplot"]),
        ],
        [
            set("snorlax", "honeygather", None, &["nastyplot"]),
            set("kangaskhan", "earlybird", None, &["nastyplot"]),
        ],
    );
    let state = step(&state, &teams(), Rolls::likeliest()).unwrap().state;
    let mut choices = own_moves();
    choices.p1 = Some(SideChoice::Slots(vec![
        SlotChoice::Move {
            index: 0,
            target: Some(Position::P2A),
            mega: false,
        },
        SlotChoice::Move {
            index: 0,
            target: None,
            mega: false,
        },
    ]));
    // One number is enough for the critical hit's roll but not for the damage's.
    let chosen = BTreeMap::new();
    let rolls = || Rolls {
        chosen: &chosen,
        rest: Rest::List(&[0]),
    };
    let stopped = step(&state, &choices, rolls()).unwrap_err();
    assert_eq!(stopped.error, StepError::RollsExhausted);
    assert_eq!(stopped.to_string(), "the list of numbers ran out");

    // Aerial Ace was used, and the critical hit's roll was the last thing before it
    // stopped.
    assert!(
        stopped
            .log
            .iter()
            .any(|entry| line_kind(entry) == LineKind::Move)
    );
    assert_eq!(
        stopped.rolls.last().map(|record| record.id.to_string()),
        Some("t1:p1a:aerialace:p2a:crit".to_owned())
    );
    let last_roll = stopped.trace.iter().rev().find_map(|event| match event {
        TraceEvent::Roll { roll, .. } => Some(*roll),
        _ => None,
    });
    assert_eq!(last_roll, Some(stopped.rolls.len() - 1));

    // Off, the trace is left out and nothing else changes.
    let off = step_with(
        &state,
        &choices,
        rolls(),
        StepOptions::default().with_trace(false),
    )
    .unwrap_err();
    assert!(off.trace.is_empty());
    assert_eq!(
        StoppedStep {
            trace: Vec::new(),
            ..stopped
        },
        off
    );
}
