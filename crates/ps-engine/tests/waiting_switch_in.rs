//! The effects of a Pokémon that came in partway through the turn, waiting behind a move
//! moved up: what the engine refuses while they wait.
//!
//! In most, Red's Jolteon uses Round on Blue's Milotic, which moves Red's slower Round
//! up, and Milotic's Eject Button asks Blue for a switch. The Pokémon Blue brings in
//! waits for its effects until the Round moved up has gone. In the last, Emergency Exit
//! asks for the switch, after Round, and Red revives a Pokémon with Revival Blessing in
//! the same request. Whether the engine does the rest as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, Gender, ItemId, MoveId, NatureId, PlayerSpec,
    PokemonSet, Position, RegulationId, Rolls, SideChoice, SlotChoice, SpeciesId, StatsTable,
    StepError, step,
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

/// A battle at its first turn on the newest patch, each side bringing its whole team in
/// order.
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

/// Plays the turn with Red's lead, Jolteon, using Round on Milotic, and Red's second
/// Pokémon using it on `aim`, then Blue bringing in its third, `newcomer`, after
/// Milotic's Eject Button; gives the error the engine stops with.
fn refused(red: Vec<PokemonSet>, aim: Position, newcomer: PokemonSet) -> StepError {
    let state = started(
        red,
        vec![
            set("milotic", "competitive", Some("ejectbutton"), &["recover"]),
            set("umbreon", "synchronize", None, &["moonlight"]),
            newcomer,
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(Some(aim)),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
    let switch = Choices {
        p1: None,
        p2: Some(SideChoice::Slots(vec![SlotChoice::Switch(2)])),
    };
    step(&turn.state, &switch, Rolls::likeliest())
        .unwrap_err()
        .error
}

fn unported(with: &str) -> StepError {
    StepError::Unported(
        format!(
            "the effects of a Pokémon that came in partway through the turn waiting behind a move moved up, with {with}"
        )
        .into(),
    )
}

fn jolteon(item: Option<&str>) -> PokemonSet {
    set("jolteon", "voltabsorb", item, &["round"])
}

fn snorlax() -> PokemonSet {
    set("snorlax", "thickfat", None, &["round"])
}

fn gyarados(item: Option<&str>) -> PokemonSet {
    set("gyarados", "intimidate", item, &["dragondance"])
}

fn bench() -> PokemonSet {
    set("umbreon", "synchronize", None, &["moonlight"])
}

#[test]
fn a_switch_request_while_they_wait_is_unported() {
    // Snorlax's Round moved up hits Red's own Jolteon, whose Eject Button asks Red for a
    // switch: Showdown's next `runSwitch` would gather both newcomers.
    let error = refused(
        vec![jolteon(Some("ejectbutton")), snorlax(), bench()],
        Position::P1A,
        gyarados(None),
    );
    assert_eq!(error, unported("a switch request"));
}

#[test]
fn a_pokemon_forced_out_while_they_wait_is_unported() {
    // Snorlax's Round moved up hits Gyarados, whose Red Card forces Snorlax out: Showdown
    // runs `runSwitch` for the one dragged in inside the move, gathering Gyarados.
    let error = refused(
        vec![jolteon(None), snorlax(), bench()],
        Position::P2A,
        gyarados(Some("redcard")),
    );
    assert_eq!(error, unported("a Pokémon forced out"));
}

#[test]
fn a_newcomer_fainted_before_its_effects_is_unported() {
    // Porygon-Z's Round moved up, from Choice Specs, knocks out Alakazam.
    let error = refused(
        vec![
            jolteon(None),
            set("porygonz", "adaptability", Some("choicespecs"), &["round"]),
        ],
        Position::P2A,
        set("alakazam", "synchronize", None, &["calmmind"]),
    );
    assert_eq!(
        error,
        unported("a Pokémon that fainted or left before them")
    );
}

#[test]
fn commander_on_the_field_while_they_wait_is_unported() {
    // Commander waits for `runSwitch` only while it's next in Showdown's queue.
    let error = refused(
        vec![jolteon(None), snorlax()],
        Position::P2A,
        set("tatsugiri", "commander", None, &["dragonpulse"]),
    );
    assert_eq!(error, unported("a Pokémon with Commander on the field"));
}

/// Plays the steps in `choices`, each with Red's and Blue's choices, and gives the
/// result of the last.
fn play(mut state: BattleState, choices: &[[Option<Vec<SlotChoice>>; 2]]) -> Result<(), StepError> {
    let (last, before) = choices.split_last().expect("a step to play");
    let side = |slots: &Option<Vec<SlotChoice>>| slots.clone().map(SideChoice::Slots);
    for [p1, p2] in before {
        let choices = Choices {
            p1: side(p1),
            p2: side(p2),
        };
        state = step(&state, &choices, Rolls::likeliest()).unwrap().state;
    }
    let [p1, p2] = last;
    let choices = Choices {
        p1: side(p1),
        p2: side(p2),
    };
    step(&state, &choices, Rolls::likeliest())
        .map(|_| ())
        .map_err(|stopped| stopped.error)
}

#[test]
fn a_revival_with_revival_blessing_before_them_is_unported() {
    // Red's Pawmot halves Golisopod's HP with Super Fang, and Cofagrigus faints from
    // Memento, staying in its slot. Next turn Pawmot uses Revival Blessing and Red passes.
    // Golisopod's Round moves Snorlax's up, and its Life Orb takes it to half HP, so
    // Emergency Exit asks Blue for a switch, and Red is asked again whom to revive. In
    // Showdown, Gyarados comes in, Cofagrigus revives, Snorlax's Round goes before
    // Cofagrigus, the slower, switches back in, and only then does Intimidate act.
    let pawmot = PokemonSet {
        nature: NatureId::new("brave").unwrap(),
        ..set(
            "pawmot",
            "voltabsorb",
            None,
            &["revivalblessing", "superfang"],
        )
    };
    let cofagrigus = PokemonSet {
        nature: NatureId::new("brave").unwrap(),
        ..set("cofagrigus", "mummy", None, &["memento", "protect"])
    };
    let mut golisopod = set(
        "golisopod",
        "emergencyexit",
        Some("lifeorb"),
        &["round", "swordsdance"],
    );
    // 151 HP, so that Super Fang leaves it above half.
    golisopod.stat_points.hp = 1;
    let state = started(
        vec![pawmot, cofagrigus],
        vec![
            golisopod,
            set("snorlax", "thickfat", None, &["round", "amnesia"]),
            gyarados(None),
        ],
    );
    let moves = |first: SlotChoice, second: SlotChoice| Some(vec![first, second]);
    let index = |index: u8, target: Option<Position>| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let result = play(
        state,
        &[
            [
                moves(index(1, Some(Position::P2A)), index(0, Some(Position::P2A))),
                moves(index(1, None), index(1, None)),
            ],
            [
                moves(index(0, None), SlotChoice::Pass),
                moves(index(0, Some(Position::P1A)), index(0, Some(Position::P1A))),
            ],
            [Some(vec![SlotChoice::Pass]), None],
            [
                Some(vec![SlotChoice::Switch(1)]),
                Some(vec![SlotChoice::Switch(2)]),
            ],
        ],
    );
    assert_eq!(
        result,
        Err(unported(
            "a revival by Revival Blessing, or a pass on it, before them"
        ))
    );
}
