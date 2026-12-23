//! Conditions moves put on a Pokémon: Charge doubles its holder's next Electric move,
//! and Dragon Cheer raises its holder's critical-hit stage.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId,
    SlotChoice, SpeciesId, StatsTable, StepOutput, step,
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
