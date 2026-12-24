//! Conditions moves put on a Pokémon: Charge doubles its holder's next Electric move,
//! Dragon Cheer raises its holder's critical-hit stage, and Magnet Rise keeps its
//! holder off the ground.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::conditions::MagnetRise;
use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId,
    SlotChoice, SpeciesId, StatsTable, StepOutput, Tag, step,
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

const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

/// A turn: p1a uses its move number `index` (from 0) at `target`, p1b its first move at
/// `partner`, and p2 their first moves.
fn turn(
    state: &BattleState,
    index: u8,
    target: Option<Position>,
    partner: Option<Position>,
) -> StepOutput {
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(index, target),
            slot(0, partner),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

fn kinds(output: &StepOutput) -> Vec<LineKind> {
    lines(output).iter().map(|line| line.kind).collect()
}

#[test]
fn charge_doubles_the_next_electric_move_and_then_ends() {
    let state = started(
        vec![
            set(
                "jolteon",
                "honeygather",
                &["charge", "thunderbolt", "nastyplot"],
            ),
            snorlax(&["nastyplot"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let hp = state.pokemon(P2A).hp();
    let plain = hp
        - turn(&state, 1, Some(Position::P2A), None)
            .state
            .pokemon(P2A)
            .hp();
    let charged = turn(&state, 0, None, None);
    assert!(kinds(&charged).contains(&LineKind::VolatileStart));
    // A move that isn't Electric keeps it.
    let kept = turn(&charged.state, 2, None, None);
    assert!(!kinds(&kept).contains(&LineKind::VolatileEnd));
    let hit = turn(&kept.state, 1, Some(Position::P2A), None);
    let doubled = hp - hit.state.pokemon(P2A).hp();
    assert!(doubled > plain * 3 / 2, "{doubled} against {plain}");
    let end = lines(&hit)
        .into_iter()
        .find(|line| line.kind == LineKind::VolatileEnd)
        .unwrap();
    assert_eq!(
        end.args.last(),
        Some(&Arg::Tag(ps_engine::Tag::Silent, None))
    );
}

/// The odds of p1a's Slash critting, after p1b's Dragon Cheer the turn before.
fn crit_odds(attacker: &str) -> (u32, bool) {
    let state = started(
        vec![
            set(attacker, "honeygather", &["slash", "nastyplot"]),
            set("dragonite", "honeygather", &["dragoncheer"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let cheered = turn(&state, 1, None, Some(Position::P1A));
    let again = turn(&cheered.state, 0, Some(Position::P2A), Some(Position::P1A));
    let roll = again
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == "t2:p1a:slash:p2a:crit")
        .unwrap();
    let failed = kinds(&again).contains(&LineKind::Fail);
    (roll.options[0].odds.denominator, failed)
}

#[test]
fn dragon_cheer_raises_a_dragon_types_stage_by_two_and_others_by_one() {
    // Slash is at stage 2 already: 3 is 1 in 2, 4 always crits.
    assert_eq!(crit_odds("garchomp"), (1, true));
    assert_eq!(crit_odds("snorlax"), (2, true));
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

#[test]
fn magnet_rise_fails_after_ingrain_and_when_already_floating() {
    let state = started(
        vec![
            set("metagross", "honeygather", &["magnetrise", "ingrain"]),
            snorlax(&["nastyplot"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let floating = turn(&state, 0, None, None);
    assert!(kinds(&floating).contains(&LineKind::VolatileStart));
    let again = turn(&floating.state, 0, None, None);
    assert!(kinds(&again).contains(&LineKind::Fail));

    let rooted = turn(&state, 1, None, None);
    let after = turn(&rooted.state, 0, None, None);
    let fail = lines(&after)
        .into_iter()
        .find(|line| line.kind == LineKind::Fail)
        .unwrap();
    assert!(matches!(&fail.args[0], Arg::Pokemon(p) if p.id == P1A));
    // It failed before it was tried: `[still]` is added to the move's line.
    let used = lines(&after)
        .into_iter()
        .find(|line| line.kind == LineKind::Move)
        .unwrap();
    assert!(used.args.contains(&Arg::Tag(Tag::Still, None)));
    assert!(!kinds(&after).contains(&LineKind::VolatileStart));
}

#[test]
fn magnet_rise_keeps_its_user_out_of_reach_of_ground_moves_for_five_turns() {
    let mut state = started(
        vec![
            set("metagross", "honeygather", &["magnetrise", "irondefense"]),
            set("corviknight", "honeygather", &["nastyplot"]),
        ],
        vec![
            set("steelix", "honeygather", &["earthquake"]),
            set("corviknight", "honeygather", &["nastyplot"]),
        ],
    );
    let mut ended = 0;
    for index in [0, 1, 1, 1, 1, 1] {
        let output = turn(&state, index, None, None);
        let immune = lines(&output).iter().any(|line| {
            line.kind == LineKind::Immune && matches!(&line.args[0], Arg::Pokemon(p) if p.id == P1A)
        });
        // Immune for the five turns, then hit on the sixth.
        assert_eq!(immune, ended == 0, "turn {}", state.turn());
        ended += kinds(&output)
            .iter()
            .filter(|kind| **kind == LineKind::VolatileEnd)
            .count();
        state = output.state;
    }
    assert_eq!(ended, 1);
}

#[test]
fn gravity_brings_down_a_magnet_rise_holder_without_ending_it_aloud() {
    let state = started(
        vec![
            set("metagross", "honeygather", &["magnetrise"]),
            set("clefable", "honeygather", &["gravity"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    // Metagross is faster: it floats, then Gravity brings it down.
    let output = turn(&state, 0, None, None);
    let kinds = kinds(&output);
    let start = kinds
        .iter()
        .position(|kind| *kind == LineKind::FieldStart)
        .unwrap();
    assert_eq!(kinds[start + 1], LineKind::Activate);
    assert!(!kinds.contains(&LineKind::VolatileEnd));
    assert!(
        output
            .state
            .pokemon(P1A)
            .volatiles()
            .get::<MagnetRise>()
            .is_none()
    );
}

#[test]
fn gravity_stops_a_magnet_rise_chosen_before_it_started() {
    let state = started(
        vec![
            snorlax(&["magnetrise"]),
            set("clefable", "honeygather", &["gravity"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    // Clefable is faster, so Gravity is up before Snorlax's Magnet Rise.
    let output = turn(&state, 0, None, None);
    let cant = lines(&output)
        .into_iter()
        .find(|line| line.kind == LineKind::Cant)
        .expect("Gravity stops it");
    assert!(matches!(&cant.args[0], Arg::Pokemon(p) if p.id == P1A));
    assert_eq!(cant.args.len(), 3, "Gravity, then the move");
    assert!(
        output
            .state
            .pokemon(P1A)
            .volatiles()
            .get::<MagnetRise>()
            .is_none()
    );
}
