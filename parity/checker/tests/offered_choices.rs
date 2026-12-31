//! Checks that the engine takes a turn's choice exactly when its request offers it: every
//! choice the request shows is taken, and a sample of others is refused.
//!
//! Each scenario, and each random battle if they're recorded, is played as the parity
//! check plays it. At every decision where both sides choose what their Pokémon do, each
//! slot is tried with each choice its options offer, and with some they don't: a move past
//! its last, a move shown as disabled, a target the move can't have, Mega Evolution it
//! isn't offered, a switch while it's shown as trapped, to a Pokémon on the field or to
//! none, and passing. The other slots, and the other side, are given the first move
//! they're offered. A refusal names the position it's about, which says whether it was
//! the slot tried; if another slot's first move is refused as unavailable, the choice is
//! tried again from what that showed. A choice is taken when the engine goes past reading
//! the choices, even if it then stops at something it can't do yet. Turn choices only:
//! choosing who replaces a fainted Pokémon isn't tried.
//!
//! Some things are hidden from the last Pokémon on a side's field, and its request only
//! says that a move might be disabled, that it might be locked into one, or that it might
//! be trapped. A choice the request offers can then be refused as unavailable, showing what
//! was hidden: that's what the request warned of. With those warnings, a move it chooses
//! can also turn out to be Struggle, which takes no Mega Evolution and ignores a move shown
//! as disabled, so those two refusals aren't tried then. A Pokémon offered only Struggle,
//! or locked into a move, has its choice to Mega Evolve too left out rather than refused,
//! as in Showdown, so that isn't tried either.
//!
//! The random battles are in `.cache/`, recorded by `cargo xtask parity record`; without
//! them, as in CI's test job, only the scenarios are played, and CI's parity job runs this
//! again after recording them. Each try is a step played with the likeliest rolls, and a
//! hundred thousand of them take a few seconds, so it runs with the other tests.
//!
//! Usage: `cargo test -p parity --locked --test offered_choices`

use std::fmt::Write;

use parity::battle_files::BattleFiles;
use parity::check;
use parity::threads;
use ps_engine::{
    ActiveOptions, BattleState, Choices, GameType, MoveTarget, Phase, Position, Request, Rolls,
    SideChoice, SideId, SideInfo, Slot, SlotChoice, StepError, step,
};

/// How a choice should go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expected {
    /// Taken.
    Taken,
    /// Taken, or refused as unavailable because the request warned it might be.
    TakenOrShown,
    /// Refused, as invalid or unavailable.
    Refused,
}

/// A decision's requests: each side's options for each slot, and its side.
struct Decision {
    game_type: GameType,
    sides: [(Vec<ActiveOptions>, SideInfo); 2],
}

impl Decision {
    /// The decision a state is at, if both sides choose what their Pokémon do.
    fn of(state: &BattleState) -> Option<Self> {
        let Phase::Awaiting(requests) = state.phase() else {
            return None;
        };
        let side = |request: &Request| match request {
            Request::Move { active, side, .. } => Some((active.clone(), side.clone())),
            _ => None,
        };
        Some(Self {
            game_type: state.game_type(),
            sides: [side(&requests.p1)?, side(&requests.p2)?],
        })
    }

    fn slots(&self) -> &'static [Slot] {
        &[Slot::A, Slot::B][..self.game_type.active_per_side()]
    }

    /// Whether the Pokémon in a slot can act: it hasn't fainted, and isn't inside its
    /// partner's mouth through Commander.
    fn can_act(&self, side: SideId, index: usize) -> bool {
        let pokemon = &self.sides[side.index()].1.pokemon[index];
        pokemon.hp > 0 && !pokemon.commanding
    }

    /// The first move a slot is offered, or a pass if it can't act.
    fn plain(&self, side: SideId, index: usize) -> SlotChoice {
        if !self.can_act(side, index) {
            return SlotChoice::Pass;
        }
        let options = &self.sides[side.index()].0[index];
        if options.locked.is_some() {
            return locked_move();
        }
        let position = Position::new(side, self.slots()[index]);
        options
            .moves
            .iter()
            .enumerate()
            .filter(|(_, option)| !option.disabled)
            .find_map(|(i, option)| {
                let target = self.targets(position, option.target).into_iter().next()?;
                Some(move_choice(i, target, false))
            })
            .expect("a Pokémon that can act is offered a move")
    }

    /// The targets a slot can give a move aimed this way: `None` for none.
    fn targets(&self, user: Position, target: Option<MoveTarget>) -> Vec<Option<Position>> {
        let Some(kind) = target.filter(|kind| needs_target(*kind)) else {
            return vec![None];
        };
        let mut targets = Vec::new();
        if self.game_type == GameType::Singles {
            targets.push(None);
        }
        for side in SideId::ALL {
            for &slot in self.slots() {
                let at = Position::new(side, slot);
                if valid_target(kind, user, at) {
                    targets.push(Some(at));
                }
            }
        }
        targets
    }

    /// Every choice a slot is offered, and a sample of others, with how each should go.
    fn tries(&self, side: SideId, index: usize) -> Vec<(SlotChoice, Expected)> {
        let (active, info) = &self.sides[side.index()];
        let options = &active[index];
        let position = Position::new(side, self.slots()[index]);
        let mut tries = vec![(SlotChoice::Pass, Expected::Refused)];
        let maybe_move = options.maybe_disabled || options.maybe_locked;
        let move_expected = if maybe_move {
            Expected::TakenOrShown
        } else {
            Expected::Taken
        };

        if options.locked.is_some() {
            tries.extend([
                (locked_move(), Expected::Taken),
                (SlotChoice::Default, Expected::Taken),
                (move_choice(1, None, false), Expected::Refused),
                (
                    move_choice(0, Some(foe_of(position)), false),
                    Expected::Refused,
                ),
            ]);
        } else {
            let struggles = options.moves.len() == 1 && options.moves[0].pp.is_none();
            tries.push((SlotChoice::Default, move_expected));
            let past_last = u8::try_from(options.moves.len()).expect("a few moves");
            tries.push((
                move_choice(past_last.into(), None, false),
                Expected::Refused,
            ));
            for (i, option) in options.moves.iter().enumerate() {
                let targets = self.targets(position, option.target);
                if option.disabled {
                    if !maybe_move {
                        tries.push((move_choice(i, targets[0], false), Expected::Refused));
                    }
                    continue;
                }
                for &target in &targets {
                    tries.push((move_choice(i, target, false), move_expected));
                    if options.can_mega {
                        tries.push((move_choice(i, target, true), move_expected));
                    } else if !maybe_move && !struggles {
                        tries.push((move_choice(i, target, true), Expected::Refused));
                    }
                }
                for target in self.wrong_targets(position, option.target) {
                    tries.push((move_choice(i, target, false), Expected::Refused));
                }
            }
        }

        let active_per_side = self.game_type.active_per_side();
        let switch = |place: usize| SlotChoice::Switch(u8::try_from(place).expect("a few"));
        for (place, pokemon) in info.pokemon.iter().enumerate().skip(active_per_side) {
            let expected = if pokemon.hp == 0 || options.trapped {
                Expected::Refused
            } else if options.maybe_trapped {
                Expected::TakenOrShown
            } else {
                Expected::Taken
            };
            tries.push((switch(place), expected));
        }
        tries.push((switch(index), Expected::Refused));
        tries.push((switch(info.pokemon.len()), Expected::Refused));
        tries
    }

    /// Targets a slot can't give a move aimed this way.
    fn wrong_targets(&self, user: Position, target: Option<MoveTarget>) -> Vec<Option<Position>> {
        let Some(kind) = target.filter(|kind| needs_target(*kind)) else {
            return vec![Some(foe_of(user))];
        };
        let mut wrong = Vec::new();
        if self.game_type == GameType::Doubles {
            wrong.push(None);
        }
        for side in SideId::ALL {
            for &slot in self.slots() {
                let at = Position::new(side, slot);
                if !valid_target(kind, user, at) {
                    wrong.push(Some(at));
                }
            }
        }
        wrong
    }
}

fn move_choice(index: usize, target: Option<Position>, mega: bool) -> SlotChoice {
    SlotChoice::Move {
        index: u8::try_from(index).expect("a few moves"),
        target,
        mega,
    }
}

/// The choice of a locked Pokémon: its first move, with no target.
fn locked_move() -> SlotChoice {
    move_choice(0, None, false)
}

fn foe_of(position: Position) -> Position {
    Position::new(position.side.foe(), Slot::A)
}

/// Whether a move aimed this way needs its target chosen in doubles, as a client reads the
/// request: Showdown's `targetTypeChoices`.
fn needs_target(kind: MoveTarget) -> bool {
    matches!(
        kind,
        MoveTarget::Normal
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
            | MoveTarget::AdjacentFoe
    )
}

/// Whether a move aimed this way can be aimed at a position, in a battle where every
/// position is next to every other: Showdown's `validTargetLoc`.
fn valid_target(kind: MoveTarget, user: Position, at: Position) -> bool {
    let is_self = user == at;
    let is_foe = user.side != at.side;
    match kind {
        MoveTarget::Normal | MoveTarget::Any => !is_self,
        MoveTarget::AdjacentAlly => !is_self && !is_foe,
        MoveTarget::AdjacentAllyOrSelf => !is_foe,
        MoveTarget::AdjacentFoe => is_foe,
        _ => false,
    }
}

/// Tries every slot at a decision, writing what went wrong to `problems`, and gives how
/// many choices it tried.
fn try_decision(name: &str, state: &BattleState, problems: &mut String) -> usize {
    let Some(decision) = Decision::of(state) else {
        return 0;
    };
    let mut tried = 0;
    let turn = state.turn();
    for side in SideId::ALL {
        for (index, &slot) in decision.slots().iter().enumerate() {
            if !decision.can_act(side, index) {
                continue;
            }
            let position = Position::new(side, slot);
            for (choice, expected) in decision.tries(side, index) {
                tried += 1;
                let went = try_choice(state, position, choice);
                let fine = matches!(
                    (&went, expected),
                    (Went::Taken, Expected::Taken | Expected::TakenOrShown)
                        | (Went::Shown, Expected::TakenOrShown | Expected::Refused)
                        | (Went::Invalid, Expected::Refused)
                );
                if !fine {
                    let _ = writeln!(
                        problems,
                        "{name}, turn {turn}, {position} {choice:?}: expected {expected:?}, \
                         but {went:?}"
                    );
                }
            }
        }
    }
    tried
}

/// How a choice went.
#[derive(Debug)]
enum Went {
    Taken,
    /// Refused as unavailable.
    Shown,
    /// Refused as invalid.
    Invalid,
    /// Refused for another slot, and why.
    Elsewhere(#[expect(dead_code, reason = "shown by `Debug` in the test's message")] String),
}

/// Tries one slot's choice, with the plain choice for every other slot. If another slot's
/// plain choice is refused as unavailable, it's tried again from what that showed.
fn try_choice(state: &BattleState, position: Position, choice: SlotChoice) -> Went {
    let mut state = state.clone();
    for _ in 0..4 {
        let decision = Decision::of(&state).expect("still the same decision");
        let side_choice = |side: SideId| {
            let slots = (0..decision.slots().len())
                .map(|index| {
                    if side == position.side && decision.slots()[index] == position.slot {
                        choice
                    } else {
                        decision.plain(side, index)
                    }
                })
                .collect();
            Some(SideChoice::Slots(slots))
        };
        let choices = Choices {
            p1: side_choice(SideId::P1),
            p2: side_choice(SideId::P2),
        };
        let (error, why) = match step(&state, &choices, Rolls::likeliest()) {
            Err(stopped) => match stopped.error {
                StepError::InvalidChoice(why) => (Went::Invalid, why),
                StepError::UnavailableChoice(refused) => {
                    if refused.why.starts_with(&format!("{position}:")) {
                        return Went::Shown;
                    }
                    state = refused.state;
                    continue;
                }
                _ => return Went::Taken,
            },
            Ok(_) => return Went::Taken,
        };
        return if why.starts_with(&format!("{position}:")) {
            error
        } else {
            Went::Elsewhere(why)
        };
    }
    Went::Elsewhere("other slots were refused again and again".to_owned())
}

/// Plays a battle as the parity check does, trying each decision it reaches. Gives what
/// went wrong, and how many choices it tried.
fn try_battle(files: &BattleFiles, name: &str) -> (String, usize) {
    let mut problems = String::new();
    let (scenario, recording) = match files.load(name) {
        Ok(loaded) => loaded,
        Err(why) => return (format!("{name}: {why}\n"), 0),
    };
    let mut states = Vec::new();
    check::check_seeing(&scenario, &recording, &mut |result| match result {
        Ok(output) => states.push(output.state.clone()),
        Err(stopped) => {
            if let StepError::UnavailableChoice(refused) = &stopped.error {
                states.push(refused.state.clone());
            }
        }
    });
    let tried = states
        .iter()
        .map(|state| try_decision(name, state, &mut problems))
        .sum();
    (problems, tried)
}

#[test]
fn every_offered_choice_is_taken_and_others_refused() {
    let files = BattleFiles::find().unwrap();
    let mut names: Vec<String> = files
        .scenarios()
        .unwrap()
        .iter()
        .map(|path| files.name(path))
        .collect();
    let random = files.random_files().unwrap();
    if random.is_none() {
        eprintln!("the random battles aren't recorded, so only the scenarios are played");
    }
    for path in random.unwrap_or_default() {
        let number = path.file_stem().unwrap_or_default().to_string_lossy();
        names.push(format!("random/{number}"));
    }
    let (problems, tried): (Vec<String>, Vec<usize>) =
        threads::each(&names, |name| try_battle(&files, name))
            .into_iter()
            .unzip();
    let problems = problems.concat();
    let tried: usize = tried.into_iter().sum();
    eprintln!("tried {tried} choices in {} battles", names.len());
    // The scenarios alone reach thousands of decisions, so a handful means the battles
    // weren't played.
    assert!(tried > 10_000, "only {tried} choices were tried");
    let count = problems.lines().count();
    let first: Vec<&str> = problems.lines().take(40).collect();
    assert!(
        problems.is_empty(),
        "{count} choices went wrong; the first:\n{}",
        first.join("\n")
    );
}
