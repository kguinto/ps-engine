//! Mold Breaker: its holder's moves ignore other Pokémon's breakable abilities while
//! they're used, and it's shown when its holder comes in.
//!
//! Whether it acts as Showdown's does is checked against recordings of Showdown, in
//! `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, Choices, Effect, GameType, Gender,
    LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position,
    RegulationId, RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable,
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

/// A turn in which `p1a` uses its move `index` at `p2a`, and everyone else their first
/// move, which needs no target.
fn turn(state: &BattleState, index: u8) -> StepOutput {
    let slot = |index, target| SlotChoice::Move {
        index,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![
            slot(index, Some(Position::P2A)),
            slot(0, None),
        ])),
        p2: Some(SideChoice::Slots(vec![slot(0, None), slot(0, None)])),
    };
    step(state, &choices, Rolls::likeliest()).unwrap()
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

const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};
const P2B: PokemonId = PokemonId {
    side: SideId::P2,
    index: 1,
};

/// A turn in which `p1a` uses its first move at `p2a`, with these rolls chosen.
fn turn_with(state: &BattleState, chosen: &[(&str, RollValue)]) -> StepOutput {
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
    let chosen = chosen
        .iter()
        .map(|(name, value)| (name.parse::<ps_engine::RollId>().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen,
        rest: ps_engine::Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
}

fn lost(output: &StepOutput, id: PokemonId) -> u16 {
    let pokemon = output.state.pokemon(id);
    pokemon.stats().hp - pokemon.hp()
}

#[test]
fn mold_breaker_is_shown_on_coming_in() {
    let state = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            PlayerSpec {
                name: "Red".to_owned(),
                team: vec![
                    set("excadrill", "moldbreaker", &["nastyplot"]),
                    plot("snorlax"),
                ],
            },
            PlayerSpec {
                name: "Blue".to_owned(),
                team: vec![plot("snorlax"), plot("garchomp")],
            },
        ],
    })
    .unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = || Some(SideChoice::Team(vec![0, 1]));
    let output = step(
        &preview.state,
        &Choices {
            p1: teams(),
            p2: teams(),
        },
        Rolls::likeliest(),
    )
    .unwrap();
    let shown = lines(&output, LineKind::Ability);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0][1], Arg::Effect(ability("moldbreaker")));
}

#[test]
fn mold_breaker_hits_through_levitate() {
    let with = |attacker| {
        let state = started(
            [
                set("excadrill", attacker, &["highhorsepower"]),
                plot("snorlax"),
            ],
            [set("flygon", "levitate", &["nastyplot"]), plot("snorlax")],
        );
        turn(&state, 0)
    };
    let plain = with("honeygather");
    assert_eq!(lost(&plain, P2A), 0);
    assert_eq!(lines(&plain, LineKind::Immune).len(), 1);
    let broken = with("moldbreaker");
    assert!(lost(&broken, P2A) > 0);
}

#[test]
fn mold_breaker_ignores_sturdy() {
    let state = started(
        [
            set("excadrill", "moldbreaker", &["fissure"]),
            plot("snorlax"),
        ],
        [set("metagross", "sturdy", &["nastyplot"]), plot("snorlax")],
    );
    let chosen = [("t1:p1a:fissure:p2a:accuracy", RollValue::Happens(true))];
    let output = turn_with(&state, &chosen);
    assert!(lines(&output, LineKind::Immune).is_empty());
    assert_eq!(output.state.pokemon(P2A).hp(), 0);
}

#[test]
fn mold_breaker_leaves_rough_skin_and_its_holders_own_ability_alone() {
    // Rough Skin isn't breakable, so it still hurts Excadrill for making contact.
    let state = started(
        [
            set("excadrill", "moldbreaker", &["ironhead"]),
            plot("snorlax"),
        ],
        [
            set("garchomp", "roughskin", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    let output = turn(&state, 0);
    let attacker = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    assert!(lost(&output, attacker) > 0);
}

#[test]
fn lightning_rod_doesnt_draw_a_move_that_ignores_it() {
    let state = started(
        [
            set("excadrill", "moldbreaker", &["thunderpunch"]),
            plot("snorlax"),
        ],
        [
            plot("snorlax"),
            set("raichu", "lightningrod", &["nastyplot"]),
        ],
    );
    let output = turn(&state, 0);
    assert!(lines(&output, LineKind::Activate).is_empty());
    assert!(lost(&output, P2A) > 0);
    assert_eq!(output.state.pokemon(P2B).boosts().get(BoostStat::Spa), 2);
}
