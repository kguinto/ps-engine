//! Revival Blessing: the switch request partway through the turn to pick whom to
//! revive, the choices refused there, and the revival.
//!
//! These check the engine's own rules. Whether it does them as Showdown does is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::conditions::RevivalBlessing;
use ps_engine::{
    AbilityId, BattleSpec, BattleState, Change, Choices, Gender, LineKind, LogEntry, MoveId,
    NatureId, Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Request, Rolls,
    SideChoice, SideId, Slot, SlotChoice, SpeciesId, StatsTable, StepError, StepOutput, TraceEvent,
    step,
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

fn red(index: u8) -> PokemonId {
    PokemonId {
        side: SideId::P1,
        index,
    }
}

fn slots(slots: &[SlotChoice]) -> SideChoice {
    SideChoice::Slots(slots.to_vec())
}

/// Red's Snorlax uses Memento and faints, and is replaced by the third. Next turn, Red's
/// Pawmot, the fastest, uses Revival Blessing from the right slot.
fn after_revival_blessing() -> BattleState {
    revival_blessing_from(Slot::B)
}

/// As `after_revival_blessing`, with Pawmot in `slot` and the Snorlax that faints beside it.
fn revival_blessing_from(slot: Slot) -> BattleState {
    let snorlax = set("snorlax", &["memento"]);
    let pawmot = set("pawmot", &["nastyplot", "revivalblessing"]);
    let (left, right) = match slot {
        Slot::A => (pawmot, snorlax),
        Slot::B => (snorlax, pawmot),
    };
    let state = started(
        vec![left, right, set("snorlax", &["nastyplot"])],
        vec![
            set("snorlax", &["nastyplot"]),
            set("snorlax", &["nastyplot"]),
        ],
    );
    let both = Some(slots(&[aimed(None), aimed(None)]));
    let turn = step(
        &state,
        &Choices {
            p1: Some(slots(&match slot {
                Slot::A => [aimed(None), aimed(Some(Position::P2A))],
                Slot::B => [aimed(Some(Position::P2A)), aimed(None)],
            })),
            p2: both.clone(),
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let replaced = step(
        &turn.state,
        &Choices {
            p1: Some(slots(&[SlotChoice::Switch(2)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let revival = SlotChoice::Move {
        index: 1,
        target: None,
        mega: false,
    };
    step(
        &replaced.state,
        &Choices {
            p1: Some(slots(&match slot {
                Slot::A => [revival, aimed(None)],
                Slot::B => [aimed(None), revival],
            })),
            p2: both,
        },
        Rolls::likeliest(),
    )
    .unwrap()
    .state
}

#[test]
fn revival_blessing_asks_whom_to_revive_partway_through_the_turn() {
    let state = after_revival_blessing();
    assert_eq!(state.turn(), 2);
    assert_eq!(state.reviving(), Some(Position::P1B));
    // Showdown marks the user's slot with a condition for a turn.
    let mark = state
        .side(SideId::P1)
        .slot_conditions(Slot::B)
        .entry::<RevivalBlessing>()
        .unwrap();
    assert_eq!(mark.duration(), Some(1));
    assert!(state.side(SideId::P1).slot_conditions(Slot::A).is_empty());
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("the battle goes on");
    };
    let Request::Switch { slots, side } = &requests.p1 else {
        panic!("Red chooses whom to revive");
    };
    assert_eq!(slots, &[false, true]);
    assert!(side.pokemon[1].reviving);
    assert!(matches!(requests.p2, Request::Wait { .. }));
}

#[test]
fn only_a_fainted_pokemon_can_be_revived() {
    let state = after_revival_blessing();
    for choice in [
        SlotChoice::Switch(0),
        SlotChoice::Switch(1),
        SlotChoice::Switch(5),
    ] {
        let refused = step(
            &state,
            &Choices {
                p1: Some(slots(&[choice])),
                p2: None,
            },
            Rolls::likeliest(),
        )
        .map_err(|stopped| stopped.error);
        assert!(
            matches!(refused, Err(StepError::InvalidChoice(_))),
            "{choice:?}"
        );
    }
}

#[test]
fn the_pokemon_revived_comes_back_with_half_its_hp_and_the_turn_goes_on() {
    let state = after_revival_blessing();
    for choice in [SlotChoice::Default, SlotChoice::Switch(2)] {
        let rest: StepOutput = step(
            &state,
            &Choices {
                p1: Some(slots(&[choice])),
                p2: None,
            },
            Rolls::likeliest(),
        )
        .unwrap();
        let snorlax = rest.state.pokemon(red(0));
        assert_eq!(snorlax.hp(), snorlax.stats().hp / 2);
        // The revival is traced as an HP change, like any other.
        let revived = rest.trace.iter().any(|event| {
            matches!(event, TraceEvent::Change {
                change: Change::Hp { pokemon, from: 0, to },
                ..
            } if pokemon.id == red(0) && *to == snorlax.stats().hp / 2)
        });
        assert!(revived);
        assert_eq!(rest.state.position(red(0)), None);
        assert_eq!(lines(&rest, LineKind::Heal).len(), 1);
        assert_eq!(lines(&rest, LineKind::Boost).len(), 3);
        assert_eq!(rest.state.reviving(), None);
        assert!(
            rest.state
                .side(SideId::P1)
                .slot_conditions(Slot::B)
                .is_empty()
        );
        assert_eq!(rest.state.turn(), 3);
    }
}

#[test]
fn a_revival_does_not_lower_the_count_of_fainted_pokemon() {
    let state = after_revival_blessing();
    assert_eq!(state.side(SideId::P1).total_fainted(), 1);
    assert_eq!(state.side(SideId::P2).total_fainted(), 0);
    let rest = step(
        &state,
        &Choices {
            p1: Some(slots(&[SlotChoice::Switch(2)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    assert!(rest.state.pokemon(red(0)).hp() > 0);
    assert_eq!(rest.state.side(SideId::P1).total_fainted(), 1);
}

/// What the engine makes of Red's choice after Revival Blessing from the right slot.
fn answer(choice: &[SlotChoice]) -> Result<StepOutput, StepError> {
    step(
        &after_revival_blessing(),
        &Choices {
            p1: Some(slots(choice)),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .map_err(|stopped| stopped.error)
}

#[test]
fn the_slot_not_asked_can_pass_before_the_revival() {
    use SlotChoice::{Default, Pass, Switch};
    for choice in [
        &[Pass, Switch(2)][..],
        &[Pass, Default],
        &[Switch(2), Default],
    ] {
        let rest = answer(choice).unwrap_or_else(|error| panic!("{choice:?}: {error:?}"));
        assert!(rest.state.pokemon(red(0)).hp() > 0, "{choice:?}");
    }
}

#[test]
fn nothing_but_a_pass_can_follow_the_revival_and_it_has_to_come() {
    use SlotChoice::{Default, Pass, Switch};
    // The right slot is the last, so a choice after it is one too many; a pass for
    // the left slot alone revives no one.
    for choice in [
        &[Switch(2), Pass][..],
        &[Switch(2), Switch(2)],
        &[Default, Pass],
        &[Pass],
        &[Pass, Pass, Pass],
    ] {
        assert!(
            matches!(answer(choice), Err(StepError::InvalidChoice(_))),
            "{choice:?}"
        );
    }
}

#[test]
fn a_pass_on_the_revival_is_asked_again_after_each_later_action_until_the_turn_ends() {
    use SlotChoice::Pass;
    // Red has no one on the bench, so Showdown lets the right slot pass, and the user
    // stays marked: Red is asked again after each of the three moves left.
    let mut state = after_revival_blessing();
    for _ in 0..3 {
        state = step(
            &state,
            &Choices {
                p1: Some(slots(&[Pass, Pass])),
                p2: None,
            },
            Rolls::likeliest(),
        )
        .unwrap()
        .state;
        assert_eq!(state.turn(), 2);
        assert_eq!(state.reviving(), Some(Position::P1B));
        let Phase::Awaiting(requests) = state.phase() else {
            panic!("the battle goes on");
        };
        assert!(matches!(&requests.p1, Request::Switch { slots, .. } if slots == &[false, true]));
    }
    // The end of the turn takes the mark off the slot, and Red isn't asked again.
    let next = step(
        &state,
        &Choices {
            p1: Some(slots(&[Pass, Pass])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap()
    .state;
    assert_eq!(next.turn(), 3);
    assert_eq!(next.reviving(), None);
    assert!(next.side(SideId::P1).slot_conditions(Slot::B).is_empty());
    assert_eq!(next.pokemon(red(0)).hp(), 0);
}

#[test]
fn from_the_left_slot_the_right_can_pass_after_the_revival() {
    use SlotChoice::{Default, Pass, Switch};
    let state = revival_blessing_from(Slot::A);
    assert_eq!(state.reviving(), Some(Position::P1A));
    let answer = |choice: &[SlotChoice]| {
        step(
            &state,
            &Choices {
                p1: Some(slots(choice)),
                p2: None,
            },
            Rolls::likeliest(),
        )
        .map_err(|stopped| stopped.error)
    };
    // The Snorlax that fainted is third in the lineup, and second in the team.
    for choice in [
        &[Switch(2), Pass][..],
        &[Switch(2)],
        &[Default],
        &[Switch(2), Default],
    ] {
        let rest = answer(choice).unwrap_or_else(|error| panic!("{choice:?}: {error:?}"));
        assert!(rest.state.pokemon(red(1)).hp() > 0, "{choice:?}");
    }
    for choice in [
        &[Pass, Switch(2)][..],
        &[Default, Pass],
        &[Switch(2), Switch(2)],
    ] {
        assert!(
            matches!(answer(choice), Err(StepError::InvalidChoice(_))),
            "{choice:?}"
        );
    }
}

#[test]
fn a_state_saved_without_the_newer_optional_fields_still_loads() {
    // While Red chooses whom to revive, neither the Pokémon left off the field in its slot
    // nor a revival asked for with other switches is there, so neither is written, as in
    // a state saved before those fields existed.
    let state = after_revival_blessing();
    let mut saved = serde_json::to_value(&state).unwrap();
    let fields = saved.as_object_mut().unwrap();
    assert!(fields.contains_key("rest_of_turn"));
    assert!(!fields.contains_key("off_field_in_slot"));
    assert!(fields["rest_of_turn"].get("reviving").is_none());
    let loaded: BattleState = serde_json::from_value(saved).unwrap();
    assert_eq!(loaded, state);
}
