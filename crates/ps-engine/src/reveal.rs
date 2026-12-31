//! What a refused choice shows its player, kept in the state until the next step.
//!
//! Showdown hides some things from the player of the last Pokémon on its side's field,
//! which they'd only find out by trying (`isLastActive` in Showdown's `sim/pokemon.ts`):
//! a move a foe's Imprison blocks looks usable, and the request only says the Pokémon
//! might have a move disabled or be locked into one (`options.rs` builds that). When the
//! player chooses something that turns out not to be possible, Showdown refuses it, edits
//! the request it sent rather than making a new one, and sends it again marked `update`.
//! What the edit showed stays shown for the rest of the decision, whatever is chosen
//! next.
//!
//! Requests here are worked out from the state each time, so the edits are kept in the
//! state as facts about the decision, in [`Revealed`]: which slots have had what was
//! hidden shown, and which moves the player has been told are disabled. The state passed
//! to a step never changes, so a refusal that shows something gives back a new state with
//! it, in [`StepError::UnavailableChoice`]; the player chooses again from that. A
//! refusal that shows nothing new is Showdown's `[Invalid choice]`, even for a move
//! that's disabled: Showdown names the kind by whether the request changed. A step
//! that's taken starts a new decision, so it forgets them (`step.rs`).
//!
//! Choosing a disabled move always changes the request the first time: Showdown marks
//! the move with an empty `disabledSource` (`chooseMove` in `sim/side.ts`), so a move
//! the request already showed as disabled is refused as unavailable once, then as
//! invalid. Being trapped is shown the same way: a trapped Pokémon that tries to switch
//! is refused as unavailable if its request didn't already say it's trapped, and from
//! then on it does.
//!
//! When every move in the request ends up disabled, `updateDisabledRequest` also takes
//! away `canMegaEvo`, but that can't happen: a move is only refused while the Pokémon has
//! another it can use, which the request still shows as usable, since with none Showdown
//! takes the choice as Struggle first (`parity/coverage-excluded.toml` leaves the block
//! out for that reason). In singles it doesn't show the moves hidden by `maybeDisabled`,
//! and the request goes on saying one might be disabled; only the move refused is shown
//! as disabled. Choosing a move while it's set means the choice can't be taken back
//! (`cantUndo`), which is left to the harness around the engine.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::state::MOST_ACTIVE_PER_SIDE;
use crate::step::Unavailable;
use crate::{BattleState, GameType, MoveId, Position, SideId, Slot, StepError, options};

/// What refused choices have shown one side's player in the current decision.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Revealed {
    /// The request has changed since it was first given.
    pub updated: bool,
    /// Each slot's, from the left.
    pub slots: [SlotRevealed; MOST_ACTIVE_PER_SIDE],
}

/// What refused choices have shown about one slot's Pokémon.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SlotRevealed {
    /// What was hidden because it's the last on its side's field has been shown: its
    /// hidden disabled moves, and that it isn't locked into a move. Showdown's
    /// `updateDisabledRequest`.
    pub shown: bool,
    /// Moves its player chose and was told are disabled.
    pub refused: Vec<MoveId>,
    /// Its player tried to switch it out and was told it's trapped.
    pub trapped: bool,
}

impl BattleState {
    /// What refused choices have shown about the Pokémon in a position.
    pub(crate) fn revealed(&self, position: Position) -> &SlotRevealed {
        &self.side(position.side).revealed.slots[slot_index(position.slot)]
    }
}

impl Battle<'_> {
    /// Forgets what refused choices showed, at the start of a new decision.
    pub(crate) fn forget_revealed(&mut self) {
        for side in SideId::ALL {
            self.write_revealed(side, Revealed::default());
        }
    }
}

const fn slot_index(slot: Slot) -> usize {
    match slot {
        Slot::A => 0,
        Slot::B => 1,
    }
}

/// Whether the Pokémon in a position is the last on its side's field: no slot to its
/// right has one that hasn't fainted. Showdown's `isLastActive`.
pub(crate) fn is_last_active(state: &BattleState, position: Position) -> bool {
    match position.slot {
        Slot::B => true,
        Slot::A => state
            .at(Position::new(position.side, Slot::B))
            .is_none_or(|id| state.pokemon(id).hp() == 0),
    }
}

/// Whether the request still hides things from the player of the Pokémon in a position.
pub(crate) fn hides(state: &BattleState, position: Position) -> bool {
    is_last_active(state, position) && !state.revealed(position).shown
}

/// Whether the request still hides the moves disabled out of sight of the player of the
/// Pokémon in a position, saying only that one might be. In singles, a refusal never
/// shows them: Showdown's `updateDisabledRequest` leaves `maybeDisabled` alone there.
pub(crate) fn hides_disabled(state: &BattleState, position: Position) -> bool {
    is_last_active(state, position)
        && (!state.revealed(position).shown || state.game_type() == GameType::Singles)
}

/// Refuses the choice of a disabled move. It's unavailable if the refusal shows the
/// player something, and the error holds the state with it shown; otherwise invalid.
pub(crate) fn refuse_disabled(
    state: &BattleState,
    position: Position,
    id: MoveId,
    why: String,
) -> StepError {
    let unseen = state
        .at(position)
        .map(|user| state.pokemon(user).unseen)
        .unwrap_or_default();
    let shows = hides(state, position) && (unseen.maybe_disabled || unseen.maybe_locked);
    let mut changed = false;
    let next = state.with_revealed(position.side, |revealed| {
        let slot = &mut revealed.slots[slot_index(position.slot)];
        if shows {
            slot.shown = true;
            changed = true;
        }
        if !slot.refused.contains(&id) {
            slot.refused.push(id);
            changed = true;
        }
        revealed.updated = true;
    });
    if !changed {
        return StepError::InvalidChoice(why);
    }
    StepError::UnavailableChoice(Box::new(Unavailable { why, state: next }))
}

/// Refuses a switch by a trapped Pokémon, as Showdown's `chooseSwitch`. It's unavailable
/// if the request didn't already say it's trapped, and the error holds the state with it
/// said; otherwise invalid.
pub(crate) fn refuse_trapped(state: &BattleState, position: Position, why: String) -> StepError {
    let id = state.at(position).expect("it's on the field");
    let shown = options::offered(state, position, id);
    if shown.trapped && !shown.maybe_trapped {
        return StepError::InvalidChoice(why);
    }
    let next = state.with_revealed(position.side, |revealed| {
        revealed.slots[slot_index(position.slot)].trapped = true;
        revealed.updated = true;
    });
    StepError::UnavailableChoice(Box::new(Unavailable { why, state: next }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AbilityId, ActiveOptions, BattleSpec, Choices, Gender, NatureId, Phase, PlayerSpec,
        PokemonId, PokemonSet, RegulationId, Request, Rolls, SideChoice, SideId, SlotChoice,
        SpeciesId, StatsTable, step,
    };

    /// A battle at its first turn, each side with two Snorlax that know Nasty Plot, Body
    /// Slam and Swords Dance.
    fn started() -> BattleState {
        let set = PokemonSet {
            nickname: None,
            species: SpeciesId::new("snorlax").unwrap(),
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
            moves: vec![
                MoveId::new("nastyplot").unwrap(),
                MoveId::new("bodyslam").unwrap(),
                MoveId::new("swordsdance").unwrap(),
            ],
        };
        let player = |name: &str| PlayerSpec {
            name: name.to_owned(),
            team: vec![set.clone(), set.clone(), set.clone()],
        };
        let state = BattleState::new(&BattleSpec {
            regulation: RegulationId::new("M-D").unwrap(),
            patch: None,
            game_type: crate::GameType::Doubles,
            players: [player("Red"), player("Blue")],
        })
        .unwrap();
        let preview = step(&state, &Choices::none(), Rolls::likeliest()).unwrap();
        let team = || Some(SideChoice::Team(vec![0, 1, 2]));
        let teams = Choices {
            p1: team(),
            p2: team(),
        };
        step(&preview.state, &teams, Rolls::likeliest())
            .unwrap()
            .state
    }

    /// Nasty Plot blocked out of sight for both of p1's Pokémon, as Imprison does.
    fn hidden_nasty_plot() -> BattleState {
        let mut state = started();
        for index in [0, 1] {
            let pokemon = state.pokemon_for_test(PokemonId {
                side: SideId::P1,
                index,
            });
            pokemon.unseen.maybe_disabled = true;
            pokemon.unseen.maybe_trapped = true;
            let slot = &mut pokemon.moves_mut()[0];
            slot.disabled = true;
            slot.hidden = true;
        }
        state
    }

    fn p1_request(state: &BattleState) -> (Vec<ActiveOptions>, bool) {
        let Phase::Awaiting(requests) = state.phase() else {
            panic!("expected a request");
        };
        let Request::Move {
            active, updated, ..
        } = requests.p1
        else {
            panic!("expected a move request");
        };
        (active, updated)
    }

    fn nasty_plot_from(slot: Slot) -> Choices {
        let nasty_plot = SlotChoice::Move {
            index: 0,
            target: None,
            mega: false,
        };
        let body_slam = SlotChoice::Move {
            index: 1,
            target: Some(Position::P2A),
            mega: false,
        };
        let slots = match slot {
            Slot::A => vec![nasty_plot, body_slam],
            Slot::B => vec![body_slam, nasty_plot],
        };
        Choices {
            p1: Some(SideChoice::Slots(slots)),
            p2: Some(SideChoice::Slots(vec![nasty_plot, nasty_plot])),
        }
    }

    #[test]
    fn only_the_last_pokemon_on_the_field_has_things_hidden() {
        let (active, updated) = p1_request(&hidden_nasty_plot());
        assert!(!updated);
        // p1a's ally is still there, so it's told the truth.
        assert!(active[0].moves[0].disabled);
        assert!(!active[0].maybe_disabled && !active[0].maybe_locked);
        assert!(!active[0].maybe_trapped);
        // p1b is the last, so Nasty Plot looks usable, and it's only told it might not be.
        assert!(!active[1].moves[0].disabled);
        assert!(active[1].maybe_disabled && active[1].maybe_locked);
        assert!(active[1].maybe_trapped);
    }

    #[test]
    fn once_its_partner_faints_the_first_is_the_last() {
        let mut state = hidden_nasty_plot();
        state
            .pokemon_for_test(PokemonId {
                side: SideId::P1,
                index: 1,
            })
            .set_hp(0);
        assert!(is_last_active(&state, Position::P1A));
        let (active, _) = p1_request(&state);
        assert!(!active[0].moves[0].disabled && active[0].maybe_disabled);
    }

    #[test]
    fn a_refusal_shows_what_was_hidden_until_the_next_step() {
        let state = hidden_nasty_plot();
        let StepError::UnavailableChoice(refused) =
            step(&state, &nasty_plot_from(Slot::B), Rolls::likeliest())
                .unwrap_err()
                .error
        else {
            panic!("expected it to be unavailable");
        };
        let (active, updated) = p1_request(&refused.state);
        assert!(updated);
        let nasty_plot = &active[1].moves[0];
        assert!(nasty_plot.disabled && nasty_plot.refused);
        assert!(!active[1].maybe_disabled && !active[1].maybe_locked);
        // Being trapped is shown another way.
        assert!(active[1].maybe_trapped);
        // p1a's request is as it was.
        assert_eq!(active[0], p1_request(&state).0[0]);

        // Trying again shows nothing new, so it's invalid.
        let again = step(
            &refused.state,
            &nasty_plot_from(Slot::B),
            Rolls::likeliest(),
        )
        .map_err(|stopped| stopped.error);
        assert!(matches!(again, Err(StepError::InvalidChoice(_))));

        // p1a's Nasty Plot was shown disabled, but choosing it still marks it, once.
        let StepError::UnavailableChoice(second) = step(
            &refused.state,
            &nasty_plot_from(Slot::A),
            Rolls::likeliest(),
        )
        .unwrap_err()
        .error
        else {
            panic!("expected it to be unavailable");
        };
        let (active, _) = p1_request(&second.state);
        assert!(active[0].moves[0].refused && active[1].moves[0].refused);

        // A step starts a new decision, which forgets what was shown.
        let swords_dance = SlotChoice::Move {
            index: 2,
            target: None,
            mega: false,
        };
        let choices = Choices {
            p1: Some(SideChoice::Slots(vec![swords_dance, swords_dance])),
            ..nasty_plot_from(Slot::A)
        };
        let next = step(&second.state, &choices, Rolls::likeliest()).unwrap();
        assert_eq!(next.state.side(SideId::P1).revealed, Revealed::default());
    }
}
