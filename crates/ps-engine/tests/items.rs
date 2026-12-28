//! Items that act during an attack: those that change its numbers, those used up or eaten
//! as it hits, and those that act once it's done.
//!
//! These check the engine's own rules, its lines and the names of its rolls. Whether it
//! matches Showdown is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, CalculationStep, Choices, Effect, GameType, Gender,
    ItemId, Line, LineKind, LogEntry, MoveId, NatureId, Odds, PatchId, PlayerSpec, PokemonId,
    PokemonSet, Position, Question, RegulationId, Rest, RollId, RollValue, Rolls, SideChoice,
    SideId, SlotChoice, SpeciesId, StatsTable, StepError, StepOutput, Tag, TraceEvent, step,
};

fn set(species: &str, item: Option<&str>, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new("honeygather").unwrap(),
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

/// A battle at its first turn: `attacker` and Metagross against `target` and Garchomp.
/// The partners only know Nasty Plot.
fn started(attacker: PokemonSet, target: PokemonSet) -> BattleState {
    let plot = |species| set(species, None, &["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            player("Red", vec![attacker, plot("metagross")]),
            player("Blue", vec![target, plot("garchomp")]),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = || Some(SideChoice::Team(vec![0, 1]));
    let teams = Choices {
        p1: team(),
        p2: team(),
    };
    step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state
}

/// The attacker uses its first move at the Pokémon in `p2a`, and everyone else their
/// first, with these rolls chosen by name and the rest the likeliest.
fn attack(state: &BattleState, chosen: &[(&str, RollValue)]) -> StepOutput {
    attack_at(state, Some(Position::P2A), chosen)
}

/// The same, aimed at `target`, or with no target chosen.
fn attack_at(
    state: &BattleState,
    target: Option<Position>,
    chosen: &[(&str, RollValue)],
) -> StepOutput {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(target), slot(None)])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
}

const ATTACKER: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const TARGET: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

/// Every line, with exact HP.
fn lines(output: &StepOutput) -> Vec<&Line> {
    output
        .log
        .iter()
        .map(|entry| match entry {
            LogEntry::Line(line) => line,
            LogEntry::Split { secret, .. } => secret,
        })
        .collect()
}

/// The lines of a kind about a Pokémon.
fn lines_about(output: &StepOutput, kind: LineKind, pokemon: PokemonId) -> Vec<&Line> {
    lines(output)
        .into_iter()
        .filter(|line| {
            line.kind == kind
                && matches!(line.args.first(), Some(Arg::Pokemon(p)) if p.looks_like == pokemon)
        })
        .collect()
}

/// A step of the first damage calculation.
fn calculation_step<'a>(output: &'a StepOutput, name: &str) -> &'a CalculationStep {
    output
        .trace
        .iter()
        .find_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => Some(calculation),
            _ => None,
        })
        .expect("a damage calculation")
        .steps
        .iter()
        .find(|step| step.name == name)
        .unwrap_or_else(|| panic!("no {name} step"))
}

/// The odds of a roll that something happens.
fn odds(output: &StepOutput, name: &str) -> Odds {
    let record = output
        .rolls
        .iter()
        .find(|record| record.id.to_string() == name)
        .unwrap_or_else(|| panic!("no roll {name}"));
    record
        .options
        .iter()
        .find(|option| option.value == RollValue::Happens(true))
        .unwrap()
        .odds
}

fn item(id: &str) -> Effect {
    Effect::Item(ItemId::new(id).unwrap())
}

fn hp(output: &StepOutput, id: PokemonId) -> u16 {
    output.state.pokemon(id).hp()
}

fn max_hp(state: &BattleState, id: PokemonId) -> u16 {
    state.pokemon(id).stats().hp
}

#[test]
fn charcoal_strengthens_fire_moves_before_helping_hand() {
    let snorlax = set("snorlax", None, &["nastyplot"]);
    let fire = attack(
        &started(
            set("arcanine", Some("charcoal"), &["flamethrower"]),
            snorlax.clone(),
        ),
        &[],
    );
    let power = calculation_step(&fire, "base-power");
    assert_eq!(power.modifier, Some(4915));
    assert_eq!(power.effects, [item("charcoal")]);
    // 90 × 4915/4096 = 107.99…, rounded halves down.
    assert_eq!(power.to, 108);

    let dark = attack(
        &started(set("arcanine", Some("charcoal"), &["crunch"]), snorlax),
        &[],
    );
    assert_eq!(calculation_step(&dark, "base-power").modifier, None);
}

#[test]
fn scope_lens_raises_the_critical_hit_stage() {
    let snorlax = set("snorlax", None, &["nastyplot"]);
    let output = attack(
        &started(set("kangaskhan", Some("scopelens"), &["slash"]), snorlax),
        &[],
    );
    let stage = calculation_step(&output, "crit-stage");
    assert_eq!((stage.from, stage.to), (Some(2), 3));
    assert_eq!(stage.effects, [item("scopelens")]);
    let odds = odds(&output, "t1:p1a:slash:p2a:crit");
    assert_eq!((odds.numerator, odds.denominator), (1, 2));
}

#[test]
fn assault_vest_raises_special_defense_and_disables_status_moves() {
    let vest = set("snorlax", Some("assaultvest"), &["nastyplot", "bodyslam"]);
    let state = started(set("arcanine", None, &["flamethrower"]), vest);
    let moves = state.pokemon(TARGET).moves();
    assert!(moves[0].disabled, "Nasty Plot is a status move");
    assert!(!moves[1].disabled);

    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(0, Some(Position::P2A)),
            slot(0, None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            slot(1, Some(Position::P1B)),
            slot(0, None),
        ])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let defense = calculation_step(&output, "defense");
    assert_eq!(defense.effects, [item("assaultvest")]);
    assert_eq!(defense.modifier, Some(6144));
    // 130 × 1.5.
    assert_eq!(defense.to, 195);
}

#[test]
fn wide_lens_and_bright_powder_change_accuracy_before_stages() {
    let accuracy = |attacker_item, target_item| {
        let output = attack(
            &started(
                set("machamp", attacker_item, &["focusblast"]),
                set("snorlax", target_item, &["nastyplot"]),
            ),
            &[],
        );
        odds(&output, "t1:p1a:focusblast:p2a:accuracy").numerator
    };
    assert_eq!(accuracy(None, None), 70);
    // 70 × 4505/4096 = 76.99…
    assert_eq!(accuracy(Some("widelens"), None), 77);
    // 70 × 3686/4096 = 62.99…
    assert_eq!(accuracy(None, Some("brightpowder")), 63);
    // Chained to 4054/4096: 69.28…
    assert_eq!(accuracy(Some("widelens"), Some("brightpowder")), 69);
}

#[test]
fn life_orb_strengthens_an_attack_and_hurts_its_holder_once() {
    let state = started(
        set("garchomp", Some("lifeorb"), &["rockslide"]),
        set("snorlax", None, &["nastyplot"]),
    );
    let output = attack_at(&state, None, &[]);
    let last = calculation_step(&output, "final");
    assert_eq!(last.modifier, Some(5324));
    assert_eq!(last.effects, [item("lifeorb")]);
    // Rock Slide hits both foes, and Life Orb hurts once.
    let hurt = lines_about(&output, LineKind::Damage, ATTACKER);
    assert_eq!(hurt.len(), 1);
    assert_eq!(
        hurt[0].args[2],
        Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(item("lifeorb")))))
    );
    let max = max_hp(&state, ATTACKER);
    assert_eq!(hp(&output, ATTACKER), max - max / 10);

    // Not if the attack misses everyone.
    let missed = attack_at(
        &state,
        None,
        &[
            ("t1:p1a:rockslide:p2a:accuracy", RollValue::Happens(false)),
            ("t1:p1a:rockslide:p2b:accuracy", RollValue::Happens(false)),
        ],
    );
    assert_eq!(hp(&missed, ATTACKER), max);
}

#[test]
fn shell_bell_heals_an_eighth_of_the_damage_dealt() {
    let state = started(
        set("kangaskhan", Some("shellbell"), &["doubleedge"]),
        set("snorlax", None, &["nastyplot"]),
    );
    let output = attack(&state, &[]);
    let dealt = u32::from(max_hp(&state, TARGET) - hp(&output, TARGET));
    // Recoil is a third of the damage, rounded to the nearest.
    let recoil = (dealt * 2 + 3) / 6;
    let healed = (dealt / 8).max(1);
    let max = u32::from(max_hp(&state, ATTACKER));
    assert_eq!(u32::from(hp(&output, ATTACKER)), max - recoil + healed);
    let heal = lines_about(&output, LineKind::Heal, ATTACKER);
    assert_eq!(heal.len(), 1);
    assert_eq!(
        heal[0].args[2..],
        [
            Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(item("shellbell"))))),
            Arg::Tag(Tag::Of, Some(Box::new(heal_source(&output)))),
        ]
    );
}

/// The Pokémon in `p2a`, as a line names it.
fn heal_source(output: &StepOutput) -> Arg {
    lines_about(output, LineKind::Damage, TARGET)[0].args[0].clone()
}

#[test]
fn kings_rock_adds_a_chance_to_flinch_unless_the_move_has_one() {
    let snorlax = || set("snorlax", None, &["nastyplot"]);
    let output = attack(
        &started(
            set("kangaskhan", Some("kingsrock"), &["quickattack"]),
            snorlax(),
        ),
        &[],
    );
    let odds = odds(&output, "t1:p1a:quickattack:p2a:flinch");
    assert_eq!((odds.numerator, odds.denominator), (10, 100));

    let output = attack(
        &started(
            set("metagross", Some("kingsrock"), &["ironhead"]),
            snorlax(),
        ),
        &[],
    );
    let flinches: Vec<_> = output
        .rolls
        .iter()
        .filter(|record| record.id.to_string().ends_with(":flinch"))
        .collect();
    assert_eq!(flinches.len(), 1);
    let odds = self::odds(&output, "t1:p1a:ironhead:p2a:flinch");
    assert_eq!(odds.numerator, 20);
}

#[test]
fn a_resist_berry_is_eaten_to_halve_a_super_effective_hit() {
    let state = started(
        set("arcanine", None, &["flamethrower"]),
        set("metagross", Some("occaberry"), &["nastyplot"]),
    );
    let output = attack(&state, &[]);
    let ends = lines_about(&output, LineKind::EndItem, TARGET);
    let occa = Arg::Effect(item("occaberry"));
    assert_eq!(ends.len(), 2);
    assert_eq!(ends[0].args[1..], [occa.clone(), Arg::Tag(Tag::Eat, None)]);
    assert_eq!(ends[1].args[1..], [occa, Arg::Tag(Tag::Weaken, None)]);
    let last = calculation_step(&output, "final");
    assert_eq!(last.modifier, Some(2048));
    assert_eq!(output.state.pokemon(TARGET).item(), None);

    // Not for a hit that isn't super effective, but Chilan Berry halves any Normal hit.
    let neutral = attack(
        &started(
            set("arcanine", None, &["flamethrower"]),
            set("snorlax", Some("occaberry"), &["nastyplot"]),
        ),
        &[],
    );
    assert!(lines_about(&neutral, LineKind::EndItem, TARGET).is_empty());
    let chilan = attack(
        &started(
            set("kangaskhan", None, &["bodyslam"]),
            set("snorlax", Some("chilanberry"), &["nastyplot"]),
        ),
        &[],
    );
    assert_eq!(lines_about(&chilan, LineKind::EndItem, TARGET).len(), 2);
}

#[test]
fn a_sitrus_berry_is_eaten_once_its_holder_is_down_to_half() {
    let state = started(
        set("machamp", None, &["drainpunch"]),
        set("snorlax", Some("sitrusberry"), &["nastyplot"]),
    );
    let output = attack(&state, &[]);
    let max = max_hp(&state, TARGET);
    let damage = lines_about(&output, LineKind::Damage, TARGET);
    let Arg::Hp(after_hit) = &damage[0].args[1] else {
        panic!("{damage:?}")
    };
    assert!(
        after_hit.hp > 0 && after_hit.hp <= max / 2,
        "the hit has to take half: {after_hit:?}"
    );
    let ends = lines_about(&output, LineKind::EndItem, TARGET);
    assert_eq!(ends[0].args[2], Arg::Tag(Tag::Eat, None));
    assert_eq!(hp(&output, TARGET), after_hit.hp + max / 4);
    assert_eq!(output.state.pokemon(TARGET).item(), None);
}

#[test]
fn a_normal_gem_is_used_up_to_strengthen_a_normal_attack() {
    let state = started(
        set("kangaskhan", Some("normalgem"), &["quickattack"]),
        set("snorlax", None, &["nastyplot"]),
    );
    let output = attack(&state, &[]);
    let ends = lines_about(&output, LineKind::EndItem, ATTACKER);
    assert_eq!(
        ends[0].args[1..],
        [
            Arg::Effect(item("normalgem")),
            Arg::Tag(Tag::From, Some(Box::new(Arg::Text("gem".into())))),
            Arg::Tag(Tag::Move, Some(Box::new(Arg::Text("Quick Attack".into())))),
        ]
    );
    let power = calculation_step(&output, "base-power");
    assert_eq!(power.modifier, Some(5325));
    assert_eq!(output.state.pokemon(ATTACKER).item(), None);
    // Its condition ends with the turn.
    assert!(output.state.pokemon(ATTACKER).volatiles().is_empty());

    let other = attack(
        &started(
            set("kangaskhan", Some("normalgem"), &["crunch"]),
            set("snorlax", None, &["nastyplot"]),
        ),
        &[],
    );
    assert!(lines_about(&other, LineKind::EndItem, ATTACKER).is_empty());
}

#[test]
fn focus_sash_leaves_its_holder_with_one_hp_from_full() {
    let state = started(
        set("machamp", None, &["closecombat"]),
        set("pikachu", Some("focussash"), &["nastyplot"]),
    );
    let output = attack(&state, &[]);
    assert_eq!(hp(&output, TARGET), 1);
    let ends = lines_about(&output, LineKind::EndItem, TARGET);
    assert_eq!(ends[0].args[1..], [Arg::Effect(item("focussash"))]);
    // The item is used up before the damage is written.
    let kinds: Vec<_> = lines(&output)
        .into_iter()
        .filter(|line| matches!(line.kind, LineKind::EndItem | LineKind::Damage))
        .map(|line| line.kind)
        .collect();
    assert_eq!(kinds, [LineKind::EndItem, LineKind::Damage]);
}

#[test]
fn with_sheer_force_life_orb_doesnt_hurt_and_kings_rock_still_adds_a_flinch() {
    let sheer_force = |item| {
        let mut attacker = set("kangaskhan", Some(item), &["crunch"]);
        attacker.ability = AbilityId::new("sheerforce").unwrap();
        attacker
    };
    let snorlax = || set("snorlax", None, &["nastyplot"]);

    // Crunch's side effect is taken away, so Life Orb takes no HP.
    let state = started(sheer_force("lifeorb"), snorlax());
    let output = attack(&state, &[]);
    assert_eq!(calculation_step(&output, "final").modifier, Some(5324));
    assert!(lines_about(&output, LineKind::Damage, ATTACKER).is_empty());
    assert_eq!(hp(&output, ATTACKER), max_hp(&state, ATTACKER));

    // King's Rock adds its flinch after Sheer Force has taken Crunch's side effect away.
    let output = attack(&started(sheer_force("kingsrock"), snorlax()), &[]);
    let names: Vec<String> = output
        .rolls
        .iter()
        .map(|record| record.id.to_string())
        .filter(|name| name.starts_with("t1:p1a:crunch:p2a:") && !name.ends_with("crit"))
        .filter(|name| !name.ends_with("accuracy") && !name.ends_with("damage"))
        .collect();
    assert_eq!(names, ["t1:p1a:crunch:p2a:flinch"]);
}

#[test]
fn metronome_strengthens_a_move_used_again_and_again_up_to_double() {
    let mut state = started(
        set("raichu", Some("metronome"), &["quickattack"]),
        set("snorlax", None, &["nastyplot"]),
    );
    let metronome = item("metronome");
    let mut boosts = Vec::new();
    for _ in 0..7 {
        let output = attack(&state, &[]);
        let last = calculation_step(&output, "final");
        let changed = last.effects.contains(&metronome);
        boosts.push(last.modifier.filter(|_| changed));
        state = output.state;
    }
    assert_eq!(
        boosts,
        [
            None,
            Some(4915),
            Some(5734),
            Some(6553),
            Some(7372),
            Some(8192),
            Some(8192)
        ]
    );
}

#[test]
fn metronome_starts_counting_again_after_a_miss() {
    let state = started(
        set("raichu", Some("metronome"), &["quickattack"]),
        set("snorlax", None, &["nastyplot"]),
    );
    let first = attack(&state, &[]);
    let name = "t2:p1a:quickattack:p2a:accuracy";
    let missed = attack(&first.state, &[(name, RollValue::Happens(false))]);
    let again = attack(&missed.state, &[]);
    // Quick Attack didn't work last turn, so the count is back to 0.
    assert!(
        !calculation_step(&again, "final")
            .effects
            .contains(&item("metronome"))
    );
    let next = attack(&again.state, &[]);
    assert_eq!(calculation_step(&next, "final").modifier, Some(4915));
}

#[test]
fn choice_band_and_specs_raise_a_stat_by_half_and_lock_their_holder() {
    let snorlax = || set("snorlax", None, &["nastyplot"]);
    let band = attack(
        &started(
            set("kangaskhan", Some("choiceband"), &["quickattack", "crunch"]),
            snorlax(),
        ),
        &[],
    );
    let attack_step = calculation_step(&band, "attack");
    assert_eq!(attack_step.modifier, Some(6144));
    assert_eq!(attack_step.effects, [item("choiceband")]);
    let moves = band.state.pokemon(ATTACKER).moves();
    assert!(
        !moves[0].disabled && moves[1].disabled,
        "locked into Quick Attack"
    );

    let specs = attack(
        &started(
            set("arcanine", Some("choicespecs"), &["flamethrower"]),
            snorlax(),
        ),
        &[],
    );
    let attack_step = calculation_step(&specs, "attack");
    assert_eq!(attack_step.modifier, Some(6144));
    assert_eq!(attack_step.effects, [item("choicespecs")]);
}

#[test]
fn silk_scarf_strengthens_normal_moves() {
    let output = attack(
        &started(
            set("kangaskhan", Some("silkscarf"), &["quickattack"]),
            set("snorlax", None, &["nastyplot"]),
        ),
        &[],
    );
    let power = calculation_step(&output, "base-power");
    assert_eq!(power.modifier, Some(4915));
    assert_eq!(power.effects, [item("silkscarf")]);
}

#[test]
fn metronome_starts_counting_again_after_protect_blocks_the_move() {
    let mut state = started(
        set("raichu", Some("metronome"), &["quickattack"]),
        set("snorlax", None, &["nastyplot", "protect"]),
    );
    let metronome = item("metronome");
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    // Snorlax uses Nasty Plot, Nasty Plot, Protect, then Nasty Plot.
    let mut outputs = Vec::new();
    for snorlax_move in [0, 0, 1, 0] {
        let choices = Choices {
            p1: Some(SideChoice::Slots(vec![
                slot(0, Some(Position::P2A)),
                slot(0, None),
            ])),
            p2: Some(SideChoice::Slots(vec![
                slot(snorlax_move, None),
                slot(0, None),
            ])),
        };
        let output = step(&state, &choices, Rolls::likeliest()).unwrap();
        state = output.state.clone();
        outputs.push(output);
    }
    let boosted = |output: &StepOutput| {
        output.trace.iter().any(|event| {
            matches!(event, TraceEvent::Damage { calculation, .. }
                if calculation.steps.iter().any(|step| step.name == "final" && step.effects.contains(&metronome)))
        })
    };
    assert!(boosted(&outputs[1]), "the second Quick Attack is boosted");
    assert!(
        !outputs[2]
            .trace
            .iter()
            .any(|event| matches!(event, TraceEvent::Damage { .. })),
        "Protect blocks the third"
    );
    // Quick Attack didn't work last turn, as Showdown's `null`, so the count is back to 0.
    assert!(!boosted(&outputs[3]));
}

#[test]
fn white_herb_checks_tied_as_queued_before_2026_6_17_take_a_named_place() {
    // Before 2026.6.17, Champions' White Herb queues its check after every move as an
    // action of the turn, placed among those already queued by its holder's Speed. Two
    // Snorlax holding it tie, and Showdown picks a place for the second at random: after
    // each move, the second check queued is named `event-place`, with two places.
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-A").unwrap(),
        patch: Some(PatchId {
            year: 2026,
            month: 4,
            day: 11,
        }),
        game_type: GameType::Doubles,
        players: [
            player(
                "Red",
                vec![
                    set("snorlax", Some("whiteherb"), &["amnesia"]),
                    set("umbreon", None, &["calmmind"]),
                ],
            ),
            player(
                "Blue",
                vec![
                    set("snorlax", Some("whiteherb"), &["amnesia"]),
                    set("pelipper", None, &["roost"]),
                ],
            ),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let team = || Some(SideChoice::Team(vec![0, 1]));
    let teams = Choices {
        p1: team(),
        p2: team(),
    };
    let state = step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state;
    let slot = || SlotChoice::Move {
        index: 0,
        target: None,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(), slot()])),
        p2: Some(SideChoice::Slots(vec![slot(), slot()])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let places: Vec<_> = output
        .rolls
        .iter()
        .filter(|record| record.id.question == Question::EventPlace)
        .collect();
    // One for each of the four moves.
    assert_eq!(places.len(), 4);
    for record in places {
        assert_eq!(record.id.occurrence, 2);
        assert_eq!(record.options.len(), 2);
        assert_eq!(record.default, RollValue::Number(0));
    }
}

#[test]
fn white_herb_checks_waiting_through_revival_blessings_request_are_unported() {
    // Red's Snorlax uses Memento and faints, and is replaced by the third. Next turn,
    // Pawmot, the fastest, uses Revival Blessing, and Blue's Snorlax holding White Herb
    // queues its check after it. The request for whom to revive goes on with the moves
    // alone (`revival.rs`), so the engine stops rather than lose the check.
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-A").unwrap(),
        patch: Some(PatchId {
            year: 2026,
            month: 4,
            day: 11,
        }),
        game_type: GameType::Doubles,
        players: [
            player(
                "Red",
                vec![
                    set("snorlax", None, &["memento"]),
                    set("pawmot", None, &["nastyplot", "revivalblessing"]),
                    set("snorlax", None, &["nastyplot"]),
                ],
            ),
            player(
                "Blue",
                vec![
                    set("snorlax", None, &["nastyplot"]),
                    set("snorlax", Some("whiteherb"), &["nastyplot"]),
                ],
            ),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = Choices {
        p1: Some(SideChoice::Team(vec![0, 1, 2])),
        p2: Some(SideChoice::Team(vec![0, 1])),
    };
    let state = step(&preview.state, &teams, Rolls::likeliest())
        .unwrap()
        .state;
    let slot = |index: u8, target: Option<Position>| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let blue = || Some(SideChoice::Slots(vec![slot(0, None), slot(0, None)]));
    let turn = step(
        &state,
        &Choices {
            p1: Some(SideChoice::Slots(vec![
                slot(0, Some(Position::P2A)),
                slot(0, None),
            ])),
            p2: blue(),
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let replaced = step(
        &turn.state,
        &Choices {
            p1: Some(SideChoice::Slots(vec![SlotChoice::Switch(2)])),
            p2: None,
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let error = step(
        &replaced.state,
        &Choices {
            p1: Some(SideChoice::Slots(vec![slot(0, None), slot(1, None)])),
            p2: blue(),
        },
        Rolls::likeliest(),
    )
    .unwrap_err()
    .error;
    assert_eq!(
        error,
        StepError::Unported(
            "White Herb's queued check waiting through Revival Blessing's request, before 2026.6.17"
                .into()
        )
    );
}

/// Starts a doubles battle on 2026.4.11, when White Herb queues its checks as actions,
/// with each team's Pokémon brought in the order given and the first two leading.
fn started_on_2026_4_11(red: Vec<PokemonSet>, blue: Vec<PokemonSet>) -> BattleState {
    let order = |team: &[PokemonSet]| (0..team.len()).map(|i| u8::try_from(i).unwrap()).collect();
    let teams = Choices {
        p1: Some(SideChoice::Team(order(&red))),
        p2: Some(SideChoice::Team(order(&blue))),
    };
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-A").unwrap(),
        patch: Some(PatchId {
            year: 2026,
            month: 4,
            day: 11,
        }),
        game_type: GameType::Doubles,
        players: [player("Red", red), player("Blue", blue)],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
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

/// The `event-order` rolls a step made, in order.
fn event_orders(output: &StepOutput) -> Vec<&ps_engine::RollRecord> {
    output
        .rolls
        .iter()
        .filter(|record| record.id.question == Question::EventOrder)
        .collect()
}

#[test]
fn white_herb_checks_of_holders_tied_as_the_queue_is_sorted_take_a_named_order() {
    // Lopunny's After You moves Red's Snorlax up, and both Snorlax hold White Herb, so
    // both queue a check after it. Showdown sorts its whole queue before the move moved
    // up, the checks with it, and shuffles the two tied in Speed: `event-order`, named
    // after After You's action.
    let state = started_on_2026_4_11(
        vec![
            set("lopunny", None, &["afteryou"]),
            set("snorlax", Some("whiteherb"), &["amnesia"]),
        ],
        vec![
            set("snorlax", Some("whiteherb"), &["amnesia"]),
            set("pelipper", None, &["roost"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P1B)),
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let orders = event_orders(&output);
    assert_eq!(orders.len(), 1);
    let record = orders[0];
    let name: RollId = format!("t{}:after-p1a:event-order", state.turn())
        .parse()
        .unwrap();
    assert_eq!(record.id, name);
    assert_eq!(record.options.len(), 2);
    assert_eq!(
        record.options[0].odds,
        Odds {
            numerator: 1,
            denominator: 2
        }
    );
    // By default in the order of their positions.
    assert_eq!(
        record.default,
        RollValue::Order(vec![Position::P1B, Position::P2A])
    );

    let chosen = BTreeMap::from([(name, RollValue::Order(vec![Position::P2A, Position::P1B]))]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let output = step(&state, &choices, rolls).unwrap();
    let record = event_orders(&output)[0];
    assert!(record.chosen);
    assert_eq!(
        record.value,
        RollValue::Order(vec![Position::P2A, Position::P1B])
    );
}

#[test]
fn white_herb_checks_sorted_again_after_a_chained_move_up_name_each_holder_twice() {
    // Lopunny's After You moves Pelipper's Round up, and that Round moves Blue's Snorlax's
    // up in turn. Both Snorlax hold White Herb, so each queues a check after After You and
    // another after Pelipper's Round, and none run until both Rounds have gone. The queue
    // is sorted before each Round, each time counting its own `event-order`: the second
    // time, the order names each holder twice, and each of the six sequences of
    // Showdown's shuffle of the four checks is as likely.
    let state = started_on_2026_4_11(
        vec![
            set("lopunny", None, &["afteryou"]),
            set("snorlax", Some("whiteherb"), &["amnesia"]),
        ],
        vec![
            set("pelipper", None, &["round"]),
            set("snorlax", Some("whiteherb"), &["round"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P1A)),
            aimed(Some(Position::P1A)),
        ])),
    };
    let output = step(&state, &choices, Rolls::likeliest()).unwrap();
    let orders = event_orders(&output);
    let turn = state.turn();
    let names: Vec<String> = orders.iter().map(|record| record.id.to_string()).collect();
    assert_eq!(
        names,
        [
            format!("t{turn}:after-p1a:event-order"),
            format!("t{turn}:after-p2a:event-order"),
        ]
    );
    let second = orders[1];
    assert_eq!(
        second.default,
        RollValue::Order(vec![
            Position::P1B,
            Position::P1B,
            Position::P2B,
            Position::P2B
        ])
    );
    assert_eq!(second.options.len(), 6);
    assert!(second.options.iter().all(|option| option.odds
        == Odds {
            numerator: 1,
            denominator: 6
        }));

    // A chosen sequence is followed place by place.
    let sequence = vec![Position::P2B, Position::P1B, Position::P2B, Position::P1B];
    let chosen = BTreeMap::from([(second.id, RollValue::Order(sequence.clone()))]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let output = step(&state, &choices, rolls).unwrap();
    assert_eq!(event_orders(&output)[1].value, RollValue::Order(sequence));
}

#[test]
fn white_herb_checks_waiting_through_a_switch_request_behind_a_move_moved_up_are_unported() {
    // Lopunny's Round moves Snorlax's up, and hits Blue's Snorlax, whose Eject Button
    // asks Blue for a switch, while Pelipper's White Herb has queued a check. Showdown
    // would run the Round moved up before the check and the newcomer's effects. No
    // Champions battle can reach this: regulation M-A, the one played on 2026.4.11, has
    // no Eject Button, nor any other way to ask for a switch in the action of a move
    // that moves another up.
    let state = started_on_2026_4_11(
        vec![
            set("lopunny", None, &["round"]),
            set("snorlax", None, &["round"]),
        ],
        vec![
            set("snorlax", Some("ejectbutton"), &["amnesia"]),
            set("pelipper", Some("whiteherb"), &["roost"]),
            set("umbreon", None, &["amnesia"]),
        ],
    );
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            aimed(Some(Position::P2A)),
            aimed(Some(Position::P2A)),
        ])),
        p2: Some(SideChoice::Slots(vec![aimed(None), aimed(None)])),
    };
    let error = step(&state, &choices, Rolls::likeliest())
        .unwrap_err()
        .error;
    assert_eq!(
        error,
        StepError::Unported(
            "White Herb's queued check waiting through a switch request behind a move moved up, before 2026.6.17"
                .into()
        )
    );
}
