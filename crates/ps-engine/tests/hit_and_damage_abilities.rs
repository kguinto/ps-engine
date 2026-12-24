//! Abilities that act as a move is used, hits or hurts: Inner Focus, Scrappy, Pressure,
//! Unnerve, Rock Head and Sturdy.
//!
//! These check what each does on its own. Whether they act as Showdown's do is checked
//! against recordings of Showdown, in `parity/`.

use ps_engine::{
    AbilityId, Arg, BattleSpec, BattleState, BoostStat, Choices, Effect, GameType, Gender,
    LineKind, LogEntry, MoveId, NatureId, PlayerSpec, PokemonId, PokemonSet, Position,
    RegulationId, RollId, RollValue, Rolls, SideChoice, SideId, SlotChoice, SpeciesId, StatsTable,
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

/// The step that sends out the leads, and the battle at its first turn.
fn started(p1: [PokemonSet; 2], p2: [PokemonSet; 2]) -> StepOutput {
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
    step(&preview.state, &teams, Rolls::likeliest()).unwrap()
}

/// A turn in which everyone uses their first move, `p1a`'s at `p1a_at` if given, and
/// the rest at nobody in particular, with these rolls chosen.
fn turn(state: &BattleState, p1a_at: Option<Position>, chosen: &[(&str, RollValue)]) -> StepOutput {
    let slot = |target| SlotChoice::Move {
        index: 0,
        target,
        mega: false,
    };
    let choices = Choices {
        p1: Some(SideChoice::Slots(vec![slot(p1a_at), slot(None)])),
        p2: Some(SideChoice::Slots(vec![slot(None), slot(None)])),
    };
    let chosen = chosen
        .iter()
        .map(|(name, value)| (name.parse::<RollId>().unwrap(), value.clone()))
        .collect();
    let rolls = Rolls {
        chosen: &chosen,
        rest: ps_engine::Rest::Likeliest,
    };
    step(state, &choices, rolls).unwrap()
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

fn from(id: &str) -> Arg {
    Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(ability(id)))))
}

const P1A: PokemonId = PokemonId {
    side: SideId::P1,
    index: 0,
};
const P2A: PokemonId = PokemonId {
    side: SideId::P2,
    index: 0,
};

#[test]
fn inner_focus_and_scrappy_keep_intimidate_off_attack() {
    for blocker in ["innerfocus", "scrappy"] {
        let output = started(
            [set("kangaskhan", blocker, &["nastyplot"]), plot("snorlax")],
            [
                set("gyarados", "intimidate", &["nastyplot"]),
                plot("snorlax"),
            ],
        );
        assert_eq!(output.state.pokemon(P1A).boosts().get(BoostStat::Atk), 0);
        let fail = lines(&output, LineKind::Fail);
        assert_eq!(fail.len(), 1, "{blocker}");
        assert_eq!(fail[0][1], Arg::Text("unboost".into()));
        assert_eq!(fail[0][2], Arg::Stat(BoostStat::Atk));
        assert_eq!(fail[0][3], from(blocker));
        // The partner's Attack still falls.
        let partner = PokemonId {
            side: SideId::P1,
            index: 1,
        };
        assert_eq!(
            output.state.pokemon(partner).boosts().get(BoostStat::Atk),
            -1
        );
    }
}

#[test]
fn inner_focus_keeps_its_holder_from_flinching() {
    let flinch = [("t1:p1a:ironhead:p2a:flinch", RollValue::Happens(true))];
    let with = |ability| {
        let state = started(
            [
                set("kangaskhan", "honeygather", &["ironhead"]),
                plot("snorlax"),
            ],
            [set("snorlax", ability, &["nastyplot"]), plot("snorlax")],
        )
        .state;
        turn(&state, Some(Position::P2A), &flinch)
    };
    assert_eq!(lines(&with("honeygather"), LineKind::Cant).len(), 1);
    let focused = with("innerfocus");
    assert!(lines(&focused, LineKind::Cant).is_empty());
    // It still raises its Special Attack with Nasty Plot.
    assert_eq!(focused.state.pokemon(P2A).boosts().get(BoostStat::Spa), 2);
}

#[test]
fn scrappy_hits_ghost_types_with_normal_moves() {
    let with = |ability| {
        let state = started(
            [set("kangaskhan", ability, &["bodyslam"]), plot("snorlax")],
            [plot("gengar"), plot("snorlax")],
        )
        .state;
        let output = turn(&state, Some(Position::P2A), &[]);
        let gengar = output.state.pokemon(P2A);
        (
            lines(&output, LineKind::Immune).len(),
            gengar.stats().hp - gengar.hp(),
        )
    };
    let (immune, lost) = with("honeygather");
    assert_eq!((immune, lost), (1, 0));
    let (immune, lost) = with("scrappy");
    assert_eq!(immune, 0);
    assert!(lost > 0);
}

#[test]
fn pressure_is_shown_and_takes_more_pp_from_foes() {
    let start = started(
        [
            set("kangaskhan", "honeygather", &["bodyslam"]),
            plot("snorlax"),
        ],
        [
            set("aerodactyl", "pressure", &["nastyplot"]),
            plot("snorlax"),
        ],
    );
    assert!(
        lines(&start, LineKind::Ability)
            .iter()
            .any(|args| args[1] == Arg::Effect(ability("pressure")))
    );
    let pp = |output: &StepOutput, who| output.state.pokemon(who).moves()[0].pp;
    let before = pp(&start, P1A);
    let output = turn(&start.state, Some(Position::P2A), &[]);
    assert_eq!(pp(&output, P1A), before - 2);
    // At the other foe, without Pressure, only one.
    let output = turn(&start.state, Some(Position::P2B), &[]);
    assert_eq!(pp(&output, P1A), before - 1);
    // Its holder's own moves use one as usual.
    assert_eq!(pp(&output, P2A), pp(&start, P2A) - 1);
}

#[test]
fn unnerve_is_shown_on_coming_in() {
    let start = started(
        [
            set("kangaskhan", "unnerve", &["nastyplot"]),
            plot("snorlax"),
        ],
        [plot("snorlax"), plot("snorlax")],
    );
    let shown = lines(&start, LineKind::Ability);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0][1], Arg::Effect(ability("unnerve")));
}

#[test]
fn rock_head_keeps_recoil_off_its_holder() {
    let with = |ability| {
        let state = started(
            [set("kangaskhan", ability, &["doubleedge"]), plot("snorlax")],
            [plot("snorlax"), plot("snorlax")],
        )
        .state;
        let output = turn(&state, Some(Position::P2A), &[]);
        let kangaskhan = output.state.pokemon(P1A);
        (
            kangaskhan.stats().hp - kangaskhan.hp(),
            lines(&output, LineKind::Damage).len(),
        )
    };
    let (lost, damage_lines) = with("honeygather");
    assert!(lost > 0);
    assert_eq!(damage_lines, 2);
    assert_eq!(with("rockhead"), (0, 1));
}

#[test]
fn sturdy_survives_a_knockout_from_full_hp_with_1_hp() {
    // Close Combat is four times as strong against Aggron's types.
    let state = started(
        [
            set("machamp", "honeygather", &["closecombat"]),
            plot("snorlax"),
        ],
        [set("aggron", "sturdy", &["nastyplot"]), plot("snorlax")],
    )
    .state;
    let output = turn(&state, Some(Position::P2A), &[]);
    assert_eq!(output.state.pokemon(P2A).hp(), 1);
    let shown = lines(&output, LineKind::Ability);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0][1], Arg::Effect(ability("sturdy")));

    // Without Sturdy, it faints.
    let state = started(
        [
            set("machamp", "honeygather", &["closecombat"]),
            plot("snorlax"),
        ],
        [
            set("aggron", "honeygather", &["nastyplot"]),
            plot("snorlax"),
        ],
    )
    .state;
    let output = turn(&state, Some(Position::P2A), &[]);
    assert_eq!(output.state.pokemon(P2A).hp(), 0);
}

#[test]
fn sturdy_makes_its_holder_immune_to_one_hit_knockout_moves() {
    let state = started(
        [
            set("kangaskhan", "honeygather", &["fissure"]),
            plot("snorlax"),
        ],
        [set("aggron", "sturdy", &["nastyplot"]), plot("snorlax")],
    )
    .state;
    let output = turn(&state, Some(Position::P2A), &[]);
    let immune = lines(&output, LineKind::Immune);
    assert_eq!(immune.len(), 1);
    assert_eq!(immune[0][1], from("sturdy"));
    // Stopped before accuracy, so nothing is rolled for it.
    assert!(
        !output
            .rolls
            .iter()
            .any(|roll| roll.id.to_string().contains("fissure"))
    );
    assert_eq!(lines(&output, LineKind::Fail).len(), 0);
}

fn holding(mut pokemon: PokemonSet, item: &str) -> PokemonSet {
    pokemon.item = Some(ps_engine::ItemId::new(item).unwrap());
    pokemon
}

#[test]
fn unnerve_keeps_its_holders_foes_from_eating_berries() {
    // Drain Punch takes Snorlax below half, where it would eat its Sitrus Berry.
    let with = |partner: &str| {
        let state = started(
            [
                set("machamp", "honeygather", &["drainpunch"]),
                set("kangaskhan", partner, &["nastyplot"]),
            ],
            [holding(plot("snorlax"), "sitrusberry"), plot("snorlax")],
        )
        .state;
        turn(&state, Some(Position::P2A), &[])
    };
    let eaten = with("honeygather");
    assert_eq!(lines(&eaten, LineKind::EndItem).len(), 1);
    assert_eq!(eaten.state.pokemon(P2A).item(), None);
    let unnerved = with("unnerve");
    assert!(lines(&unnerved, LineKind::EndItem).is_empty());
    assert!(unnerved.state.pokemon(P2A).item().is_some());
}

#[test]
fn sturdy_acts_before_focus_sash_which_is_kept() {
    let state = started(
        [
            set("machamp", "honeygather", &["closecombat"]),
            plot("snorlax"),
        ],
        [
            holding(set("aggron", "sturdy", &["nastyplot"]), "focussash"),
            plot("snorlax"),
        ],
    )
    .state;
    let output = turn(&state, Some(Position::P2A), &[]);
    assert_eq!(output.state.pokemon(P2A).hp(), 1);
    assert_eq!(lines(&output, LineKind::Ability).len(), 1);
    assert!(lines(&output, LineKind::EndItem).is_empty());
    assert!(output.state.pokemon(P2A).item().is_some());
}

#[test]
fn rough_skin_holders_hurt_a_spread_moves_user_left_to_right_not_by_speed() {
    // Showdown runs `DamagingHit` as one event across every target and sorts it without
    // Speed. Garchomp is faster than Snorlax, but Snorlax is on the left.
    let state = started(
        [
            set("kangaskhan", "honeygather", &["breakingswipe"]),
            plot("metagross"),
        ],
        [
            set("snorlax", "roughskin", &["nastyplot"]),
            set("garchomp", "roughskin", &["nastyplot"]),
        ],
    )
    .state;
    let output = turn(&state, None, &[]);
    let hurt_by: Vec<_> = lines(&output, LineKind::Damage)
        .into_iter()
        .filter_map(|args| match args.last() {
            Some(Arg::Tag(Tag::Of, Some(of))) => match **of {
                Arg::Pokemon(ref pokemon) => pokemon.position,
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(hurt_by, [Position::P2A, Position::P2B]);
}
