//! Flash Fire: taking a Fire move to start a boost to its holder's Fire moves.
//!
//! Whether it acts as Showdown's does is checked against recordings of Showdown, in
//! `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, Effect, GameType, Gender, LineKind, LogEntry,
    MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, StepOutput, Tag, TraceEvent, step,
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

fn ability(id: &str) -> Effect {
    Effect::Ability(AbilityId::new(id).unwrap())
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};
const P2B: PokemonId = PokemonId {
    side: SideId::P2,
    index: 1,
};

/// A turn in which `p2a` uses its first move at `p1a`, and everyone else their first
/// move, `p1a`'s at `p2a`.
fn hit_back(state: &BattleState) -> StepOutput {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(Some(Position::P2A)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            slot(Some(Position::P1A)),
            slot(None),
        ])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

#[test]
fn flash_fire_takes_a_fire_move_and_boosts_its_holders_fire_moves() {
    let state = started(
        [
            set("arcanine", "flashfire", &["firepunch"]),
            plot("snorlax"),
        ],
        [
            set("charizard", "honeygather", &["flamethrower"]),
            plot("snorlax"),
        ],
    );
    let first = hit_back(&state);
    // Charizard is faster: its Flamethrower starts Flash Fire and does nothing else.
    assert_eq!(
        first.state.pokemon(P1A).hp(),
        first.state.pokemon(P1A).stats().hp
    );
    let started_lines = lines(&first, LineKind::VolatileStart);
    assert_eq!(started_lines.len(), 1);
    assert_eq!(started_lines[0][1], Arg::Effect(ability("flashfire")));
    let boosted = first.state.pokemon(P1A).volatiles();
    assert!(boosted.get::<ps_engine::conditions::FlashFire>().is_some());
    // Arcanine's Fire Punch then attacks with half again its Attack.
    let attack = first
        .trace
        .iter()
        .find_map(|event| match event {
            TraceEvent::Damage { calculation, .. } if calculation.target.looks_like == P2A => {
                calculation
                    .steps
                    .iter()
                    .find(|step| step.name == "attack")
                    .cloned()
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(attack.modifier, Some(6144));
    assert_eq!(attack.effects, [ability("flashfire")]);

    // A second Fire move only meets immunity.
    let second = hit_back(&first.state);
    let immune = lines(&second, LineKind::Immune);
    assert_eq!(immune.len(), 1);
    assert_eq!(
        immune[0][1],
        Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(ability("flashfire")))))
    );
    assert!(lines(&second, LineKind::VolatileStart).is_empty());
}

#[test]
fn flash_fire_leaves_other_moves_alone() {
    let state = started(
        [
            set("arcanine", "flashfire", &["nastyplot"]),
            plot("snorlax"),
        ],
        [
            set("charizard", "honeygather", &["airslash"]),
            plot("snorlax"),
        ],
    );
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
        p2: Some(SideChoice::Slots(vec![
            slot(Some(Position::P1A)),
            slot(None),
        ])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let arcanine = output.state.pokemon(P1A);
    assert!(arcanine.hp() < arcanine.stats().hp);
    assert!(
        arcanine
            .volatiles()
            .get::<ps_engine::conditions::FlashFire>()
            .is_none()
    );
}

#[test]
fn once_flash_fire_takes_a_spread_move_no_other_target_rolls_for_accuracy() {
    // Heat Wave hits both foes. Whichever side Flash Fire is on, Showdown makes the move
    // unable to miss before any accuracy roll, so the other foe isn't rolled for.
    for flash_fire_left in [true, false] {
        let arcanine = set("arcanine", "flashfire", &["nastyplot"]);
        let p2 = if flash_fire_left {
            [arcanine, plot("snorlax")]
        } else {
            [plot("snorlax"), arcanine]
        };
        let state = started(
            [
                set("charizard", "honeygather", &["heatwave"]),
                plot("garchomp"),
            ],
            p2,
        );
        let slot = |target| SlotChoice::Move {
            index: 0,
            target,
            mega: false,
        };
        let choices = Choices {
            p1: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
            p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
        };
        let output = step(&state, &choices, Rolls::likeliest()).unwrap();
        let names: Vec<String> = output.rolls.iter().map(|r| r.id.to_string()).collect();
        assert!(
            !names.iter().any(|name| name.ends_with("accuracy")),
            "{flash_fire_left}: {names:?}"
        );
        let snorlax = if flash_fire_left { P2B } else { P2A };
        let hurt = output.state.pokemon(snorlax);
        assert!(hurt.hp() < hurt.stats().hp, "{flash_fire_left}");
    }

    // Without Flash Fire, both foes are rolled for.
    let state = started(
        [
            set("charizard", "honeygather", &["heatwave"]),
            plot("garchomp"),
        ],
        [plot("snorlax"), plot("arcanine")],
    );
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let accuracy = output
        .rolls
        .iter()
        .filter(|r| r.id.to_string().ends_with("accuracy"))
        .count();
    assert_eq!(accuracy, 2);
}
