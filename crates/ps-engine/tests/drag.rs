//! Moves that force their target out, such as Roar and Dragon Tail: who comes in, the
//! move of the Pokémon forced out, and Roar failing with no one to bring in.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    Pick, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, RollId, RollValue, Rolls,
    SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepOutput, step,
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

/// Red's Arcanine uses Roar on Blue's lead, whose own move goes after Roar's.
fn roar(blue: Vec<PokemonSet>, rolls: Rolls<'_>) -> StepOutput {
    let state = started(
        vec![set("arcanine", &["roar"]), set("snorlax", &["nastyplot"])],
        blue,
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    step(&state, &choices, rolls).unwrap()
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

fn blue(index: u8) -> PokemonId {
    PokemonId {
        side: SideId::P2,
        index,
    }
}

#[test]
fn roar_drags_in_who_the_roll_picks_and_cancels_the_move_it_was_to_use() {
    let team = vec![
        set("snorlax", &["trickroom"]),
        set("machamp", &["nastyplot"]),
        set("gengar", &["nastyplot"]),
        set("garchomp", &["nastyplot"]),
    ];
    let name: RollId = "t1:p1a:roar:p2a:dragged-in".parse().unwrap();
    for (picked, index) in [(None, 2), (Some(3), 3)] {
        let chosen: BTreeMap<RollId, RollValue> = picked
            .map(|i| (name, RollValue::Pick(Pick::TeamMember(i))))
            .into_iter()
            .collect();
        let rolls = Rolls {
            chosen: &chosen,
            rest: ps_engine::Rest::Likeliest,
        };
        let turn = roar(team.clone(), rolls);
        let roll = turn.rolls.iter().find(|roll| roll.id == name).unwrap();
        assert_eq!(roll.options.len(), 2);
        assert_eq!(turn.state.position(blue(index)), Some(Position::P2A));
        assert_eq!(turn.state.position(blue(0)), None);
        assert_eq!(lines(&turn, LineKind::Drag).len(), 1);
        // Snorlax was dragged out before its Trick Room.
        assert!(turn.state.field().pseudo_weather().is_empty());
        assert_eq!(turn.state.turn(), 2);
    }
}

#[test]
fn roar_fails_with_no_one_to_bring_in() {
    let turn = roar(
        vec![
            set("snorlax", &["nastyplot"]),
            set("machamp", &["nastyplot"]),
        ],
        Rolls::likeliest(),
    );
    let fail = lines(&turn, LineKind::Fail);
    assert_eq!(fail.len(), 1);
    assert!(matches!(&fail[0].args[0], Arg::Pokemon(p) if p.position == Some(Position::P1A)));
    assert!(lines(&turn, LineKind::Drag).is_empty());
    assert_eq!(turn.state.position(blue(0)), Some(Position::P2A));
}
