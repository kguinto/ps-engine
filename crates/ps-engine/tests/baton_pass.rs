//! Baton Pass, Shed Tail, Ingrain and Growth: passing stat stages and conditions on to
//! the Pokémon that comes in, Shed Tail's checks, Ingrain's healing, trap and hold on the
//! ground, and Growth stopping in harsh sunlight.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::conditions::{Ingrain, StartOrder, Substitute};
use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, Gender, LineKind, LogEntry, MoveId, NatureId,
    Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Request, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, StepError, StepOutput, step,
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

fn using(index: u8, target: Option<Position>) -> SlotChoice {
    SlotChoice::Move {
        index,
        target,
        mega: false,
    }
}

/// Red's lead uses its move `index`, and everyone else their first.
fn turn(state: &BattleState, index: u8, target: Option<Position>) -> StepOutput {
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![using(index, None), using(0, None)])),
        p2: Some(SideChoice::Slots(vec![using(0, target), using(0, None)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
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

const fn red(index: u8) -> PokemonId {
    PokemonId {
        side: SideId::P1,
        index,
    }
}

fn foes() -> Vec<PokemonSet> {
    vec![
        set("snorlax", &["nastyplot", "roar"]),
        set("machamp", &["nastyplot"]),
    ]
}

#[test]
fn baton_pass_passes_stat_stages_and_ingrain_to_the_pokemon_that_comes_in() {
    let state = started(
        vec![
            set("espeon", &["calmmind", "ingrain", "batonpass"]),
            set("snorlax", &["nastyplot"]),
            set("glaceon", &["icebeam"]),
        ],
        foes(),
    );
    let state = turn(&state, 0, None).state;
    let state = turn(&state, 1, None).state;
    let passing = turn(&state, 2, None);
    let Phase::Awaiting(requests) = passing.state.phase() else {
        panic!("the battle goes on");
    };
    assert!(matches!(&requests.p1, Request::Switch { slots, .. } if slots == &[true, false]));
    let rest = step(
        &passing.state,
        &Choices {
            p1: Some(SideChoice::Slots(vec![SlotChoice::Switch(2)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let (espeon, glaceon) = (rest.state.pokemon(red(0)), rest.state.pokemon(red(2)));
    assert_eq!(glaceon.boosts().spa, 1);
    assert_eq!(glaceon.boosts().spd, 1);
    assert_eq!(espeon.boosts().spa, 0);
    assert!(espeon.volatiles().is_empty());
    let ingrain = glaceon.volatiles().entry::<Ingrain>().expect("passed on");
    // Showdown copies it before the Pokémon counts as on the field, so it has no number.
    assert_eq!(ingrain.order(), StartOrder::NONE);
}

#[test]
fn baton_pass_with_no_one_to_bring_in_fails() {
    let state = started(
        vec![
            set("espeon", &["batonpass"]),
            set("snorlax", &["nastyplot"]),
        ],
        foes(),
    );
    let output = turn(&state, 0, None);
    assert_eq!(lines(&output, LineKind::Fail).len(), 1);
    assert_eq!(output.state.turn(), 2, "the turn didn't stop");
}

#[test]
fn shed_tail_fails_with_no_one_to_bring_in_and_otherwise_makes_a_substitute() {
    let lone = started(
        vec![
            set("sceptile", &["shedtail"]),
            set("snorlax", &["nastyplot"]),
        ],
        foes(),
    );
    let output = turn(&lone, 0, None);
    let fail = lines(&output, LineKind::Fail);
    assert_eq!(fail.len(), 1);
    assert_eq!(fail[0].args.len(), 1, "no `[weak]`");

    let state = started(
        vec![
            set("sceptile", &["shedtail"]),
            set("snorlax", &["nastyplot"]),
            set("gyarados", &["nastyplot"]),
        ],
        foes(),
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![using(0, None), using(0, None)])),
        p2: Some(SideChoice::Slots(vec![using(0, None), using(0, None)])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    // It makes a substitute, says Shed Tail made it, and pays half its HP, rounded up.
    let start = lines(&output, LineKind::VolatileStart);
    assert_eq!(start.len(), 1);
    assert_eq!(start[0].args.len(), 3, "`[from] move: Shed Tail`");
    let max = state.pokemon(red(0)).stats().hp;
    let sceptile = output.state.pokemon(red(0));
    assert_eq!(sceptile.hp(), max - max.div_ceil(2));
    assert!(sceptile.volatiles().get::<Substitute>().is_some());
}

#[test]
fn ingrain_heals_traps_and_holds_its_user_against_roar() {
    let state = started(
        vec![
            set("venusaur", &["ingrain", "growth"]),
            set("snorlax", &["nastyplot"]),
            set("clefable", &["nastyplot"]),
        ],
        foes(),
    );
    let rooted = turn(&state, 0, None);
    assert_eq!(lines(&rooted, LineKind::VolatileStart).len(), 1);
    let venusaur = rooted.state.pokemon(red(0));
    assert!(venusaur.volatiles().get::<Ingrain>().is_some());
    // At full HP, nothing is healed.
    assert!(lines(&rooted, LineKind::Heal).is_empty());

    // Trapped: its player can't switch it out.
    let switching = Choices {
        p1: Some(SideChoice::Slots(vec![
            SlotChoice::Switch(2),
            using(0, None),
        ])),
        p2: Some(SideChoice::Slots(vec![using(0, None), using(0, None)])),
    };
    let refused =
        step(&rooted.state, &switching, Rolls::likeliest()).map_err(|stopped| stopped.error);
    assert!(
        matches!(
            refused,
            Err(StepError::InvalidChoice(_) | StepError::UnavailableChoice(_))
        ),
        "{refused:?}"
    );

    // Roar doesn't move it, and the move doesn't fail.
    let roared = {
        let choices = Choices {
            p1: Some(SideChoice::Slots(vec![using(1, None), using(0, None)])),
            p2: Some(SideChoice::Slots(vec![
                using(1, Some(Position::P1A)),
                using(0, None),
            ])),
        };
        step(&rooted.state, &choices, Rolls::likeliest()).unwrap()
    };
    assert_eq!(roared.state.position(red(0)), Some(Position::P1A));
    assert_eq!(lines(&roared, LineKind::Activate).len(), 1);
    assert!(lines(&roared, LineKind::Fail).is_empty());

    // Using it again fails.
    let again = turn(&rooted.state, 0, None);
    assert_eq!(lines(&again, LineKind::Fail).len(), 1);
}

#[test]
fn ingrain_heals_a_sixteenth_at_the_end_of_the_turn_and_grounds_a_flying_type() {
    let state = started(
        vec![
            set("charizard", &["ingrain"]),
            set("snorlax", &["nastyplot"]),
        ],
        vec![
            set("snorlax", &["earthquake"]),
            set("machamp", &["nastyplot"]),
        ],
    );
    let output = turn(&state, 0, None);
    // Earthquake hits Charizard, which then heals.
    assert!(lines(&output, LineKind::Immune).is_empty());
    let heals = lines(&output, LineKind::Heal);
    assert_eq!(heals.len(), 1);
    let charizard = output.state.pokemon(red(0));
    assert!(charizard.hp() < charizard.stats().hp);
}

/// The state with one Pokémon's HP set, through its saved form: nothing in a battle
/// sets HP to an exact number.
fn with_hp(state: &BattleState, pokemon: PokemonId, hp: u16) -> BattleState {
    let mut saved = serde_json::to_value(state).unwrap();
    let side = usize::from(pokemon.side != SideId::P1);
    saved["sides"][side]["pokemon"][usize::from(pokemon.index)]["hp"] = hp.into();
    serde_json::from_value(saved).unwrap()
}

#[test]
fn shed_tail_fails_weak_at_half_its_hp_rounded_up_or_less() {
    let state = started(
        vec![
            set("sceptile", &["shedtail"]),
            set("snorlax", &["nastyplot"]),
            set("gyarados", &["nastyplot"]),
        ],
        foes(),
    );
    let max = state.pokemon(red(0)).stats().hp;
    assert_eq!(max % 2, 1, "an odd maximum, so rounding up matters");
    let half = max.div_ceil(2);
    let output = turn(&with_hp(&state, red(0), half), 0, None);
    let fail = lines(&output, LineKind::Fail);
    assert_eq!(fail.len(), 1);
    assert_eq!(fail[0].args.len(), 3, "the move and `[weak]`");
    assert_eq!(output.state.pokemon(red(0)).hp(), half, "nothing paid");

    // One more HP and it goes on, leaving 1.
    let output = turn(&with_hp(&state, red(0), half + 1), 0, None);
    assert!(lines(&output, LineKind::Fail).is_empty());
    assert_eq!(output.state.pokemon(red(0)).hp(), 1);
}

#[test]
fn growth_raises_by_one_but_stops_as_unported_in_harsh_sunlight() {
    let team = || vec![set("venusaur", &["growth"]), set("snorlax", &["nastyplot"])];
    let plain = turn(&started(team(), foes()), 0, None);
    assert_eq!(plain.state.pokemon(red(0)).boosts().atk, 1);
    assert_eq!(plain.state.pokemon(red(0)).boosts().spa, 1);

    let mut torkoal = set("torkoal", &["nastyplot"]);
    torkoal.ability = AbilityId::new("drought").unwrap();
    let sunny = started(team(), vec![torkoal, set("machamp", &["nastyplot"])]);
    let stopped = step(
        &sunny,
        &Choices {
            p1: Some(SideChoice::Slots(vec![using(0, None), using(0, None)])),
            p2: Some(SideChoice::Slots(vec![using(0, None), using(0, None)])),
        },
        Rolls::likeliest(),
    )
    .map_err(|stopped| stopped.error);
    assert!(
        matches!(stopped, Err(StepError::Unported(ref what)) if what == "Growth in harsh sunlight"),
        "{stopped:?}"
    );
}
