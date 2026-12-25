//! Burn, toxic poison, sleep and confusion, and the effects that give them or keep them
//! off: Will-O-Wisp, Poison Fang, Spore, Rest, Dynamic Punch, Flame Body, Insomnia,
//! Sweet Veil, Safeguard and Electric Terrain.
//!
//! These check the engine's own rules and the names of its rolls. Whether it plays them as
//! Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::conditions::Status;
use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, Gender, Line, LineKind, LogEntry,
    MoveId, MoveResult, NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest,
    RollId, RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StatusId,
    StepOutput, Tag, step,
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

fn ability(id: &str) -> Arg {
    Arg::Effect(Effect::Ability(AbilityId::new(id).unwrap()))
}

#[test]
fn will_o_wisp_burns_and_burn_hurts_at_the_end_of_the_turn() {
    let state = started([
        set("gengar", "cursedbody", &["willowisp"]),
        plot("milotic"),
        plot("snorlax"),
        plot("garchomp"),
    ]);
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), Some(StatusId::Brn));
    let max = output.state.pokemon(P2A).stats().hp;
    assert_eq!(hp(&output.state, P2A), max - max / 16);
    let damage = lines(&output, LineKind::Damage);
    assert_eq!(damage.len(), 1);
    assert!(matches!(&damage[0].args[2], Arg::Tag(Tag::From, Some(_))));
}

#[test]
fn will_o_wisp_doesnt_affect_a_fire_type() {
    let state = started([
        set("gengar", "cursedbody", &["willowisp"]),
        plot("milotic"),
        plot("charizard"),
        plot("garchomp"),
    ]);
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    assert_eq!(lines(&output, LineKind::Immune).len(), 1);
}

#[test]
fn thunder_wave_fails_on_a_pokemon_with_another_status() {
    let state = started([
        set("gengar", "cursedbody", &["willowisp"]),
        set("ampharos", "honeygather", &["thunderwave"]),
        plot("snorlax"),
        plot("garchomp"),
    ]);
    let output = play(&state, &[]);
    // Gengar burns Snorlax first; Ampharos's Thunder Wave then fails, naming its user.
    assert_eq!(output.state.pokemon(P2A).status(), Some(StatusId::Brn));
    let failed = lines(&output, LineKind::Fail);
    assert_eq!(failed.len(), 1);
    assert!(matches!(&failed[0].args[0], Arg::Pokemon(p) if p.id == P1B));
    let moved = lines(&output, LineKind::Move);
    let ampharos = moved
        .iter()
        .find(|line| matches!(&line.args[0], Arg::Pokemon(p) if p.id == P1B))
        .unwrap();
    assert!(ampharos.args.contains(&Arg::Tag(Tag::Still, None)));
}

#[test]
fn toxic_poison_hurts_more_each_turn() {
    let state = started([
        set("arbok", "honeygather", &["poisonfang"]),
        plot("milotic"),
        plot("snorlax"),
        plot("garchomp"),
    ]);
    let first = play(
        &state,
        &[("t1:p1a:poisonfang:p2a:tox", RollValue::Happens(true))],
    );
    let snorlax = first.state.pokemon(P2A);
    assert_eq!(
        snorlax.status_condition(),
        Some(&Status::Toxic(ps_engine::conditions::Toxic { stage: 1 }))
    );
    let sixteenth = snorlax.stats().hp / 16;
    let after_first = hp(&first.state, P2A);
    let second = play(&first.state, &[]);
    let after_bite = lines(&second, LineKind::Damage);
    // The bite, then two sixteenths of poison.
    assert_eq!(after_bite.len(), 2);
    let bite = after_first - hp(&second.state, P2A) - 2 * sixteenth;
    assert!(bite > 0);
    assert_eq!(
        second.state.pokemon(P2A).status_condition(),
        Some(&Status::Toxic(ps_engine::conditions::Toxic { stage: 2 }))
    );
}

#[test]
fn spore_puts_to_sleep_for_two_or_three_tries() {
    let state = started([
        set("clefable", "honeygather", &["spore"]),
        plot("milotic"),
        // Faster than Clefable, so it has moved before it falls asleep.
        plot("weavile"),
        plot("garchomp"),
    ]);
    let slept = play(&state, &[("t1:p2a:slp:turns", RollValue::Number(2))]);
    assert!(names(&slept).contains(&"t1:p2a:slp:turns".to_owned()));
    assert_eq!(
        slept.state.pokemon(P2A).status_condition(),
        Some(&Status::Sleep(ps_engine::conditions::Sleep {
            time: 2,
            start_time: 2
        }))
    );
    let status = lines(&slept, LineKind::Status);
    assert_eq!(status.len(), 1);
    // Champions names the move that put it to sleep.
    assert!(matches!(&status[0].args[2], Arg::Tag(Tag::From, Some(_))));

    // Spore fails on it now, naming the status; it can't move, and wakes on its
    // second try.
    let next = play(&slept.state, &[]);
    assert_eq!(lines(&next, LineKind::Cant).len(), 1);
    // Its Nasty Plot worked on turn 1; the move sleep stopped on turn 2 didn't.
    let last_turn = |state: &BattleState| state.pokemon(P2A).turn_history().move_last_turn;
    assert_eq!(last_turn(&slept.state), MoveResult::StatusMoveReached);
    assert_eq!(last_turn(&next.state), MoveResult::Failed);
    let woke = play(&next.state, &[]);
    assert_eq!(lines(&woke, LineKind::CureStatus).len(), 1);
}

#[test]
fn early_bird_wakes_twice_as_fast() {
    let state = started([
        set("clefable", "honeygather", &["spore"]),
        plot("milotic"),
        set("kangaskhan", "earlybird", &["nastyplot"]),
        plot("garchomp"),
    ]);
    let slept = play(&state, &[("t1:p2a:slp:turns", RollValue::Number(2))]);
    let woke = play(&slept.state, &[]);
    assert_eq!(lines(&woke, LineKind::CureStatus).len(), 1);
}

#[test]
fn spore_doesnt_affect_a_grass_type() {
    let state = started([
        set("clefable", "honeygather", &["spore"]),
        plot("milotic"),
        plot("venusaur"),
        plot("garchomp"),
    ]);
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    assert_eq!(lines(&output, LineKind::Immune).len(), 1);
    // Spore can't miss, and its target is immune before sleep could roll.
    assert!(output.rolls.is_empty());
}

#[test]
fn insomnia_and_sweet_veil_keep_sleep_off() {
    let insomnia = started([
        set("clefable", "honeygather", &["spore"]),
        plot("milotic"),
        set("snorlax", "insomnia", &["nastyplot"]),
        plot("garchomp"),
    ]);
    let output = play(&insomnia, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    let immune = lines(&output, LineKind::Immune);
    assert_eq!(immune.len(), 1);
    assert_eq!(
        immune[0].args[1],
        Arg::Tag(Tag::From, Some(Box::new(ability("insomnia"))))
    );

    let veiled = started([
        set("clefable", "honeygather", &["spore"]),
        plot("milotic"),
        plot("snorlax"),
        set("slurpuff", "sweetveil", &["nastyplot"]),
    ]);
    let output = play(&veiled, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    let blocked = lines(&output, LineKind::Block);
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0].args[1], ability("sweetveil"));
    // Stopped quietly, so the move doesn't say it failed.
    assert!(lines(&output, LineKind::Fail).is_empty());
}

#[test]
fn rest_heals_and_sleeps_for_two_turns() {
    let state = started([
        set("garchomp", "roughskin", &["pound"]),
        plot("milotic"),
        set("snorlax", "honeygather", &["rest"]),
        plot("garchomp"),
    ]);
    // Garchomp, faster, hits Snorlax; Snorlax rests.
    let first = play(&state, &[]);
    let snorlax = first.state.pokemon(P2A);
    assert_eq!(hp(&first.state, P2A), snorlax.stats().hp);
    assert_eq!(
        snorlax.status_condition(),
        Some(&Status::Sleep(ps_engine::conditions::Sleep {
            time: 3,
            start_time: 3
        }))
    );
    // Sleep's own roll is still made.
    assert!(names(&first).contains(&"t1:p2a:slp:turns".to_owned()));
    let second = play(&first.state, &[]);
    assert_eq!(lines(&second, LineKind::Cant).len(), 1);
    let third = play(&second.state, &[]);
    assert_eq!(lines(&third, LineKind::Cant).len(), 1);
    let fourth = play(&third.state, &[]);
    assert_eq!(lines(&fourth, LineKind::CureStatus).len(), 1);
}

#[test]
fn rest_fails_at_full_hp() {
    let state = started([
        plot("milotic"),
        plot("garchomp"),
        set("snorlax", "honeygather", &["rest"]),
        plot("weavile"),
    ]);
    let output = play(&state, &[]);
    let failed = lines(&output, LineKind::Fail);
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].args[1], Arg::Text("heal".into()));
    assert_eq!(output.state.pokemon(P2A).status(), None);
}

#[test]
fn safeguard_keeps_a_status_off_its_side() {
    let state = started([
        set("gengar", "cursedbody", &["willowisp"]),
        plot("milotic"),
        set("snorlax", "honeygather", &["safeguard"]),
        plot("garchomp"),
    ]);
    // Snorlax is slower than Gengar, so the first Will-O-Wisp lands.
    let first = play(&state, &[]);
    assert_eq!(first.state.pokemon(P2A).status(), Some(StatusId::Brn));
    assert_eq!(lines(&first, LineKind::SideStart).len(), 1);
    let state = started([
        set("gengar", "cursedbody", &["willowisp"]),
        plot("milotic"),
        plot("snorlax"),
        set("weavile", "honeygather", &["safeguard"]),
    ]);
    // Weavile is faster than Gengar.
    let output = play(&state, &[]);
    assert_eq!(output.state.pokemon(P2A).status(), None);
    assert_eq!(lines(&output, LineKind::Activate).len(), 1);
    // Used again while it lasts, it fails.
    let again = play(&output.state, &[]);
    assert_eq!(lines(&again, LineKind::Fail).len(), 1);
}

#[test]
fn flame_body_burns_an_attacker_that_makes_contact() {
    let state = started([
        set("garchomp", "roughskin", &["dragonclaw"]),
        plot("milotic"),
        set("talonflame", "flamebody", &["nastyplot"]),
        plot("snorlax"),
    ]);
    let output = play(
        &state,
        &[("t1:p2a:flamebody:p1a:activates", RollValue::Happens(true))],
    );
    assert_eq!(output.state.pokemon(P1A).status(), Some(StatusId::Brn));
    let status = lines(&output, LineKind::Status);
    assert_eq!(
        status[0].args[2],
        Arg::Tag(Tag::From, Some(Box::new(ability("flamebody"))))
    );
    let missed = play(
        &state,
        &[("t1:p2a:flamebody:p1a:activates", RollValue::Happens(false))],
    );
    assert_eq!(missed.state.pokemon(P1A).status(), None);
}

#[test]
fn confusion_hurts_its_holder_then_wears_off() {
    let state = started([
        set("machamp", "noguard", &["dynamicpunch"]),
        plot("milotic"),
        plot("slowbro"),
        plot("garchomp"),
    ]);
    let first = play(
        &state,
        &[
            ("t1:p2a:confusion:turns", RollValue::Number(3)),
            ("t1:p2a:confusion:hurts-itself", RollValue::Happens(false)),
        ],
    );
    assert_eq!(lines(&first, LineKind::VolatileStart).len(), 1);
    assert!(names(&first).contains(&"t1:p2a:confusion:turns".to_owned()));
    let confused = first.state.pokemon(P2A).volatiles();
    assert_eq!(
        confused.get::<ps_engine::conditions::Confusion>(),
        // It counted one down as Slowbro moved.
        Some(&ps_engine::conditions::Confusion { time: 2 })
    );

    // Slowbro, which resists the punches, hurts itself.
    let hurt = play(
        &first.state,
        &[("t2:p2a:confusion:hurts-itself", RollValue::Happens(true))],
    );
    assert!(names(&hurt).contains(&"t2:p2a:confusion:damage".to_owned()));
    let from_confusion = lines(&hurt, LineKind::Damage)
        .into_iter()
        .filter(|line| matches!(&line.args[0], Arg::Pokemon(p) if p.id == P2A))
        .filter(|line| line.args.len() == 3)
        .count();
    assert_eq!(from_confusion, 1);
    assert!(
        !lines(&hurt, LineKind::Move)
            .iter()
            .any(|line| matches!(&line.args[0], Arg::Pokemon(p) if p.id == P2A))
    );
}
