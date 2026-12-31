//! The README's usage example: that it compiles, runs, and prints what the README says.
//!
//! The README's ```` ```rust ```` blocks build on each other, so none compiles alone, and
//! rustdoc's hidden `# ` lines would show on GitHub. So `readme_example` below holds all of
//! them, joined in order with a blank line between, as the body of a function. One test
//! checks that this body is exactly the README's blocks, ignoring only the function around
//! it and its indentation; the other runs it and checks what it prints against the README.
//! A change to either the README or the engine's API then breaks a test.
//!
//! The expected output is read from the README too: the comment after each `println!`
//! (a comma-separated list where a loop prints several lines), and the ```` ```text ````
//! blocks, which show what the `println!` before them, without a comment, prints.
//!
//! The example's `println!` is replaced by a macro that collects its lines, so the run can
//! be checked without capturing the test's standard output. Both files are read with
//! `include_str!`, so Cargo rebuilds the test when the README changes.

use std::cell::RefCell;
use std::error::Error;

/// The README, from the workspace's root.
const README: &str = include_str!("../../../README.md");

/// This file, to compare `readme_example`'s body with the README.
const THIS_FILE: &str = include_str!("readme.rs");

/// The line before `readme_example`'s body.
const BEGIN: &str = "    // The README's example begins.";

/// The line after `readme_example`'s body.
const END: &str = "    // The README's example ends.";

thread_local! {
    /// The lines the example has printed on this thread.
    static PRINTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Collects a line in [`PRINTED`] instead of printing it. Being defined in this file,
/// it shadows the standard library's `println!` in `readme_example`.
macro_rules! println {
    ($($arg:tt)*) => {
        PRINTED.with(|printed| printed.borrow_mut().push(format!($($arg)*)))
    };
}

/// The README's ```` ```rust ```` blocks, joined, between `BEGIN` and `END`. Kept as the
/// README has it, so not formatted by rustfmt.
#[rustfmt::skip]
#[expect(
    clippy::items_after_statements,
    clippy::collapsible_if,
    reason = "kept as the README has it, which is written to be read rather than to be short"
)]
fn readme_example() -> Result<(), Box<dyn Error>> {
    // The README's example begins.
    use ps_engine::*;

    fn pokemon(species: &str, ability: &str, moves: &[&str]) -> PokemonSet {
        PokemonSet {
            nickname: None,
            species: SpeciesId::new(species).unwrap(),
            gender: Some(Gender::F),
            shiny: false,
            ability: AbilityId::new(ability).unwrap(),
            item: None,
            nature: NatureId::new("adamant").unwrap(),
            stat_points: StatsTable { hp: 32, atk: 32, def: 0, spa: 0, spd: 0, spe: 2 },
            moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
        }
    }

    let garchomp = pokemon("garchomp", "roughskin", &["earthquake", "rockslide"]);
    let snorlax = pokemon("snorlax", "thickfat", &["bodyslam", "rest"]);

    let battle = BattleState::new(&BattleSpec {
        regulation: RegulationId::new("M-D").unwrap(),
        patch: None, // the newest one
        game_type: GameType::Singles,
        players: [
            PlayerSpec { name: "Red".into(), team: vec![garchomp] },
            PlayerSpec { name: "Blue".into(), team: vec![snorlax] },
        ],
    })?;

    // The first step opens team preview. The next takes the Pokémon each player brings,
    // by their place in the team.
    let preview = step(&battle, &Choices::none(), Rolls::likeliest())?.state;
    let team = SideChoice::Team(vec![0]);
    let teams = Choices { p1: Some(team.clone()), p2: Some(team) };
    let turn_1 = step(&preview, &teams, Rolls::likeliest())?.state;

    if let Phase::Awaiting(requests) = turn_1.phase() {
        if let Request::Move { active, .. } = &requests.p1 {
            for option in &active[0].moves {
                println!("{}", option.id); // earthquake, rockslide
            }
        }
    }

    let first_move = SlotChoice::Move { index: 0, target: None, mega: false };
    let choice = SideChoice::Slots(vec![first_move]);
    check_choice(&turn_1, SideId::P1, &choice)?;

    let choices = Choices { p1: Some(choice.clone()), p2: Some(choice) };
    let played = step(&turn_1, &choices, Rolls::likeliest())?;

    let snorlax = PokemonId { side: SideId::P2, index: 0 };
    println!("{}", turn_1.pokemon(snorlax).hp()); // 267
    println!("{}", played.state.pokemon(snorlax).hp()); // 89

    for roll in &played.rolls {
        println!("{} = {:?}", roll.id, roll.value);
    }

    use std::collections::BTreeMap;

    let crit: RollId = "t1:p1a:earthquake:p2a:crit".parse()?;
    let chosen = BTreeMap::from([(crit, RollValue::Happens(true))]);
    let rolls = Rolls { chosen: &chosen, rest: Rest::Likeliest };

    let with_crit = step(&turn_1, &choices, rolls)?;
    println!("{}", with_crit.state.pokemon(snorlax).hp()); // 15
    // The README's example ends.
    Ok(())
}

/// The README's fenced blocks, in order, as their language and their lines.
fn readme_blocks() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut blocks = Vec::new();
    let mut lines = README.lines();
    while let Some(line) = lines.next() {
        if let Some(language) = line.strip_prefix("```") {
            let content = lines.by_ref().take_while(|line| *line != "```").collect();
            blocks.push((language, content));
        }
    }
    blocks
}

#[test]
fn the_example_is_the_readmes_rust_blocks() {
    let readme = readme_blocks()
        .into_iter()
        .filter(|(language, _)| *language == "rust")
        .map(|(_, lines)| lines.join("\n"))
        .collect::<Vec<_>>()
        .join("\n\n");

    let (_, after_begin) = THIS_FILE.split_once(&format!("\n{BEGIN}\n")).unwrap();
    let (body, _) = after_begin.split_once(&format!("\n{END}\n")).unwrap();
    let example = body
        .lines()
        .map(|line| line.strip_prefix("    ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(example, readme);
}

#[test]
fn the_example_prints_what_the_readme_shows() {
    let mut expected = Vec::new();
    for (language, lines) in readme_blocks() {
        match language {
            "rust" => {
                for line in lines.iter().filter(|line| line.contains("println!(")) {
                    if let Some((_, comment)) = line.split_once("); // ") {
                        expected.extend(comment.split(", ").map(str::to_owned));
                    }
                }
            }
            "text" => expected.extend(lines.into_iter().map(str::to_owned)),
            _ => {}
        }
    }

    readme_example().unwrap();
    let printed = PRINTED.with(RefCell::take);
    assert_eq!(printed, expected);
}
