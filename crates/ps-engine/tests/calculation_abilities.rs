//! Abilities that change a calculation: the power of an attack, the stats it uses, or a
//! Pokémon's Speed, and the few things they do besides.
//!
//! Each test reads the damage calculation from the step's trace, which names the step
//! an ability changed, its multiplier in 4096ths and the abilities that made it. Whether
//! the abilities act as Showdown's do is checked against recordings of Showdown, in
//! `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, CalculationStep, Choices,
    DamageCalculation, Effect, GameType, Gender, LineKind, LogEntry, MoveId, NatureId, PlayerSpec,
    PokemonId, PokemonSet, Position, RegulationId, Rolls, SideChoice, SideId, SlotChoice,
    SpeciesId, StatsTable, StepOutput, Tag, TraceEvent, step,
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

/// A turn in which everyone uses their first move, `p1a`, `p1b` and `p2b` at these
/// targets, if their moves need one.
fn turn_aimed(
    state: &BattleState,
    p1a: Option<Position>,
    p1b: Option<Position>,
    p2b: Option<Position>,
) -> StepOutput {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(p1a), slot(p1b)])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(p2b)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
}

/// A turn in which `p1a` uses its first move at `p2a`, and everyone else uses their
/// first move, which needs no target.
fn turn(state: &BattleState) -> StepOutput {
    turn_aimed(state, Some(Position::P2A), None, None)
}

/// The damage calculations of a turn, in order.
fn calculations(output: &StepOutput) -> Vec<&DamageCalculation> {
    output
        .trace
        .iter()
        .filter_map(|event| match event {
            TraceEvent::Damage { calculation, .. } => Some(calculation),
            _ => None,
        })
        .collect()
}

/// The first calculation's step of this name.
fn calculation_step<'a>(output: &'a StepOutput, name: &str) -> &'a CalculationStep {
    calculations(output)[0]
        .steps
        .iter()
        .find(|step| step.name == name)
        .unwrap_or_else(|| panic!("no {name} step"))
}

fn ability(id: &str) -> Effect {
    Effect::Ability(AbilityId::new(id).unwrap())
}

/// The multiplier of a step, in 4096ths, and the effects that made it.
fn modified(output: &StepOutput, name: &str) -> (Option<u32>, Vec<Effect>) {
    let step = calculation_step(output, name);
    (step.modifier, step.effects.clone())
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

const ATTACKER: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};

#[test]
fn huge_power_doubles_attack_but_not_special_attack() {
    let physical = turn(&started(
        [set("azumarill", "hugepower", &["aquajet"]), plot("snorlax")],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(
        modified(&physical, "attack"),
        (Some(8192), vec![ability("hugepower")])
    );
    let special = turn(&started(
        [
            set("azumarill", "hugepower", &["hydropump"]),
            plot("snorlax"),
        ],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(modified(&special, "attack"), (None, Vec::new()));
}

#[test]
fn guts_raises_attack_only_with_a_status() {
    // Snorlax's partner paralyzes Machamp on the first turn, before it attacks.
    let state = started(
        [set("machamp", "guts", &["crosschop"]), plot("snorlax")],
        [
            plot("snorlax"),
            set("jolteon", "honeygather", &["thunderwave"]),
        ],
    );
    let first = turn_aimed(&state, Some(Position::P2A), None, Some(Position::P1A));
    assert!(first.state.pokemon(ATTACKER).status().is_some());
    assert_eq!(
        modified(&first, "attack"),
        (Some(6144), vec![ability("guts")])
    );
    let healthy = turn(&started(
        [set("machamp", "guts", &["crosschop"]), plot("snorlax")],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(modified(&healthy, "attack"), (None, Vec::new()));
}

#[test]
fn solar_power_raises_special_attack_in_the_sun_and_hurts_its_holder() {
    let output = turn(&started(
        [
            set("charizard", "solarpower", &["flamethrower"]),
            set("torkoal", "drought", &["nastyplot"]),
        ],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(
        modified(&output, "attack"),
        (Some(6144), vec![ability("solarpower")])
    );
    // An eighth of Charizard's 153 HP at the end of the turn, said to be its own doing.
    let max = output.state.pokemon(ATTACKER).stats().hp;
    assert_eq!(output.state.pokemon(ATTACKER).hp(), max - max / 8);
    let damage = lines(&output, LineKind::Damage);
    let hurt = damage.last().unwrap();
    assert_eq!(
        hurt[2],
        Arg::Tag(
            Tag::From,
            Some(Box::new(Arg::Effect(ability("solarpower"))))
        )
    );
    assert!(matches!(&hurt[3], Arg::Tag(Tag::Of, Some(_))));

    // Without the sun, neither happens.
    let output = turn(&started(
        [
            set("charizard", "solarpower", &["flamethrower"]),
            plot("torkoal"),
        ],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(modified(&output, "attack"), (None, Vec::new()));
    let charizard = output.state.pokemon(ATTACKER);
    assert_eq!(charizard.hp(), charizard.stats().hp);
}

#[test]
fn thick_fat_halves_the_attackers_stat_for_fire_and_ice() {
    let output = turn(&started(
        [
            set("charizard", "blaze", &["flamethrower"]),
            plot("snorlax"),
        ],
        [set("snorlax", "thickfat", &["nastyplot"]), plot("snorlax")],
    ));
    assert_eq!(
        modified(&output, "attack"),
        (Some(2048), vec![ability("thickfat")])
    );
    let output = turn(&started(
        [set("charizard", "blaze", &["airslash"]), plot("snorlax")],
        [set("snorlax", "thickfat", &["nastyplot"]), plot("snorlax")],
    ));
    assert_eq!(modified(&output, "attack"), (None, Vec::new()));
}

#[test]
fn fur_coat_doubles_defense_against_physical_moves_only() {
    let output = turn(&started(
        [
            set("snorlax", "honeygather", &["bodyslam"]),
            plot("snorlax"),
        ],
        [set("glaceon", "furcoat", &["nastyplot"]), plot("snorlax")],
    ));
    let defense = calculation_step(&output, "defense");
    assert_eq!(defense.modifier, Some(8192));
    assert_eq!(defense.effects, [ability("furcoat")]);
    assert_eq!(defense.to, defense.from.unwrap() * 2);

    let state = started(
        [
            set("snorlax", "honeygather", &["hypervoice"]),
            plot("snorlax"),
        ],
        [set("glaceon", "furcoat", &["nastyplot"]), plot("snorlax")],
    );
    let output = turn_aimed(&state, None, None, None);
    // Hyper Voice hits both foes, so it's the first calculation, on Glaceon.
    assert_eq!(calculation_step(&output, "defense").modifier, None);
}

#[test]
fn technician_raises_moves_of_60_power_or_less() {
    let with = |moves: &[&str]| {
        turn(&started(
            [set("scizor", "technician", moves), plot("snorlax")],
            [plot("snorlax"), plot("snorlax")],
        ))
    };
    for weak in ["quickattack", "aerialace"] {
        assert_eq!(
            modified(&with(&[weak]), "base-power"),
            (Some(6144), vec![ability("technician")]),
            "{weak}"
        );
    }
    assert_eq!(
        modified(&with(&["xscissor"]), "base-power"),
        (None, Vec::new())
    );
}

#[test]
fn technician_goes_before_helping_hand() {
    // Helping Hand raises Aerial Ace's 60 to 90, but only after Technician has looked.
    let state = started(
        [
            set("scizor", "technician", &["aerialace"]),
            set("snorlax", "honeygather", &["helpinghand"]),
        ],
        [plot("snorlax"), plot("snorlax")],
    );
    let output = turn_aimed(&state, Some(Position::P2A), Some(Position::P1A), None);
    let helping_hand = Effect::Move(MoveId::new("helpinghand").unwrap());
    assert_eq!(
        modified(&output, "base-power"),
        (Some(9216), vec![ability("technician"), helping_hand])
    );
    assert_eq!(calculation_step(&output, "base-power").to, 135);
}

#[test]
fn sand_force_raises_rock_ground_and_steel_in_a_sandstorm_and_shields_its_holder() {
    let with = |partner: &str, moves: &[&str]| {
        turn(&started(
            [
                set("excadrill", "sandforce", moves),
                set("tyranitar", partner, &["nastyplot"]),
            ],
            [plot("snorlax"), plot("snorlax")],
        ))
    };
    let sand = with("sandstream", &["ironhead"]);
    assert_eq!(
        modified(&sand, "base-power"),
        (Some(5325), vec![ability("sandforce")])
    );
    let clear = with("honeygather", &["ironhead"]);
    assert_eq!(modified(&clear, "base-power"), (None, Vec::new()));
    let other_type = with("sandstream", &["aerialace"]);
    assert_eq!(modified(&other_type, "base-power"), (None, Vec::new()));
}

#[test]
fn sand_force_keeps_a_pokemon_the_sandstorm_would_hurt_safe() {
    // Kangaskhan is neither Rock, Ground nor Steel.
    let state = started(
        [
            set("kangaskhan", "sandforce", &["nastyplot"]),
            set("tyranitar", "sandstream", &["nastyplot"]),
        ],
        [plot("snorlax"), plot("snorlax")],
    );
    let output = turn_aimed(&state, None, None, None);
    let kangaskhan = output.state.pokemon(ATTACKER);
    assert_eq!(kangaskhan.hp(), kangaskhan.stats().hp);
}

#[test]
fn sheer_force_trades_side_effects_for_power() {
    let with = |moves: &[&str]| {
        turn(&started(
            [set("kangaskhan", "sheerforce", moves), plot("snorlax")],
            [plot("snorlax"), plot("snorlax")],
        ))
    };
    // Crunch may lower Defense: Sheer Force takes that away, so nothing rolls for it.
    let crunch = with(&["crunch"]);
    assert_eq!(
        modified(&crunch, "base-power"),
        (Some(5325), vec![ability("sheerforce")])
    );
    let names: Vec<String> = crunch.rolls.iter().map(|r| r.id.to_string()).collect();
    assert!(
        !names.iter().any(|name| name.ends_with("def-down")),
        "{names:?}"
    );

    // Close Combat has no side effects, only drops to its user's stats: it keeps them,
    // and isn't boosted.
    let close_combat = with(&["closecombat"]);
    assert_eq!(modified(&close_combat, "base-power"), (None, Vec::new()));
    assert_eq!(
        close_combat
            .state
            .pokemon(ATTACKER)
            .boosts()
            .get(BoostStat::Def),
        -1
    );
}

#[test]
fn fairy_aura_raises_anyones_fairy_moves_and_is_shown_on_coming_in() {
    let state = started(
        [
            set("kangaskhan", "honeygather", &["playrough"]),
            set("sylveon", "fairyaura", &["nastyplot"]),
        ],
        [plot("snorlax"), plot("snorlax")],
    );
    let output = turn(&state);
    assert_eq!(
        modified(&output, "base-power"),
        (Some(5448), vec![ability("fairyaura")])
    );
    let other = turn(&started(
        [
            set("kangaskhan", "honeygather", &["aerialace"]),
            set("sylveon", "fairyaura", &["nastyplot"]),
        ],
        [plot("snorlax"), plot("snorlax")],
    ));
    assert_eq!(modified(&other, "base-power"), (None, Vec::new()));

    // Two Fairy Auras boost a move only once.
    let output = turn(&started(
        [
            set("kangaskhan", "honeygather", &["playrough"]),
            set("sylveon", "fairyaura", &["nastyplot"]),
        ],
        [set("snorlax", "fairyaura", &["nastyplot"]), plot("snorlax")],
    ));
    assert_eq!(calculation_step(&output, "base-power").modifier, Some(5448));
}

#[test]
fn chlorophyll_doubles_speed_in_the_sun() {
    let state = |partner| {
        started(
            [
                set("venusaur", "chlorophyll", &["nastyplot"]),
                set("torkoal", partner, &["nastyplot"]),
            ],
            [plot("snorlax"), plot("snorlax")],
        )
    };
    // Speed is recorded again at the end of the turn, with the sun out.
    let speed = |partner| {
        let output = turn_aimed(&state(partner), None, None, None);
        output.state.pokemon(ATTACKER).recorded_speed()
    };
    assert_eq!(speed("drought"), 2 * speed("honeygather"));
}
