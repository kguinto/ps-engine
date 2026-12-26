//! Curse: a Pokémon that isn't a Ghost type changes its own stats, and fails once none
//! can change; a Ghost type gives up half its HP to curse a foe, which loses a quarter
//! of its HP at the end of each turn.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, BattleSpec, BattleState, BoostStat, Choices, Gender, LineKind, LogEntry, MoveId,
    NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId,
    SlotChoice, SpeciesId, StatsTable, StepOutput, step,
};

fn set(species: &str, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new("honeygather").unwrap(),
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

/// The public lines of a kind.
fn lines(output: &StepOutput, kind: LineKind) -> Vec<&ps_engine::Line> {
    output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .filter(|line| line.kind == kind)
        .collect()
}

fn everyone_uses_their_move() -> Choices {
    let both = || Some(SideChoice::Slots(vec![aimed(None), aimed(None)]));
    Choices {
        p1: both(),
        p2: both(),
    }
}

#[test]
fn curse_changes_its_users_stats_until_none_can_change() {
    let mut state = started(
        vec![set("snorlax", &["curse"]), set("snorlax", &["nastyplot"])],
        vec![
            set("snorlax", &["nastyplot"]),
            set("snorlax", &["nastyplot"]),
        ],
    );
    let user = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    for _ in 0..6 {
        let turn = step(&state, &everyone_uses_their_move(), Rolls::likeliest()).unwrap();
        assert!(lines(&turn, LineKind::Fail).is_empty());
        state = turn.state;
    }
    let boosts = state.pokemon(user).boosts();
    assert_eq!(
        [BoostStat::Spe, BoostStat::Atk, BoostStat::Def].map(|stat| boosts.get(stat)),
        [-6, 6, 6]
    );
    let turn = step(&state, &everyone_uses_their_move(), Rolls::likeliest()).unwrap();
    assert_eq!(lines(&turn, LineKind::Fail).len(), 1);
}

#[test]
fn a_ghost_type_gives_up_half_its_hp_to_curse_a_foe() {
    let state = started(
        vec![set("gengar", &["curse"]), set("snorlax", &["nastyplot"])],
        vec![
            set("snorlax", &["nastyplot"]),
            set("snorlax", &["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let hp = |side, index| turn.state.pokemon(PokemonId { side, index }).hp();
    let max = |side, index| turn.state.pokemon(PokemonId { side, index }).stats().hp;
    assert_eq!(
        hp(SideId::P1, 0),
        max(SideId::P1, 0) - max(SideId::P1, 0) / 2
    );
    assert_eq!(
        hp(SideId::P2, 0),
        max(SideId::P2, 0) - max(SideId::P2, 0) / 4
    );
    assert_eq!(hp(SideId::P2, 1), max(SideId::P2, 1));
    assert_eq!(lines(&turn, LineKind::VolatileStart).len(), 1);
}
