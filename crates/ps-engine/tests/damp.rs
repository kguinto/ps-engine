//! Damp: while its holder is on the field, nobody can use Explosion and the like, and a
//! move whose user has Mold Breaker ignores it. A roll settles which of two holders tied
//! for Speed stops it.
//!
//! Whether it acts as Showdown's does is checked against recordings of Showdown, in
//! `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, EffectName, GameType, Gender,
    LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, RegulationId, Rest,
    RollId, RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepError,
    StepOutput, Tag, step,
};

fn set(species: &str, ability: &str, moves: &[&str], spe: u16) -> PokemonSet {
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
            spe,
        },
        moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
    }
}

fn plot(species: &str, ability: &str) -> PokemonSet {
    set(species, ability, &["nastyplot"], 0)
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

/// A turn in which everyone uses their first move, which needs no target.
fn turn(state: &BattleState) -> Result<StepOutput, StepError> {
    turn_with(state, Rolls::likeliest())
}

/// The same, with these rolls.
fn turn_with(state: &BattleState, rolls: Rolls<'_>) -> Result<StepOutput, StepError> {
    let slot = || SlotChoice::Move {
        index: 0,
        target: None,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(), slot()])),
        p2: Some(SideChoice::Slots(vec![slot(), slot()])),
    };
    step(state, &choices, rolls).map_err(|stopped| stopped.error)
}

/// The `cant` lines, as everyone sees them.
fn cant(output: &StepOutput) -> Vec<Vec<Arg>> {
    lines(output, LineKind::Cant)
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

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

fn full_hp(output: &StepOutput, id: PokemonId) -> bool {
    let pokemon = output.state.pokemon(id);
    pokemon.hp() == pokemon.stats().hp
}

#[test]
fn damp_stops_a_foes_explosion() {
    let state = started(
        [
            set("snorlax", "honeygather", &["explosion"], 0),
            plot("snorlax", "honeygather"),
        ],
        [plot("politoed", "damp"), plot("snorlax", "honeygather")],
    );
    let output = turn(&state).unwrap();
    let cant = cant(&output);
    assert_eq!(cant.len(), 1);
    let damp = Effect::Ability(AbilityId::new("damp").unwrap());
    let explosion = Effect::Move(MoveId::new("explosion").unwrap());
    assert_eq!(cant[0].len(), 4);
    assert_eq!(cant[0][1], Arg::Effect(damp));
    assert_eq!(cant[0][2], Arg::Effect(explosion));
    assert!(matches!(cant[0][3], Arg::Tag(Tag::Of, Some(_))));
    // The `move` line is marked `[still]`.
    let used = lines(&output, LineKind::Move);
    let explosion_line = used
        .iter()
        .find(|args| args.get(1) == Some(&Arg::Effect(explosion)))
        .unwrap();
    assert!(explosion_line.contains(&Arg::Tag(Tag::Still, None)));
    assert!(full_hp(&output, P1A));
}

#[test]
fn damp_stops_its_holders_own_explosion() {
    let state = started(
        [
            set("politoed", "damp", &["explosion"], 0),
            plot("snorlax", "honeygather"),
        ],
        [
            plot("snorlax", "honeygather"),
            plot("snorlax", "honeygather"),
        ],
    );
    let output = turn(&state).unwrap();
    assert_eq!(cant(&output).len(), 1);
    assert!(full_hp(&output, P1A));
}

#[test]
fn mold_breaker_ignores_damp() {
    let state = started(
        [
            set("pangoro", "moldbreaker", &["explosion"], 0),
            plot("snorlax", "honeygather"),
        ],
        [plot("politoed", "damp"), plot("snorlax", "honeygather")],
    );
    let output = turn(&state).unwrap();
    assert!(cant(&output).is_empty());
    assert_eq!(output.state.pokemon(P1A).hp(), 0);
}

/// Which Pokémon the only `cant` line names.
fn stopped_by(output: &StepOutput) -> PokemonId {
    let cant = cant(output);
    assert_eq!(cant.len(), 1);
    match &cant[0][0] {
        Arg::Pokemon(pokemon) => pokemon.id,
        other => panic!("not a Pokémon: {other:?}"),
    }
}

#[test]
fn a_roll_settles_two_damps_tied_for_speed() {
    let state = started(
        [
            set("snorlax", "honeygather", &["explosion"], 0),
            plot("snorlax", "honeygather"),
        ],
        [plot("politoed", "damp"), plot("politoed", "damp")],
    );
    let p2 = |index| PokemonId {
        side: SideId::P2,
        index,
    };
    // Without a choice, the likeliest order is the field's.
    assert_eq!(stopped_by(&turn(&state).unwrap()), p2(0));

    let name: RollId = "t1:p1a:explosion:try-move:effect-order".parse().unwrap();
    let damp = EffectName::new("damp").unwrap();
    let order = vec![
        ("p2b".parse().unwrap(), damp),
        ("p2a".parse().unwrap(), damp),
    ];
    let chosen = BTreeMap::from([(name, RollValue::EffectOrder(order))]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let output = turn_with(&state, rolls).unwrap();
    assert_eq!(stopped_by(&output), p2(1));
    let record = output
        .rolls
        .iter()
        .find(|record| record.id == name)
        .unwrap();
    assert!(record.chosen);
    assert_eq!(record.options.len(), 2);
}
