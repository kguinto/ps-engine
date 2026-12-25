//! Abilities that change whether a move hits, or stop stats being lowered: Compound
//! Eyes, Sand Veil, Snow Cloak, Keen Eye and Flower Veil.
//!
//! A move's chance to hit is read from its accuracy roll's odds. Whether the abilities
//! act as Showdown's do is checked against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, Choices, Effect, GameType, Gender,
    LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position,
    RegulationId, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StepError,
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

fn plot(species: &str) -> PokemonSet {
    set(species, "honeygather", &["nastyplot"])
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

/// A turn in which everyone uses their first move: `p1a` at `p2a` if it's given a
/// target, and the rest at nobody in particular.
fn turn(state: &BattleState, aimed: bool) -> Result<StepOutput, StepError> {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(aimed.then_some(Position::P2A)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    step(state, &choices, Rolls::likeliest()).map_err(|stopped| stopped.error)
}

/// `p1a`'s chance to hit `p2a` with its first move, out of 100.
fn chance(output: &StepOutput, move_id: &str) -> u32 {
    let name = format!("t1:p1a:{move_id}:p2a:accuracy");
    let roll = output
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == name)
        .unwrap_or_else(|| panic!("no {name}"));
    let hits = &roll.options[0].odds;
    assert_eq!(hits.denominator, 100);
    hits.numerator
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

const TARGET: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

#[test]
fn compound_eyes_raises_accuracy_by_30_percent() {
    let with = |ability| {
        let state = started(
            [set("ampharos", ability, &["focusblast"]), plot("snorlax")],
            [plot("snorlax"), plot("snorlax")],
        );
        chance(&turn(&state, true).unwrap(), "focusblast")
    };
    assert_eq!(with("honeygather"), 70);
    // 70 × 5325/4096 = 91.0, rounded down.
    assert_eq!(with("compoundeyes"), 91);
}

#[test]
fn sand_veil_and_snow_cloak_lower_accuracy_only_in_their_weather() {
    let with = |ability, partner| {
        let state = started(
            [
                set("kangaskhan", "honeygather", &["focusblast"]),
                plot("snorlax"),
            ],
            [
                set("glaceon", ability, &["nastyplot"]),
                set("abomasnow", partner, &["nastyplot"]),
            ],
        );
        chance(&turn(&state, true).unwrap(), "focusblast")
    };
    // 70 × 3277/4096 = 56.0, rounded down.
    assert_eq!(with("snowcloak", "snowwarning"), 56);
    assert_eq!(with("snowcloak", "sandstream"), 70);
    assert_eq!(with("sandveil", "sandstream"), 56);
    assert_eq!(with("sandveil", "snowwarning"), 70);
}

#[test]
fn compound_eyes_and_snow_cloak_chain() {
    let state = started(
        [
            set("ampharos", "compoundeyes", &["focusblast"]),
            plot("snorlax"),
        ],
        [
            set("glaceon", "snowcloak", &["nastyplot"]),
            set("abomasnow", "snowwarning", &["nastyplot"]),
        ],
    );
    // 5325 × 3277 / 4096 = 4260 in 4096ths; 70 × 4260/4096 = 72.8, rounded to 73.
    assert_eq!(chance(&turn(&state, true).unwrap(), "focusblast"), 73);
}

#[test]
fn keen_eye_ignores_evasion() {
    // The target uses Double Team on the first turn, after which it's two stages harder
    // to hit for anyone but Keen Eye's holder.
    let with = |ability| {
        let state = started(
            [set("pidgeot", ability, &["focusblast"]), plot("snorlax")],
            [
                set("snorlax", "honeygather", &["doubleteam"]),
                plot("snorlax"),
            ],
        );
        let first = turn(&state, true).unwrap();
        assert_eq!(
            first.state.pokemon(TARGET).boosts().get(BoostStat::Evasion),
            1
        );
        let second = turn(&first.state, true).unwrap();
        let name = "t2:p1a:focusblast:p2a:accuracy";
        let roll = second
            .rolls
            .iter()
            .find(|roll| roll.id.to_string() == name)
            .unwrap();
        roll.options[0].odds.numerator
    };
    // One stage of evasion: 70 × 3/4 = 52.
    assert_eq!(with("honeygather"), 52);
    assert_eq!(with("keeneye"), 70);
}

#[test]
fn keen_eye_stops_others_lowering_accuracy_silently_for_a_side_effect() {
    let state = started(
        [
            set("kangaskhan", "honeygather", &["mudslap"]),
            plot("snorlax"),
        ],
        [set("pidgeot", "keeneye", &["nastyplot"]), plot("snorlax")],
    );
    let output = turn(&state, true).unwrap();
    let pidgeot = output.state.pokemon(TARGET);
    assert_eq!(pidgeot.boosts().get(BoostStat::Accuracy), 0);
    // Mud-Slap lowers accuracy as a side effect, so nothing is said.
    assert!(lines(&output, LineKind::Fail).is_empty());
}

#[test]
fn flower_veil_blocks_drops_to_grass_types_beside_it() {
    let with = |target: &str| {
        let state = started(
            [
                set("kangaskhan", "honeygather", &["charm"]),
                plot("snorlax"),
            ],
            [plot(target), set("florges", "flowerveil", &["nastyplot"])],
        );
        turn(&state, true).unwrap()
    };
    let grass = with("venusaur");
    assert_eq!(grass.state.pokemon(TARGET).boosts().get(BoostStat::Atk), 0);
    let block = lines(&grass, LineKind::Block);
    assert_eq!(block.len(), 1);
    let flower_veil = Effect::Ability(AbilityId::new("flowerveil").unwrap());
    assert_eq!(block[0][1], Arg::Effect(flower_veil));
    assert!(matches!(block[0][2], Arg::Tag(Tag::Of, Some(_))));

    // Charm lowers Attack by two, unless the target isn't a Grass type.
    let other = with("snorlax");
    assert_eq!(other.state.pokemon(TARGET).boosts().get(BoostStat::Atk), -2);
    assert!(lines(&other, LineKind::Block).is_empty());
}

#[test]
fn flower_veil_keeps_a_status_off_a_grass_type_beside_it() {
    let state = started(
        [
            set("kangaskhan", "honeygather", &["thunderwave"]),
            plot("snorlax"),
        ],
        [
            plot("venusaur"),
            set("florges", "flowerveil", &["nastyplot"]),
        ],
    );
    let output = turn(&state, true).unwrap();
    assert_eq!(output.state.pokemon(TARGET).status(), None);
    // Thunder Wave has no side effects, so Flower Veil says so, and the move doesn't
    // say it failed as well.
    assert_eq!(lines(&output, LineKind::Block).len(), 1);
    assert!(lines(&output, LineKind::Fail).is_empty());
}

#[test]
fn a_tie_between_flower_veil_and_clear_body_is_rolled() {
    // Venusaur and Meganium are equally fast, so Showdown orders Clear Body and Flower
    // Veil at random, and only the first says it kept the drop out. The likeliest order
    // is the one the handlers were found in: the target's own first.
    let state = started(
        [
            set("kangaskhan", "honeygather", &["charm"]),
            plot("snorlax"),
        ],
        [
            set("venusaur", "clearbody", &["nastyplot"]),
            set("meganium", "flowerveil", &["nastyplot"]),
        ],
    );
    let output = turn(&state, true).unwrap();
    let roll = output
        .rolls
        .iter()
        .find(|roll| roll.id.to_string() == "t1:p2a:charm:try-boost:effect-order");
    assert!(roll.is_some(), "the tie is rolled by name");
    assert_eq!(lines(&output, LineKind::Fail).len(), 1);
    assert!(lines(&output, LineKind::Block).is_empty());
}
