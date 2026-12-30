//! Setting up a battle, and the two steps that start it.

use ps_engine::{
    AbilityId, BattleSpec, BattleState, Choices, GameType, Gender, MoveId, NatureId, PatchId,
    Phase, PlayerSpec, PokemonId, PokemonSet, Position, RegulationId, Request, Rolls, SideChoice,
    SideId, SpecError, SpecProblem, SpeciesId, StatsTable, StepError, check_choice, step,
};

const NO_POINTS: StatsTable = StatsTable {
    hp: 0,
    atk: 0,
    def: 0,
    spa: 0,
    spd: 0,
    spe: 0,
};

fn set(species: &str, ability: &str, nature: &str, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::M),
        shiny: false,
        ability: AbilityId::new(ability).unwrap(),
        item: None,
        nature: NatureId::new(nature).unwrap(),
        stat_points: NO_POINTS,
        moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
    }
}

fn garchomp() -> PokemonSet {
    set(
        "garchomp",
        "roughskin",
        "jolly",
        &["earthquake", "protect", "rockslide", "dragonclaw"],
    )
}

fn spec(team: Vec<PokemonSet>) -> BattleSpec {
    BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None,
        game_type: GameType::Doubles,
        players: [
            PlayerSpec {
                name: "Red".to_owned(),
                team,
            },
            PlayerSpec {
                name: "Blue".to_owned(),
                team: vec![garchomp(); 2],
            },
        ],
    }
}

fn patch(id: &str) -> PatchId {
    id.parse().unwrap()
}

/// What's wrong with the first Pokémon of a team.
fn problem(set: PokemonSet) -> SpecProblem {
    match BattleState::new(&spec(vec![set, garchomp()])) {
        Err(SpecError::Pokemon { id, problem }) => {
            assert_eq!(
                id,
                PokemonId {
                    side: SideId::P1,
                    index: 0
                }
            );
            problem
        }
        other => panic!("expected a problem with the Pokémon, got {other:?}"),
    }
}

/// The expected values come from running Showdown at commit 24c80ee with the same
/// sets.
#[test]
fn pokemon_match_showdowns() {
    let points = |hp, atk, def, spa, spd, spe| StatsTable {
        hp,
        atk,
        def,
        spa,
        spd,
        spe,
    };
    let team = vec![
        PokemonSet {
            stat_points: points(2, 32, 0, 0, 0, 32),
            ..garchomp()
        },
        PokemonSet {
            nickname: Some("A very long nickname indeed".to_owned()),
            gender: Some(Gender::F),
            stat_points: points(32, 0, 20, 0, 12, 0),
            ..set("milotic", "marvelscale", "bold", &["scald", "recover"])
        },
        PokemonSet {
            gender: None,
            stat_points: points(0, 0, 0, 32, 0, 0),
            ..set("rotomwash", "levitate", "modest", &["hydropump"])
        },
        set("venusaur", "overgrow", "serious", &["sludgebomb"]),
        PokemonSet {
            gender: None,
            stat_points: points(0, 32, 0, 0, 0, 32),
            ..set("kangaskhan", "earlybird", "adamant", &["fakeout"])
        },
    ];
    let state = BattleState::new(&spec(team)).unwrap();
    let side = state.side(SideId::P1);
    assert_eq!(side.name(), "Red");

    let expected = [
        (
            "Garchomp",
            Gender::M,
            points(185, 182, 115, 90, 105, 169),
            vec![12, 8, 12, 16],
        ),
        (
            "A very long nickname",
            Gender::F,
            points(202, 72, 130, 120, 157, 101),
            vec![16, 8],
        ),
        (
            "Rotom",
            Gender::N,
            points(125, 76, 127, 172, 127, 106),
            vec![8],
        ),
        (
            "Venusaur",
            Gender::M,
            points(155, 102, 103, 120, 120, 100),
            vec![12],
        ),
        (
            "Kangaskhan",
            Gender::F,
            points(180, 161, 100, 54, 100, 142),
            vec![12],
        ),
    ];
    assert_eq!(side.pokemon().len(), expected.len());
    for (pokemon, (name, gender, stats, pp)) in side.pokemon().iter().zip(expected) {
        assert_eq!(pokemon.name(), name);
        assert_eq!(pokemon.gender(), gender, "{name}");
        assert_eq!(*pokemon.stats(), stats, "{name}");
        assert_eq!(pokemon.hp(), stats.hp, "{name}");
        let max_pp: Vec<_> = pokemon.moves().iter().map(|m| m.max_pp).collect();
        assert_eq!(max_pp, pp, "{name}");
        assert!(pokemon.moves().iter().all(|m| m.pp == m.max_pp));
    }
}

#[test]
fn the_patch_is_the_newest_the_regulation_is_played_in() {
    let patch_for = |regulation, date: Option<&str>| {
        BattleState::new(&BattleSpec {
            regulation: RegulationId::new(regulation).unwrap(),
            patch: date.map(patch),
            ..spec(vec![garchomp(); 2])
        })
        .map(|state| state.patch())
    };
    let newest = ps_data::latest().id;
    assert_eq!(patch_for("M-D", None), Ok(newest));
    assert_eq!(patch_for("M-A", None), Ok(patch("2026.4.11")));
    assert_eq!(patch_for("M-B", None), Ok(patch("2026.6.17")));
    assert_eq!(patch_for("M-B", Some("2026.6.17")), Ok(patch("2026.6.17")));
    // A date between patches means the one before it.
    assert_eq!(patch_for("M-B", Some("2026.7.1")), Ok(patch("2026.6.17")));
    assert_eq!(patch_for("M-D", Some("2030.1.1")), Ok(newest));

    assert_eq!(
        patch_for("M-D", Some("2026.7.1")),
        Err(SpecError::NotPlayed {
            regulation: RegulationId::new("M-D").unwrap(),
            patch: patch("2026.6.17"),
        })
    );
    assert_eq!(
        patch_for("M-A", Some("2020.1.1")),
        Err(SpecError::PatchTooOld(patch("2020.1.1")))
    );
}

#[test]
fn an_older_regulation_on_its_own_showdown_mod_is_refused() {
    // A date between patches means the one before it, and a date past the newest
    // patch means the newest.
    let newest = ps_data::latest().id;
    for (regulation, date, resolved, showdown_mod) in [
        ("M-A", "2026.6.17", patch("2026.6.17"), "championsregma"),
        ("M-A", "2026.8.1", patch("2026.6.17"), "championsregma"),
        ("M-B", "2026.9.9", patch("2026.9.9"), "championsregmb"),
        ("M-B", "2026.12.2", patch("2026.12.2"), "championsregmb"),
        ("M-B", "2030.1.1", newest, "championsregmb"),
    ] {
        assert_eq!(
            BattleState::new(&BattleSpec {
                regulation: RegulationId::new(regulation).unwrap(),
                patch: Some(patch(date)),
                ..spec(vec![garchomp(); 2])
            }),
            Err(SpecError::OwnMod {
                regulation: RegulationId::new(regulation).unwrap(),
                patch: resolved,
                showdown_mod,
            }),
            "{regulation} on {date}"
        );
    }
    assert_eq!(
        SpecError::OwnMod {
            regulation: RegulationId::new("M-A").unwrap(),
            patch: patch("2026.6.17"),
            showdown_mod: "championsregma",
        }
        .to_string(),
        "regulation M-A in patch 2026.6.17 runs on Showdown's mod championsregma, which the \
         engine doesn't support"
    );
    // Showdown has no M-A format at all on 2026.9.9.
    assert!(matches!(
        BattleState::new(&BattleSpec {
            regulation: RegulationId::new("M-A").unwrap(),
            patch: Some(patch("2026.9.9")),
            ..spec(vec![garchomp(); 2])
        }),
        Err(SpecError::NotPlayed { .. })
    ));
}

#[test]
fn every_regulation_starts_on_its_newest_patch() {
    for regulation in ps_data::data().regulations.keys() {
        let state = BattleState::new(&BattleSpec {
            regulation: RegulationId::new(regulation).unwrap(),
            patch: None,
            ..spec(vec![garchomp(); 2])
        })
        .unwrap_or_else(|error| panic!("{regulation}: {error}"));
        let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
        let teams = Choices {
            p1: Some(SideChoice::Team(vec![0, 1])),
            p2: Some(SideChoice::Team(vec![0, 1])),
        };
        let started = step(&preview.state, &teams, Rolls::likeliest())
            .unwrap_or_else(|stopped| panic!("{regulation}: {}", stopped.error));
        assert_eq!(started.state.turn(), 1, "{regulation}");
    }
}

#[test]
fn teams_fill_their_places_on_the_field_and_have_at_most_six() {
    for size in [0, 1, 7] {
        let error = BattleState::new(&spec(vec![garchomp(); size])).unwrap_err();
        assert_eq!(
            error,
            SpecError::TeamSize {
                player: 1,
                size,
                min: 2
            }
        );
    }
    assert_eq!(
        SpecError::TeamSize {
            player: 1,
            size: 1,
            min: 2
        }
        .to_string(),
        "player 1 has 1 Pokémon; a team has 2 to 6"
    );
    assert!(BattleState::new(&spec(vec![garchomp(); 2])).is_ok());
    let singles = |size| BattleSpec {
        game_type: GameType::Singles,
        ..spec(vec![garchomp(); size])
    };
    assert_eq!(
        BattleState::new(&singles(0)).unwrap_err(),
        SpecError::TeamSize {
            player: 1,
            size: 0,
            min: 1
        }
    );
    assert!(BattleState::new(&singles(1)).is_ok());
    // Duplicates break the regulation's rules, but the engine can play them.
    assert!(BattleState::new(&spec(vec![garchomp(); 6])).is_ok());
}

#[test]
fn problems_with_a_pokemon_are_named() {
    let no_gender = PokemonSet {
        gender: None,
        ..garchomp()
    };
    assert_eq!(problem(no_gender), SpecProblem::MissingGender);

    for count in [0, 5] {
        let set = PokemonSet {
            moves: vec![MoveId::new("protect").unwrap(); count],
            ..garchomp()
        };
        assert_eq!(problem(set), SpecProblem::MoveCount(count));
    }
}

#[test]
fn things_from_later_patches_are_refused() {
    // Added in 2026.6.17. No species, item or move has been added since the first
    // patch, so an ability is the only thing to test with.
    let fire_mane = AbilityId::new("firemane").unwrap();
    let in_regulation = |regulation| {
        BattleState::new(&BattleSpec {
            regulation: RegulationId::new(regulation).unwrap(),
            ..spec(vec![
                PokemonSet {
                    ability: fire_mane,
                    ..garchomp()
                },
                garchomp(),
            ])
        })
    };
    assert_eq!(
        in_regulation("M-A"),
        Err(SpecError::Pokemon {
            id: PokemonId {
                side: SideId::P1,
                index: 0
            },
            problem: SpecProblem::Ability(fire_mane),
        })
    );
    assert!(in_regulation("M-B").is_ok());
}

#[test]
fn a_cosmetic_forme_has_its_species_stats() {
    let vivillon = |id| set(id, "shielddust", "serious", &["protect"]);
    let state = BattleState::new(&spec(vec![vivillon("vivillon"), vivillon("vivillonpolar")]));
    let state = state.unwrap();
    let [plain, polar] = state.side(SideId::P1).pokemon() else {
        panic!("expected two Pokémon");
    };
    assert_eq!(polar.species().as_str(), "vivillonpolar");
    assert_eq!(polar.name(), "Vivillon");
    assert_eq!(polar.stats(), plain.stats());
}

#[test]
fn names_are_cut_at_20_utf16_units() {
    let name = |nickname: &str| {
        let set = PokemonSet {
            nickname: Some(nickname.to_owned()),
            ..garchomp()
        };
        let state = BattleState::new(&spec(vec![set, garchomp()])).unwrap();
        state.side(SideId::P1).pokemon()[0].name().to_owned()
    };
    // An accented letter is one unit, and an emoji is two.
    assert_eq!(name("ééééééééééééééééééééé"), "é".repeat(20));
    assert_eq!(name("eighteen letters!!🔥🔥"), "eighteen letters!!🔥");
    // Half of the emoji would fit, so it's left out.
    assert_eq!(name("nineteen letters!!!🔥"), "nineteen letters!!!");
}

#[test]
fn the_first_step_takes_no_choices_and_ends_at_team_preview() {
    let state = BattleState::new(&spec(vec![garchomp(); 2])).unwrap();
    assert_eq!(state.phase(), Phase::NotStarted);

    let before = state.clone();
    let choices = Choices {
        p1: Some(SideChoice::Team(vec![0])),
        p2: None,
    };
    let refused = step(&state, &choices, Rolls::likeliest()).map_err(|stopped| stopped.error);
    assert!(matches!(refused, Err(StepError::InvalidChoice(_))));
    assert_eq!(
        check_choice(&state, SideId::P1, &SideChoice::Team(vec![0])),
        refused.map(drop)
    );
    let preview = step(&state, &Choices::none(), Rolls::list(&[7])).unwrap();
    assert_eq!(state, before);
    assert_eq!(preview.consumed, 0);
    assert!(preview.rolls.is_empty());
    let Phase::Awaiting(requests) = preview.state.phase() else {
        panic!("it should ask for teams");
    };
    assert!(matches!(requests.p1, Request::TeamPreview { bring: 4, .. }));
}

#[test]
fn the_second_step_sends_out_the_leads_and_asks_for_moves() {
    let state = BattleState::new(&spec(vec![garchomp(), garchomp()])).unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = Choices {
        p1: Some(SideChoice::Team(vec![1])),
        p2: Some(SideChoice::Team(vec![0])),
    };
    // Each side's team is checked alone as the step reads it.
    assert_eq!(
        check_choice(&preview.state, SideId::P1, &SideChoice::Team(vec![1])),
        Ok(())
    );
    assert!(matches!(
        check_choice(&preview.state, SideId::P2, &SideChoice::Team(vec![2])),
        Err(StepError::InvalidChoice(_))
    ));
    let started = step(&preview.state, &teams, Rolls::likeliest()).unwrap();
    let state = &started.state;
    assert_eq!(state.turn(), 1);
    assert_eq!(state.side(SideId::P1).lineup(), [1, 0]);
    let lead = PokemonId {
        side: SideId::P1,
        index: 1,
    };
    assert_eq!(state.position(lead), Some(Position::P1A));
    let Phase::Awaiting(requests) = state.phase() else {
        panic!("it should ask for moves");
    };
    let Request::Move { active, .. } = &requests.p1 else {
        panic!("it should ask for moves");
    };
    assert_eq!(active.len(), 2);
    assert_eq!(active[0].moves.len(), 4);
    // Teams can't be chosen again.
    assert!(matches!(
        step(state, &teams, Rolls::likeliest()).map_err(|stopped| stopped.error),
        Err(StepError::InvalidChoice(_))
    ));
    assert!(matches!(
        check_choice(state, SideId::P1, &SideChoice::Team(vec![1])),
        Err(StepError::InvalidChoice(_))
    ));
}

#[test]
fn an_unported_ability_stops_the_battle_when_it_comes_in() {
    let mut team = vec![garchomp(), garchomp()];
    team[1] = set("clefable", "angershell", "jolly", &["protect"]);
    let state = BattleState::new(&spec(team)).unwrap();
    let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
    let teams = |p1| Choices {
        p1: Some(SideChoice::Team(p1)),
        p2: Some(SideChoice::Team(vec![0])),
    };
    // Brought but not sent out: it doesn't matter yet.
    let team_of_one = BattleState::new(&spec(vec![
        garchomp(),
        garchomp(),
        set("clefable", "angershell", "jolly", &["protect"]),
    ]))
    .unwrap();
    let one = step(&team_of_one, &Choices::none(), Rolls::likeliest()).unwrap();
    assert!(step(&one.state, &teams(vec![0, 1]), Rolls::likeliest()).is_ok());
    assert_eq!(
        step(&preview.state, &teams(vec![0, 1]), Rolls::likeliest())
            .map_err(|stopped| stopped.error),
        Err(StepError::Unported("ability: Anger Shell".into()))
    );
}

#[test]
fn a_battle_can_be_saved_and_loaded() {
    let state = BattleState::new(&spec(vec![garchomp(); 2])).unwrap();
    let json = serde_json::to_string(&state).unwrap();
    assert_eq!(serde_json::from_str::<BattleState>(&json).unwrap(), state);
}
