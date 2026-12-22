//! Moves whose target has gone by the time they're used: a foe that has fainted is
//! replaced by another at random, and a partner that has fainted isn't, unless the move
//! can be aimed at its user, which it then is. A spread move with no foe left hits only
//! its user's partner.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, Gender, LineKind, LogEntry, MoveId,
    NatureId, Pick, PlayerSpec, PokemonSet, Position, RegulationId, RollValue, Rolls, SideChoice,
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

/// The `move` line for a move, and the lines after it.
fn from_move<'a>(output: &'a StepOutput, id: &str) -> Vec<&'a ps_engine::Line> {
    let effect = Arg::Effect(Effect::Move(MoveId::new(id).unwrap()));
    let lines = lines(output);
    let at = lines
        .iter()
        .position(|line| line.kind == LineKind::Move && line.args[1] == effect)
        .unwrap();
    lines[at..].to_vec()
}

/// Where the Pokémon an argument names is, or `None` if it has fainted.
fn position(arg: &Arg) -> Option<Position> {
    match arg {
        Arg::Pokemon(pokemon) => pokemon.position,
        _ => panic!("{arg:?} isn't a Pokémon"),
    }
}

/// Both of p2's Gengar use Memento, on p1a and then p1b, before p1 moves.
fn two_mementos() -> SideChoice {
    SideChoice::Slots(vec![aimed(Some(Position::P1A)), aimed(Some(Position::P1B))])
}

#[test]
fn a_move_aimed_at_a_foe_that_has_fainted_goes_to_another_at_random() {
    let state = started(
        vec![
            set("machamp", "noguard", &["fissure"]),
            snorlax(&["bodyslam"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(Some(Position::P2A)),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let target = turn
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == "t1:p1b:bodyslam:target")
        .unwrap();
    // With one foe left, the pick can only go one way.
    assert!(!target.matters);
    assert_eq!(target.value, RollValue::Pick(Pick::Position(Position::P2B)));
    let body_slam = from_move(&turn, "bodyslam");
    assert_eq!(position(&body_slam[0].args[2]), Some(Position::P2B));
    assert_eq!(body_slam[1].kind, LineKind::Damage);
    assert_eq!(position(&body_slam[1].args[0]), Some(Position::P2B));
}

#[test]
fn a_move_aimed_at_a_partner_that_has_fainted_fails() {
    let state = started(
        vec![
            set("gengar", "honeygather", &["memento"]),
            snorlax(&["bodyslam"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(Some(Position::P1A)),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    assert!(
        !turn
            .rolls
            .iter()
            .any(|roll| roll.id.to_string().ends_with(":target"))
    );
    let body_slam = from_move(&turn, "bodyslam");
    // The line names the partner, which has fainted, and says the move had no target.
    assert!(matches!(&body_slam[0].args[2], Arg::Pokemon(p) if p.position.is_none()));
    assert_eq!(body_slam[0].args[3], Arg::Tag(Tag::NoTarget, None));
    assert_eq!(body_slam[1].kind, LineKind::Fail);
}

#[test]
fn a_move_with_no_foe_left_fails_aimed_at_the_foe_on_the_left() {
    let state = started(
        vec![snorlax(&["bodyslam"]), snorlax(&["nastyplot"])],
        vec![
            set("gengar", "honeygather", &["memento"]),
            set("gengar", "honeygather", &["memento"]),
            snorlax(&["nastyplot"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2B)),
            aimed(None),
        ])),
        p2: Some(two_mementos()),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let body_slam = from_move(&turn, "bodyslam");
    let Arg::Pokemon(shown) = &body_slam[0].args[2] else {
        panic!("it names a Pokémon");
    };
    assert_eq!((shown.id.side, shown.id.index), (ps_engine::SideId::P2, 0));
    assert_eq!(body_slam[0].args[3], Arg::Tag(Tag::NoTarget, None));
    assert_eq!(body_slam[1].kind, LineKind::Fail);
}

#[test]
fn a_spread_move_with_no_foe_left_hits_only_the_partner_and_names_it() {
    let state = started(
        vec![snorlax(&["earthquake"]), snorlax(&["nastyplot"])],
        vec![
            set("gengar", "honeygather", &["memento"]),
            set("gengar", "honeygather", &["memento"]),
            snorlax(&["nastyplot"]),
            snorlax(&["nastyplot"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
        p2: Some(two_mementos()),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    // With no foe to pick from, nothing is rolled for the name.
    assert!(
        !turn
            .rolls
            .iter()
            .any(|roll| roll.id.to_string().ends_with(":shown-target"))
    );
    let earthquake = from_move(&turn, "earthquake");
    assert_eq!(position(&earthquake[0].args[2]), Some(Position::P1B));
    // It hit one Pokémon, so it isn't a spread hit.
    assert_eq!(earthquake[0].args.len(), 3);
    let damaged: Vec<_> = earthquake[1..]
        .iter()
        .take_while(|line| line.kind == LineKind::Damage)
        .map(|line| position(&line.args[0]))
        .collect();
    assert_eq!(damaged, [Some(Position::P1B)]);
}

#[test]
fn a_move_that_can_aim_at_its_user_does_when_the_partner_has_fainted() {
    let state = started(
        vec![
            set("gengar", "honeygather", &["memento"]),
            set("gogoat", "honeygather", &["milkdrink"]),
        ],
        vec![snorlax(&["nastyplot"]), snorlax(&["nastyplot"])],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(Some(Position::P1A)),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let milk_drink = from_move(&turn, "milkdrink");
    // It reaches its user, which is at full HP, so it fails, which hides its target.
    assert_eq!(milk_drink[1].kind, LineKind::Fail);
    assert_eq!(position(&milk_drink[1].args[0]), Some(Position::P1B));
    assert_eq!(milk_drink[1].args[1], Arg::Text("heal".into()));
}
