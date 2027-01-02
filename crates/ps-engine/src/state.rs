//! The state of a battle: a plain value that can be copied, compared and saved.
//!
//! It holds only facts. What the players are asked is worked out from them each time
//! (`ask.rs`, `options.rs`), so the two can't disagree. Among them is what refused
//! choices have shown each player in the current decision (`reveal.rs`), which changes
//! what they're asked.
//!
//! Conditions on the field, a side or a slot are kept as `conditions.rs` describes. The
//! battle also keeps the next number for an effect's state (`StartOrder`), which only
//! goes up.
//!
//! Only the writes in `state/writes/` can change a Pokémon or a side: the ways to reach
//! one mutably are private to this module, and the writes are its children. Each records
//! itself in the step's trace as a `Change`, and [`BattleState::apply`] makes one again.
//! Conditions are changed in `conditions/lifecycle.rs`, which reaches a holder's list of
//! them here and records its own changes; nothing else can change that list.

mod writes;

use ps_data::Patch;
use serde::{Deserialize, Serialize};

use crate::conditions::{
    Conditions, Field, SideCondition, SlotCondition, StartOrder, Volatile, Writer,
};
use crate::regulation_mod;
use crate::reveal::Revealed;
use crate::send_out::SwitchAction;
use crate::spec::SpecError;
use crate::use_move::MoveAction;
use crate::{
    BattleSpec, EffectName, GameType, MoveId, PatchId, PlayerSpec, Pokemon, PokemonId, Position,
    RegulationId, Requests, RollId, SideId, Slot, ask,
};

/// The most Pokémon a side has on the field at once: two, in doubles.
pub(crate) const MOST_ACTIVE_PER_SIDE: usize = 2;

/// A battle at a point where it's waiting for something, or over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleState {
    regulation: RegulationId,
    patch: PatchId,
    /// Left out of states saved before singles, which were all doubles.
    #[serde(default)]
    game_type: GameType,
    pub(crate) progress: Progress,
    pub(crate) turn: u16,
    pub(crate) field: Field,
    sides: [Side; 2],
    /// The number the next effect's state to be numbered gets: Showdown's
    /// `battle.effectOrder`.
    start_order: u32,
    /// What names this turn's rolls so far, kept while the turn waits for replacements.
    pub(crate) counts: TurnCounts,
    /// The rest of the turn, kept while it waits for a Pokémon to replace one that left
    /// partway through it, as with U-turn (`self_switch.rs`) or Emergency Exit
    /// (`emergency_exit.rs`).
    pub(crate) rest_of_turn: Option<RestOfTurn>,
    /// The move used last in the battle, by anyone, which Copycat uses: Showdown's
    /// `battle.lastMove` (`last_move.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_move: Option<MoveId>,
    /// A Pokémon in a slot but off the field: one Revival Blessing brought back where it
    /// fainted, before it could switch back in. Either the battle is over, won at the
    /// end of the turn, during the switches it waits for, or during the moves it waits
    /// through after a foe's pass, or a switch request is
    /// waiting, asked for by the effects of a foe that came in just before the revival,
    /// as Emergency Exit after hazards, or asking a foe who passed on Revival Blessing
    /// again whom to revive. Showdown leaves it in its place, but not active
    /// (`revival.rs`), and it switches back in once that request's switches and their
    /// effects are over (`replacements.rs`), or once the foe revives someone or the
    /// turn ends (`both_revivals.rs`). The foe may be asked again after each move left
    /// that it waits through, so it may wait through several such requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) off_field_in_slot: Option<PokemonId>,
}

/// What's left of a turn that stopped partway for a switch: Showdown's queue, which
/// isn't sorted again when the turn goes on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RestOfTurn {
    /// The actions still to come.
    pub queue: TurnQueue,
    /// Whether the turn's actions and its end are over, as when Emergency Exit acts at
    /// the end of the turn: the next turn starts once the replacements are in.
    pub turn_ended: bool,
    /// Where the Pokémon whose action it was is: the moment a switch partway through
    /// the turn is named after.
    pub after: Position,
    /// Why the Pokémon at `after` leaves, or, if it doesn't, that others leave after
    /// its action.
    pub cause: SwitchCause,
    /// The Pokémon an earlier request in this switch brought in, whose effects haven't
    /// run yet: the request was asked again for slots a side passed for while a Pokémon
    /// with HP left another (`switch_request.rs`), and their effects run with those of
    /// the Pokémon brought in next, after them, as Showdown's `runSwitch` gathers them.
    /// Or their effects waited behind a move moved up, and a player who passed on
    /// Revival Blessing is asked again after it (`waiting_switch_in.rs`): they run after
    /// the answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entering: Vec<PokemonId>,
    /// The position of a Pokémon whose player passed on reviving anyone with Revival
    /// Blessing, and is asked again whom to revive in this request, together with the
    /// switches the rest of it asks for, as after a foe's U-turn (`switch_request.rs`).
    /// When it's asked alone, `cause` names Revival Blessing instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviving: Option<Position>,
    /// The position of a second Pokémon whose player passed on reviving anyone, on the
    /// other side from `reviving`'s, when both players passed in one request and are
    /// asked again together after the action of the Pokémon at `after`
    /// (`both_revivals.rs`). When the foe's own Revival Blessing makes the request
    /// instead, its user is at `after`, and this is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviving_too: Option<Position>,
    /// Switches chosen in an earlier request of this switch that are still to come,
    /// already in order, each with the move that switched out the Pokémon leaving, if
    /// any. Their effects run with those of the Pokémon in `entering`. They wait while a
    /// player who passed on Revival Blessing again is asked again whom to revive after
    /// the first switch of that request, as Showdown checks for a switch request after
    /// each `instaswitch` action (`revival.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switching: Vec<(SwitchAction, Option<MoveId>)>,
    /// A revival chosen in an earlier request of this switch, still to come: the
    /// position of the Revival Blessing user, and the Pokémon it revives. Its side's foe
    /// passed for a slot while a Pokémon with HP left another, and is asked again for it
    /// first, as Showdown's `runAction` finds that Pokémon still marked after the
    /// switches, with the revival still in its queue (`replacements.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revived: Option<(Position, PokemonId)>,
    /// The positions of the other Pokémon leaving by a move they used, not the one at
    /// `after`, each with that move: one that bounced Parting Shot back with Magic
    /// Bounce, as the move's user leaves by it during its foe's action. Showdown names
    /// the move on the line of whoever replaces any Pokémon whose `switchFlag` is a move
    /// (`switch_request.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others_by_move: Vec<(Position, MoveId)>,
}

/// The actions of a turn still to come, in the order they'll go.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TurnQueue {
    /// The switches, already in order (`turn.rs`).
    pub switches: Vec<SwitchAction>,
    /// The Pokémon that Mega Evolve, already in order (`mega.rs`).
    pub megas: Vec<PokemonId>,
    /// The users of moves with a charge hook, already in order (`priority_charge.rs`).
    /// Each has its move among `moves`, where the hook is looked up again.
    pub charges: Vec<PokemonId>,
    /// The moves, each with the fraction of priority it was given when choices were
    /// made (`turn.rs`).
    pub moves: Vec<(MoveAction, i8)>,
    /// The holders of White Herb checks queued after a move before 2026.6.17, still to
    /// run ahead of everything else here (`event_actions.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub white_herb_checks: Vec<PokemonId>,
}

/// Why a Pokémon leaves partway through a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SwitchCause {
    /// Its move switches it out, as U-turn does (`self_switch.rs`); the line for the one
    /// coming in names the move.
    Move(MoveId),
    /// Something marked it during the action of the Pokémon at `after`, other than that
    /// Pokémon's own move, as an Eject Button marks its holder
    /// (`effects/items/ejectbutton.rs`), or nothing marked it to leave by a move, while
    /// others leave. The line for the one replacing it names no move.
    Action,
    /// Something marked it, or others, at the end of a switch-in action, as Emergency
    /// Exit does (`emergency_exit.rs`), with fainted Pokémon to be replaced too if
    /// nothing is left of the turn (`switch_request.rs`).
    ExitOnSwitchIn,
    /// Something marked it, or others, at the end of the turn, as Emergency Exit does,
    /// with fainted Pokémon to be replaced too.
    ExitAtEnd,
}

impl SwitchCause {
    /// The move that switched its user out, if a move did.
    pub(crate) const fn the_move(self) -> Option<MoveId> {
        match self {
            Self::Move(id) => Some(id),
            Self::Action | Self::ExitOnSwitchIn | Self::ExitAtEnd => None,
        }
    }
}

/// The counts that name a turn's rolls (`battle.rs`), kept in the state when a step ends
/// before the turn does, so that the next step names its rolls as Showdown's harness
/// does: `t1:switch-in#3:effect-order` after two earlier switch-ins that turn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TurnCounts {
    /// How many times each moment has come up for each question, by the name of its
    /// first roll.
    pub moments: Vec<(RollId, u8)>,
    /// How many times each position has used each move, or effect that rolls.
    pub uses: Vec<(Position, EffectName, u8)>,
}

/// How far the battle has got: what the players are being asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Progress {
    NotStarted,
    /// Each side chooses which Pokémon to bring, and its leads.
    TeamPreview,
    /// Each side chooses what its Pokémon on the field do this turn.
    Move,
    /// Sides replace Pokémon that fainted. For each side, then each of its slots, whether
    /// the Pokémon there has to be replaced: Showdown's `switchFlag`.
    Switch([[bool; 2]; 2]),
    /// The battle is over.
    Ended(BattleResult),
}

/// What a battle is waiting for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing has happened yet. The first step starts the battle and takes no
    /// choices.
    NotStarted,
    /// The players have to choose something.
    Awaiting(Requests),
    /// It's over.
    Ended(BattleResult),
}

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleResult {
    /// One side won.
    Win(SideId),
    /// Nobody won.
    Tie,
}

impl BattleState {
    /// Sets up a battle without starting it. Nothing random happens here.
    ///
    /// # Errors
    ///
    /// If the spec asks for something the patch doesn't have, or leaves out
    /// something the engine needs, such as a team too small to fill its places on the
    /// field. Teams that break the regulation's rules aren't an error.
    pub fn new(spec: &BattleSpec) -> Result<Self, SpecError> {
        let patch = find_patch(spec)?;
        let [p1, p2] = &spec.players;
        Ok(Self {
            regulation: spec.regulation,
            patch: patch.id,
            game_type: spec.game_type,
            progress: Progress::NotStarted,
            turn: 0,
            field: Field::default(),
            sides: [
                Side::new(SideId::P1, p1, &patch, spec.game_type)?,
                Side::new(SideId::P2, p2, &patch, spec.game_type)?,
            ],
            start_order: 0,
            counts: TurnCounts::default(),
            rest_of_turn: None,
            last_move: None,
            off_field_in_slot: None,
        })
    }

    /// What the battle is waiting for.
    #[must_use]
    pub fn phase(&self) -> Phase {
        match self.progress {
            Progress::NotStarted => Phase::NotStarted,
            Progress::TeamPreview | Progress::Move | Progress::Switch(_) => {
                Phase::Awaiting(ask::requests(self))
            }
            Progress::Ended(result) => Phase::Ended(result),
        }
    }

    /// The regulation it's played under.
    #[must_use]
    pub const fn regulation(&self) -> RegulationId {
        self.regulation
    }

    /// Singles or doubles.
    #[must_use]
    pub const fn game_type(&self) -> GameType {
        self.game_type
    }

    /// How many Pokémon each side has on the field at once.
    pub(crate) const fn active_per_side(&self) -> usize {
        self.game_type.active_per_side()
    }

    /// The slots each side has on the field: just the first in singles.
    pub(crate) fn slots(&self) -> &'static [Slot] {
        &[Slot::A, Slot::B][..self.game_type.active_per_side()]
    }

    /// The game patch it's played in.
    #[must_use]
    pub const fn patch(&self) -> PatchId {
        self.patch
    }

    /// The turn. It's 0 until the first Pokémon are on the field and players choose
    /// their first moves.
    #[must_use]
    pub const fn turn(&self) -> u16 {
        self.turn
    }

    /// The conditions on the whole field: the weather, the terrain and others such as
    /// Trick Room.
    #[must_use]
    pub const fn field(&self) -> &Field {
        &self.field
    }

    /// Hands out the next number for an effect's state, as Showdown's `initEffectState`
    /// does, if Showdown numbers it; otherwise it's [`StartOrder::NONE`] and the count
    /// doesn't move. Showdown numbers a state that has an id and something it's on, if
    /// that's a side, or a Pokémon on the field.
    const fn take_start_order(&mut self, numbered: bool) -> StartOrder {
        if !numbered {
            return StartOrder::NONE;
        }
        let order = StartOrder::new(self.start_order);
        self.start_order += 1;
        order
    }

    /// The position whose Pokémon used Revival Blessing, while its player is choosing
    /// whom to revive, alone or together with switches the other side is asked for:
    /// Showdown's slot condition for it, which lasts until then. When both sides are
    /// asked, one of the two (`both_revivals.rs`).
    #[must_use]
    pub fn reviving(&self) -> Option<Position> {
        let rest = self.rest_of_turn.as_ref()?;
        if rest.cause == SwitchCause::Move(crate::self_switch::revival_blessing()) {
            return Some(rest.after);
        }
        rest.reviving
    }

    /// One side of the battle.
    #[must_use]
    pub const fn side(&self, side: SideId) -> &Side {
        &self.sides[side.index()]
    }

    const fn side_mut(&mut self, side: SideId) -> &mut Side {
        &mut self.sides[side.index()]
    }

    /// One Pokémon.
    #[must_use]
    pub fn pokemon(&self, id: PokemonId) -> &Pokemon {
        &self.side(id.side).pokemon[usize::from(id.index)]
    }

    fn pokemon_mut(&mut self, id: PokemonId) -> &mut Pokemon {
        &mut self.side_mut(id.side).pokemon[usize::from(id.index)]
    }

    /// A Pokémon to change in a test, for setting up a state no battle reaches.
    #[cfg(test)]
    pub(crate) fn pokemon_for_test(&mut self, id: PokemonId) -> &mut Pokemon {
        self.pokemon_mut(id)
    }

    /// A Pokémon's conditions, to change. Only `conditions/` can make the [`Writer`] it
    /// takes, so the compiler holds that only its operations change them.
    pub(crate) fn volatiles_mut(
        &mut self,
        id: PokemonId,
        key: Writer,
    ) -> &mut Conditions<Volatile> {
        self.pokemon_mut(id).volatiles_mut(key)
    }

    /// Takes away what lasts only while a Pokémon is on the field (`Pokemon::leave_field`),
    /// its conditions among them, so only `conditions/` can.
    pub(crate) fn left_field(&mut self, id: PokemonId, key: Writer) {
        self.pokemon_mut(id).leave_field(key);
    }

    /// A side's conditions, to change: only `conditions/` can, as for
    /// [`volatiles_mut`](Self::volatiles_mut).
    pub(crate) const fn side_conditions_mut(
        &mut self,
        side: SideId,
        _: Writer,
    ) -> &mut Conditions<SideCondition> {
        &mut self.side_mut(side).conditions
    }

    /// A slot's conditions, to change: only `conditions/` can, as for
    /// [`volatiles_mut`](Self::volatiles_mut).
    pub(crate) fn slot_conditions_mut(
        &mut self,
        position: Position,
        _: Writer,
    ) -> &mut Conditions<SlotCondition> {
        &mut self.side_mut(position.side).slots[position.slot.index()]
    }

    /// A copy of the state with what refused choices showed a side's player changed, for
    /// a refused choice: it isn't a step, so it has no trace.
    pub(crate) fn with_revealed(&self, side: SideId, change: impl FnOnce(&mut Revealed)) -> Self {
        let mut next = self.clone();
        change(&mut next.side_mut(side).revealed);
        next
    }

    /// Whether the Pokémon are on the field yet.
    pub(crate) const fn started(&self) -> bool {
        matches!(
            self.progress,
            Progress::Move | Progress::Switch(_) | Progress::Ended(_)
        )
    }

    /// Whether the battle is over.
    pub(crate) const fn ended(&self) -> bool {
        matches!(self.progress, Progress::Ended(_))
    }

    /// Where a Pokémon is, or `None` if it isn't on the field.
    #[must_use]
    pub fn position(&self, id: PokemonId) -> Option<Position> {
        if !self.started() {
            return None;
        }
        let place = self
            .side(id.side)
            .lineup
            .iter()
            .position(|i| *i == id.index)?;
        let slot = *self.slots().get(place)?;
        (self.off_field_in_slot != Some(id)).then(|| Position::new(id.side, slot))
    }

    /// Who is on the field in a position, if anyone.
    #[must_use]
    pub fn at(&self, position: Position) -> Option<PokemonId> {
        if !self.started() {
            return None;
        }
        let place = self.slots().iter().position(|s| *s == position.slot)?;
        let index = *self.side(position.side).lineup.get(place)?;
        let id = PokemonId {
            side: position.side,
            index,
        };
        (self.off_field_in_slot != Some(id)).then_some(id)
    }

    /// Everyone on the field, player 1's first, each side's from its left.
    #[must_use]
    pub fn active(&self) -> Vec<(Position, PokemonId)> {
        SideId::ALL
            .into_iter()
            .flat_map(|side| {
                self.slots()
                    .iter()
                    .map(move |slot| Position::new(side, *slot))
            })
            .filter_map(|position| self.at(position).map(|id| (position, id)))
            .collect()
    }
}

/// The patch a battle is played in, by the id of the patch itself rather than any
/// later date the spec gave.
fn find_patch(spec: &BattleSpec) -> Result<Patch, SpecError> {
    let data = ps_data::data();
    let played = &data.regulations[spec.regulation.as_str()].patches;
    let not_played = |patch| SpecError::NotPlayed {
        regulation: spec.regulation,
        patch,
    };
    let newest = |accept: &dyn Fn(PatchId) -> bool| {
        data.patches
            .iter()
            .rev()
            .map(|p| p.id)
            .find(|id| accept(*id))
    };
    let id = match spec.patch {
        Some(asked) => newest(&|id| id <= asked).ok_or(SpecError::PatchTooOld(asked))?,
        None => newest(&|id| played.contains(id)).expect("every regulation is played in a patch"),
    };
    // Checked for the default patch too: ps-data's patches for a regulation end where
    // Showdown moves it to its own mod today, and this keeps a default from running the
    // wrong code if a later range doesn't.
    regulation_mod::check(spec.regulation, id)?;
    if !played.contains(id) {
        return Err(not_played(id));
    }
    Ok(ps_data::patch(id).expect("the id comes from the list of patches"))
}

/// One side of a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    name: String,
    pokemon: Vec<Pokemon>,
    pub(crate) lineup: Vec<u8>,
    conditions: Conditions<SideCondition>,
    /// The conditions on each of its slots on the field, from the left.
    slots: Vec<Conditions<SlotCondition>>,
    /// What refused choices have shown its player in the current decision.
    pub(crate) revealed: Revealed,
    /// How many times its Pokémon have fainted, up to 100: Showdown's `totalFainted`.
    #[serde(default)]
    pub(crate) total_fainted: u8,
}

impl Side {
    fn new(
        side: SideId,
        player: &PlayerSpec,
        patch: &Patch,
        game_type: GameType,
    ) -> Result<Self, SpecError> {
        let count = player.team.len();
        let min = game_type.active_per_side();
        if !(min..=6).contains(&count) {
            return Err(SpecError::TeamSize {
                player: side.index() + 1,
                size: count,
                min,
            });
        }
        let pokemon = (0..)
            .zip(&player.team)
            .map(|(index, set)| {
                Pokemon::new(set, patch).map_err(|problem| SpecError::Pokemon {
                    id: PokemonId { side, index },
                    problem,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            name: player.name.clone(),
            lineup: (0..).take(count).collect(),
            pokemon,
            conditions: Conditions::default(),
            slots: vec![Conditions::default(); game_type.active_per_side()],
            revealed: Revealed::default(),
            total_fainted: 0,
        })
    }

    /// The conditions on the side, such as Tailwind, in the order they started.
    #[must_use]
    pub const fn conditions(&self) -> &Conditions<SideCondition> {
        &self.conditions
    }

    /// The conditions on one of its slots, such as Revival Blessing's mark, in the order
    /// they started. A slot it doesn't have, such as the second in singles, has none.
    #[must_use]
    pub fn slot_conditions(&self, slot: Slot) -> &Conditions<SlotCondition> {
        static NONE: Conditions<SlotCondition> = Conditions::new();
        self.slots.get(slot.index()).unwrap_or(&NONE)
    }

    /// How many times its Pokémon have fainted in the battle, as Supreme Overlord counts
    /// them: Showdown's `totalFainted`, which stops at 100. A Pokémon brought back by
    /// Revival Blessing doesn't lower it, and counts again if it faints again.
    #[must_use]
    pub const fn total_fainted(&self) -> u8 {
        self.total_fainted
    }

    /// Counts one more of its Pokémon fainting, up to Showdown's cap of 100.
    pub(crate) fn count_fainted(&mut self) {
        self.total_fainted = self.total_fainted.saturating_add(1).min(100);
    }

    /// The player's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The side's Pokémon, in the order of the team it entered with.
    #[must_use]
    pub fn pokemon(&self) -> &[Pokemon] {
        &self.pokemon
    }

    /// The Pokémon it brought, by their place in the team, in Showdown's order for
    /// them: those on the field first, from the left. Before teams are chosen, it's
    /// the whole team in order. Choices to switch refer to this order.
    #[must_use]
    pub fn lineup(&self) -> &[u8] {
        &self.lineup
    }
}
