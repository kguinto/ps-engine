//! Attacks: damage, critical hits, immunity, draining, recoil and what reacts to a hit.
//!
//! These check the engine's own rules and the names of its rolls. Whether it attacks
//! as Showdown does is checked against recordings of Showdown, in `parity/`.

use std::collections::BTreeMap;

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, Choices, GameType, Gender, Line, LineKind, LogEntry,
    MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Rest, RollId,
    RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable, StatusId, StepError,
    StepOutput, step,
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

/// A battle at its first turn: Kangaskhan with `attacker`'s moves and a partner against
/// `target` and a partner. Everyone else uses Nasty Plot.
fn started(attacker: &[&str], target: PokemonSet) -> BattleState {
    started_beside(attacker, "honeygather", target)
}

/// The same, with Kangaskhan's partner having an ability, such as one that starts the
/// weather.
fn started_beside(attacker: &[&str], partner: &str, target: PokemonSet) -> BattleState {
    let plot = |species, ability| set(species, ability, &["nastyplot"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            player(
                "Red",
                vec![
                    set("kangaskhan", "honeygather", attacker),
                    plot("metagross", partner),
                ],
            ),
            player("Blue", vec![target, plot("garchomp", "honeygather")]),
        ],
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

/// Kangaskhan uses its first move at the Pokémon in `p2a`; everyone else uses theirs.
fn attack_with(state: &BattleState, rolls: Rolls<'_>) -> Result<StepOutput, StepError> {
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
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    step(state, &choices, rolls).map_err(|stopped| stopped.error)
}

/// The same, with these rolls chosen by name and the rest the likeliest.
fn attack(state: &BattleState, chosen: &[(&str, RollValue)]) -> Result<StepOutput, StepError> {
    let chosen: BTreeMap<RollId, RollValue> = chosen
        .iter()
        .map(|(name, value)| (name.parse().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    attack_with(state, rolls)
}

const KANGASKHAN: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const TARGET: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

/// The lines of a kind, as everyone sees them.
fn lines(output: &StepOutput, kind: LineKind) -> Vec<Line> {
    output
        .log
        .iter()
        .filter_map(|entry| match entry {
            LogEntry::Line(line) => Some(line),
            LogEntry::Split { public, .. } => public.as_ref(),
        })
        .filter(|line| line.kind == kind)
        .cloned()
        .collect()
}

fn hp_lost(before: &BattleState, after: &StepOutput, id: PokemonId) -> u16 {
    before.pokemon(id).hp() - after.state.pokemon(id).hp()
}

#[test]
fn damage_follows_the_rolls_and_a_crit_is_stronger() {
    let snorlax = || set("snorlax", "honeygather", &["nastyplot"]);
    let state = started(&["aerialace"], snorlax());
    // Aerial Ace never misses, so it only rolls for a crit and damage.
    let hit = attack(&state, &[]).unwrap();
    let names: Vec<String> = hit.rolls.iter().map(|r| r.id.to_string()).collect();
    assert_eq!(
        names,
        ["t1:p1a:aerialace:p2a:crit", "t1:p1a:aerialace:p2a:damage"]
    );
    assert_eq!(hit.rolls[0].options[0].odds.denominator, 24);
    // Base damage 35, plus 2, at the likeliest roll of 93%.
    assert_eq!(hp_lost(&state, &hit, TARGET), 34);

    let full = attack(
        &state,
        &[("t1:p1a:aerialace:p2a:damage", RollValue::Damage(100))],
    )
    .unwrap();
    assert_eq!(hp_lost(&state, &full, TARGET), 37);
    let crit = attack(
        &state,
        &[
            ("t1:p1a:aerialace:p2a:damage", RollValue::Damage(100)),
            ("t1:p1a:aerialace:p2a:crit", RollValue::Happens(true)),
        ],
    )
    .unwrap();
    // A crit is half as strong again, rounded down.
    assert_eq!(hp_lost(&state, &crit, TARGET), 55);
    assert_eq!(lines(&crit, LineKind::Crit).len(), 1);

    // The same numbers give the same result.
    let numbers: Vec<u32> = crit.rolls.iter().flat_map(|r| r.numbers.clone()).collect();
    let again = attack_with(&state, Rolls::list(&numbers)).unwrap();
    assert_eq!(again.state, crit.state);
}

#[test]
fn types_change_damage_and_can_make_a_pokemon_immune() {
    // Fighting against Normal is super effective.
    let state = started(
        &["drainpunch"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    let strong = attack(&state, &[]).unwrap();
    let lines_said = lines(&strong, LineKind::SuperEffective);
    assert_eq!(lines_said.len(), 1);
    assert_eq!(lines_said[0].args[1], Arg::Number(1));

    let state = started(
        &["quickattack"],
        set("gengar", "honeygather", &["nastyplot"]),
    );
    let immune = attack(&state, &[]).unwrap();
    assert_eq!(hp_lost(&state, &immune, TARGET), 0);
    assert_eq!(lines(&immune, LineKind::Immune).len(), 1);
    // Nothing is rolled for a move that can't affect its target.
    assert!(immune.rolls.is_empty());

    let state = started(&["drillrun"], set("snorlax", "levitate", &["nastyplot"]));
    let levitating = attack(&state, &[]).unwrap();
    let immune = lines(&levitating, LineKind::Immune);
    assert_eq!(immune.len(), 1);
    assert!(matches!(immune[0].args[1], Arg::Tag(..)));
}

#[test]
fn draining_heals_and_recoil_hurts_the_user() {
    let state = started(
        &["doubleedge"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    let recoil = attack(&state, &[]).unwrap();
    let dealt = hp_lost(&state, &recoil, TARGET);
    // A third of the damage, rounded.
    assert_eq!(
        hp_lost(&state, &recoil, KANGASKHAN),
        (dealt * 33 + 50) / 100
    );

    // At full HP, draining heals nothing and says nothing.
    let state = started(
        &["gigadrain"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    let drained = attack(&state, &[]).unwrap();
    assert!(lines(&drained, LineKind::Heal).is_empty());
}

#[test]
fn rough_skin_hurts_an_attacker_that_makes_contact() {
    let state = started(&["aerialace"], set("snorlax", "roughskin", &["nastyplot"]));
    let hit = attack(&state, &[]).unwrap();
    // An eighth of Kangaskhan's 180 HP.
    assert_eq!(hp_lost(&state, &hit, KANGASKHAN), 22);
    let damage = lines(&hit, LineKind::Damage);
    assert_eq!(damage.len(), 2);
    assert_eq!(damage[1].args.len(), 4);
}

#[test]
fn a_knocked_out_pokemon_faints_and_its_slot_passes() {
    let mut state = started(
        &["aerialace"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    // Six hits of 34 leave Snorlax 31 of its 235 HP; the seventh knocks it out.
    for _ in 0..6 {
        state = attack(&state, &[]).unwrap().state;
    }
    assert_eq!(state.pokemon(TARGET).hp(), 31);
    let knockout = attack(&state, &[]).unwrap();
    assert_eq!(knockout.state.pokemon(TARGET).hp(), 0);
    let fainted = knockout
        .log
        .iter()
        .any(|entry| matches!(entry, LogEntry::Line(line) if line.kind == LineKind::Faint));
    assert!(fainted);
    // Blue has no one to bring in, so the next turn starts with Snorlax's slot passed.
    let turn = knockout.state.turn();
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(Some(Position::P2B)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(None)])),
    };
    let next = step(&knockout.state, &choices, Rolls::likeliest()).unwrap();
    assert_eq!(next.state.turn(), turn + 1);
}

#[test]
fn rain_and_terrain_change_damage() {
    let snorlax = || set("snorlax", "honeygather", &["nastyplot"]);
    // Aqua Tail: 55 before the roll, half again in the rain (82), at 93%.
    let dry = attack(&started(&["aquatail"], snorlax()), &[]).unwrap();
    let state = started_beside(&["aquatail"], "drizzle", snorlax());
    let rain = attack(&state, &[]).unwrap();
    assert_eq!(hp_lost(&state, &dry, TARGET), 51);
    assert_eq!(hp_lost(&state, &rain, TARGET), 76);

    // Wild Charge: Electric Terrain raises its power from 90 to 117.
    let plain = started(&["wildcharge"], snorlax());
    let plain_hit = attack(&plain, &[]).unwrap();
    assert_eq!(hp_lost(&plain, &plain_hit, TARGET), 51);
    let state = started_beside(&["wildcharge"], "electricsurge", snorlax());
    let boosted = attack(&state, &[]).unwrap();
    assert_eq!(hp_lost(&state, &boosted, TARGET), 66);
}

#[test]
fn sun_weakens_water_and_psychic_terrain_strengthens_psychic() {
    let snorlax = || set("snorlax", "honeygather", &["nastyplot"]);
    // Aqua Tail: 55 before the roll, halved in the sun (27), at 93%.
    let state = started_beside(&["aquatail"], "drought", snorlax());
    let sun = attack(&state, &[]).unwrap();
    assert_eq!(hp_lost(&state, &sun, TARGET), 25);

    // Psyshock: Psychic Terrain raises its power from 80 to 104. Grassy Terrain's
    // boost can't be tested yet: it heals at the end of the turn, which isn't ported.
    let plain = started(&["psyshock"], snorlax());
    let plain_hit = attack(&plain, &[]).unwrap();
    assert_eq!(hp_lost(&plain, &plain_hit, TARGET), 24);
    let state = started_beside(&["psyshock"], "psychicsurge", snorlax());
    let boosted = attack(&state, &[]).unwrap();
    assert_eq!(hp_lost(&state, &boosted, TARGET), 31);
}

#[test]
fn sandstorm_and_snow_raise_defenses() {
    // Dragon Pulse is special, so a sandstorm raises a Rock type's Special Defense.
    let tyranitar = || set("tyranitar", "honeygather", &["nastyplot"]);
    let plain = started(&["dragonpulse"], tyranitar());
    let plain_hit = attack(&plain, &[]).unwrap();
    let state = started_beside(&["dragonpulse"], "sandstream", tyranitar());
    let sand = attack(&state, &[]).unwrap();
    // Aerial Ace is physical, so snow raises an Ice type's Defense.
    let abomasnow = || set("abomasnow", "honeygather", &["nastyplot"]);
    let plain_ice = started(&["aerialace"], abomasnow());
    let plain_ice_hit = attack(&plain_ice, &[]).unwrap();
    let state_snow = started_beside(&["aerialace"], "snowwarning", abomasnow());
    let snow = attack(&state_snow, &[]).unwrap();
    assert_eq!(
        (
            hp_lost(&plain, &plain_hit, TARGET),
            hp_lost(&state, &sand, TARGET),
            hp_lost(&plain_ice, &plain_ice_hit, TARGET),
            hp_lost(&state_snow, &snow, TARGET),
        ),
        // Special Defense 120 becomes 180, and Defense 95 becomes 142.
        (18, 13, 60, 42)
    );
}

#[test]
fn cursed_body_rolls_and_disables_the_move_that_hit_it() {
    let state = started(&["aerialace"], set("snorlax", "cursedbody", &["nastyplot"]));
    // Three in ten: it doesn't happen at the likeliest.
    let hit = attack(&state, &[]).unwrap();
    assert!(
        hit.rolls
            .iter()
            .any(|r| r.id.to_string() == "t1:p2a:cursedbody:p1a:activates")
    );
    assert!(
        hit.state
            .pokemon(KANGASKHAN)
            .volatiles()
            .get::<ps_engine::conditions::Disable>()
            .is_none()
    );
    let disabled = [("t1:p2a:cursedbody:p1a:activates", RollValue::Happens(true))];
    let disabled = attack(&state, &disabled).unwrap();
    let disable = disabled
        .state
        .pokemon(KANGASKHAN)
        .volatiles()
        .get::<ps_engine::conditions::Disable>()
        .copied();
    assert_eq!(
        disable.map(|disable| disable.move_id),
        Some(MoveId::new("aerialace").unwrap())
    );
}

#[test]
fn overgrow_strengthens_grass_moves_at_a_third_of_hp() {
    // Venusaur is in Kangaskhan's place in the other tests.
    let venusaur = set("venusaur", "overgrow", &["leafblade"]);
    let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
        name: name.to_owned(),
        team,
    };
    let plot = |species| set(species, "honeygather", &["nastyplot"]);
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            player("Red", vec![venusaur, plot("metagross")]),
            player(
                "Blue",
                vec![
                    plot("snorlax"),
                    set("garchomp", "honeygather", &["dragonclaw"]),
                ],
            ),
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = || Some(SideChoice::Team(vec![0, 1]));
    let mut state = step(
        &preview.state,
        &Choices {
            p1: teams(),
            p2: teams(),
        },
        Rolls::likeliest(),
    )
    .unwrap()
    .state;
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    // Venusaur hits Snorlax while Garchomp, which is faster, hits Venusaur.
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(Some(Position::P2A)),
            slot(None),
        ])),
        p2: Some(SideChoice::Slots(vec![
            slot(None),
            slot(Some(Position::P1A)),
        ])),
    };
    let mut lost = Vec::new();
    for _ in 0..2 {
        let turn = step(&state, &choices, Rolls::likeliest()).unwrap();
        lost.push((
            hp_lost(&state, &turn, TARGET),
            turn.state.pokemon(KANGASKHAN).hp(),
        ));
        state = turn.state;
    }
    // Venusaur is down to 9 of its 155 HP on the second turn, so its Attack of 102
    // is raised to 153.
    assert_eq!(lost, [(67, 82), (100, 9)]);
}

#[test]
fn side_effects_roll_and_can_make_the_target_flinch() {
    let snorlax = || set("snorlax", "honeygather", &["nastyplot"]);
    let state = started(&["ironhead"], snorlax());
    let names = |output: &StepOutput| -> Vec<String> {
        output.rolls.iter().map(|r| r.id.to_string()).collect()
    };
    // A 30% flinch doesn't happen at the likeliest.
    let hit = attack(&state, &[]).unwrap();
    // Accuracy, crit and damage come first.
    assert_eq!(names(&hit)[3], "t1:p1a:ironhead:p2a:flinch");
    assert!(lines(&hit, LineKind::Cant).is_empty());

    // Kangaskhan is faster, so Snorlax flinches, and Nasty Plot isn't used.
    let flinched = attack(
        &state,
        &[("t1:p1a:ironhead:p2a:flinch", RollValue::Happens(true))],
    )
    .unwrap();
    let cant = lines(&flinched, LineKind::Cant);
    assert_eq!(cant.len(), 1);
    assert_eq!(cant[0].args[1], Arg::Text("flinch".into()));
    assert_eq!(
        flinched.state.pokemon(TARGET).moves()[0].pp,
        state.pokemon(TARGET).moves()[0].pp
    );
    // The flinch is gone by the end of the turn.
    assert!(flinched.state.pokemon(TARGET).volatiles().is_empty());

    // Shield Dust stops the side effect, and its roll.
    let state = started(&["ironhead"], set("snorlax", "shielddust", &["nastyplot"]));
    let shielded = attack(&state, &[]).unwrap();
    assert_eq!(names(&shielded).len(), 3);
}

#[test]
fn stat_changes_to_the_user_always_roll() {
    let state = started(
        &["closecombat"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    let hit = attack(&state, &[]).unwrap();
    let record = hit
        .rolls
        .iter()
        .find(|r| r.id.to_string() == "t1:p1a:closecombat:self:effect")
        .unwrap();
    assert!(!record.matters);
    let boosts = hit.state.pokemon(KANGASKHAN).boosts();
    assert_eq!((boosts.def, boosts.spd), (-1, -1));
}

#[test]
fn a_side_effect_can_paralyze() {
    let paralyze = [("t1:p1a:thunderbolt:p2a:par", RollValue::Happens(true))];
    let state = started(
        &["thunderbolt"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    let hit = attack(&state, &paralyze).unwrap();
    assert_eq!(
        hit.state.pokemon(TARGET).status(),
        Some(ps_engine::StatusId::Par)
    );
    assert_eq!(lines(&hit, LineKind::Status).len(), 1);
    // An Electric type can't be paralyzed, and nothing is said.
    let state = started(
        &["thunderbolt"],
        set("raichu", "honeygather", &["nastyplot"]),
    );
    let hit = attack(&state, &paralyze).unwrap();
    assert_eq!(hit.state.pokemon(TARGET).status(), None);
    assert!(lines(&hit, LineKind::Status).is_empty());
}

#[test]
fn a_side_effect_poisons_and_poison_hurts_at_the_end_of_the_turn() {
    let poison = [("t1:p1a:sludgebomb:p2a:psn", RollValue::Happens(true))];
    let state = started(
        &["sludgebomb"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    let hit = attack(&state, &poison).unwrap();
    assert_eq!(hit.state.pokemon(TARGET).status(), Some(StatusId::Psn));
    // An eighth of 235, rounded down, at the end of the turn.
    let damage = lines(&hit, LineKind::Damage);
    let hp = |line: &Line| match line.args.get(1) {
        Some(Arg::Hp(hp)) => hp.hp,
        _ => panic!("a damage line has HP"),
    };
    assert_eq!(hp(&damage[0]) - hp(&damage[1]), 29);
    // A Steel type can't be poisoned.
    let state = started(
        &["sludgebomb"],
        set("metagross", "honeygather", &["nastyplot"]),
    );
    let hit = attack(&state, &poison).unwrap();
    assert_eq!(hit.state.pokemon(TARGET).status(), None);
}

#[test]
fn a_spread_move_hits_each_foe_and_says_so() {
    let state = started(
        &["rockslide"],
        set("snorlax", "honeygather", &["nastyplot"]),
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
    let chosen = BTreeMap::from([(
        "t1:p1a:rockslide:shown-target".parse().unwrap(),
        RollValue::Pick(ps_engine::Pick::Position(Position::P2B)),
    )]);
    let rolls = Rolls {
        chosen: &chosen,
        rest: Rest::Likeliest,
    };
    let hit = step(&state, &choices, rolls).unwrap();
    let names: Vec<String> = hit.rolls.iter().map(|r| r.id.to_string()).collect();
    assert_eq!(
        names,
        [
            "t1:p1a:rockslide:shown-target",
            "t1:p1a:rockslide:p2a:accuracy",
            "t1:p1a:rockslide:p2b:accuracy",
            "t1:p1a:rockslide:p2a:crit",
            "t1:p1a:rockslide:p2a:damage",
            "t1:p1a:rockslide:p2b:crit",
            "t1:p1a:rockslide:p2b:damage",
            "t1:p1a:rockslide:p2a:flinch",
            "t1:p1a:rockslide:p2b:flinch",
        ]
    );
    let rock_slide = ps_engine::Effect::Move(MoveId::new("rockslide").unwrap());
    let moves = lines(&hit, LineKind::Move);
    let line = moves
        .iter()
        .find(|line| line.args[1] == Arg::Effect(rock_slide))
        .unwrap();
    // It names the chosen foe, and says which positions it hit.
    assert!(matches!(&line.args[2], Arg::Pokemon(p) if p.position == Some(Position::P2B)));
    assert_eq!(
        line.args[3],
        Arg::Tag(
            ps_engine::Tag::Spread,
            Some(Box::new(Arg::Text("p2a,p2b".into())))
        )
    );
    assert_eq!(lines(&hit, LineKind::Damage).len(), 2);
}

#[test]
fn a_multi_hit_move_rolls_its_hits_and_counts_them() {
    let state = started(
        &["bulletseed"],
        set("snorlax", "honeygather", &["nastyplot"]),
    );
    // Two or three hits are likeliest; the lower is taken.
    let likeliest = attack(&state, &[]).unwrap();
    assert_eq!(lines(&likeliest, LineKind::Damage).len(), 2);
    let five = attack(&state, &[("t1:p1a:bulletseed:hits", RollValue::Number(5))]).unwrap();
    assert_eq!(lines(&five, LineKind::Damage).len(), 5);
    let count = lines(&five, LineKind::HitCount);
    assert_eq!(count[0].args[1], Arg::Number(5));
    assert!(
        five.rolls
            .iter()
            .any(|r| r.id.to_string() == "t1:p1a:bulletseed:p2a:hit5:damage")
    );
}

#[test]
fn body_press_uses_defense_but_snow_doesnt_raise_it() {
    // Showdown asks effects about the attacking stat as `ModifyAtk` for any physical
    // move, so snow's raise to an Ice type's Defense, which answers `ModifyDef`, doesn't
    // reach Body Press's user.
    let hit_in = |partner: &str| {
        let player = |name: &str, team: Vec<PokemonSet>| PlayerSpec {
            name: name.to_owned(),
            team,
        };
        let plot = |species, ability| set(species, ability, &["nastyplot"]);
        let state = BattleState::new(&BattleSpec {
            regulation: RegulationId::new("M-D").unwrap(),
            patch: None,
            game_type: ps_engine::GameType::Doubles,
            players: [
                player(
                    "Red",
                    vec![
                        set("abomasnow", "honeygather", &["bodypress"]),
                        plot("metagross", partner),
                    ],
                ),
                player(
                    "Blue",
                    vec![
                        plot("snorlax", "honeygather"),
                        plot("garchomp", "honeygather"),
                    ],
                ),
            ],
        })
        .unwrap();
        let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
        let teams = || Some(SideChoice::Team(vec![0, 1]));
        let teams = Choices {
            p1: teams(),
            p2: teams(),
        };
        let state = step(&preview.state, &teams, Rolls::likeliest())
            .unwrap()
            .state;
        let hit = attack(&state, &[]).unwrap();
        hp_lost(&state, &hit, TARGET)
    };
    // Defense 95 against Snorlax's 85: 41, 38 at 93%, doubled as Fighting against
    // Normal.
    assert_eq!(hit_in("honeygather"), 76);
    assert_eq!(hit_in("snowwarning"), 76);
}
