//! The state of a battle: a plain value that can be copied, compared and saved.
//!
//! It holds only facts. What the players are asked is worked out from them each time
//! (`ask.rs`), so the two can't disagree. Among them is what refused choices have shown
//! each player in the current decision (`reveal.rs`), which changes what they're asked.

use std::collections::BTreeMap;

use ps_data::Patch;
use serde::{Deserialize, Serialize};

use crate::reveal::Revealed;
use crate::spec::SpecError;
use crate::use_move::MoveAction;
use crate::{
    BattleSpec, ConditionId, EffectName, GameType, MoveId, PatchId, PlayerSpec, Pokemon, PokemonId,
    Position, RegulationId, Requests, RollId, SideId, Slot, ask,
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
    pub(crate) weather: Option<Lasting<ConditionId>>,
    pub(crate) terrain: Option<Lasting<MoveId>>,
    /// Effects on the whole field other than weather and terrain, such as Trick Room,
    /// named by the move that makes them, with the turns each has left.
    pub(crate) field: BTreeMap<MoveId, u8>,
    pub(crate) sides: [Side; 2],
    /// What names this turn's rolls so far, kept while the turn waits for replacements.
    pub(crate) counts: TurnCounts,
    /// The rest of the turn, kept while it waits for a Pokémon to replace one that left
    /// partway through it, as with U-turn (`self_switch.rs`).
    pub(crate) rest_of_turn: Option<RestOfTurn>,
}

/// What's left of a turn that stopped partway for a switch: Showdown's queue, which
/// isn't sorted again when the turn goes on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RestOfTurn {
    /// The moves still to come, each with the fraction of priority it was given when
    /// choices were made (`turn.rs`).
    pub moves: Vec<(MoveAction, i8)>,
    /// Where the Pokémon whose move made the switch is: the moment the switches are
    /// named after.
    pub after: Position,
    /// The move that switches its user out, which the line for the one coming in names.
    pub source: MoveId,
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

/// An effect on the field and how many turns it has left, counting this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lasting<T> {
    /// The effect.
    pub id: T,
    /// Turns left.
    pub turns: u8,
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
    /// something the engine needs. Teams that break the regulation's rules aren't
    /// an error.
    pub fn new(spec: &BattleSpec) -> Result<Self, SpecError> {
        let patch = find_patch(spec)?;
        let [p1, p2] = &spec.players;
        Ok(Self {
            regulation: spec.regulation,
            patch: patch.id,
            game_type: spec.game_type,
            progress: Progress::NotStarted,
            turn: 0,
            weather: None,
            terrain: None,
            field: BTreeMap::new(),
            sides: [
                Side::new(SideId::P1, p1, &patch)?,
                Side::new(SideId::P2, p2, &patch)?,
            ],
            counts: TurnCounts::default(),
            rest_of_turn: None,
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

    /// The weather, if any.
    #[must_use]
    pub const fn weather(&self) -> Option<Lasting<ConditionId>> {
        self.weather
    }

    /// The terrain, if any, named by the move that makes it.
    #[must_use]
    pub const fn terrain(&self) -> Option<Lasting<MoveId>> {
        self.terrain
    }

    /// Effects on the whole field other than weather and terrain, such as Trick Room,
    /// named by the move that makes them, with the turns each has left, counting this
    /// one.
    #[must_use]
    pub const fn field(&self) -> &BTreeMap<MoveId, u8> {
        &self.field
    }

    /// The position whose Pokémon used Revival Blessing, while its player is choosing
    /// whom to revive: Showdown's slot condition for it, which lasts until then.
    #[must_use]
    pub fn reviving(&self) -> Option<Position> {
        self.rest_of_turn
            .as_ref()
            .filter(|rest| rest.source == crate::self_switch::revival_blessing())
            .map(|rest| rest.after)
    }

    /// Whether an effect on the whole field is there, such as Trick Room.
    pub(crate) fn has_field(&self, id: &str) -> bool {
        self.field.keys().any(|key| key.as_str() == id)
    }

    /// One side of the battle.
    #[must_use]
    pub const fn side(&self, side: SideId) -> &Side {
        &self.sides[side.index()]
    }

    pub(crate) const fn side_mut(&mut self, side: SideId) -> &mut Side {
        &mut self.sides[side.index()]
    }

    /// One Pokémon.
    #[must_use]
    pub fn pokemon(&self, id: PokemonId) -> &Pokemon {
        &self.side(id.side).pokemon[usize::from(id.index)]
    }

    pub(crate) fn pokemon_mut(&mut self, id: PokemonId) -> &mut Pokemon {
        &mut self.side_mut(id.side).pokemon[usize::from(id.index)]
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
        Some(Position::new(id.side, slot))
    }

    /// Who is in a position, if anyone.
    #[must_use]
    pub fn at(&self, position: Position) -> Option<PokemonId> {
        if !self.started() {
            return None;
        }
        let place = self.slots().iter().position(|s| *s == position.slot)?;
        let index = *self.side(position.side).lineup.get(place)?;
        Some(PokemonId {
            side: position.side,
            index,
        })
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
        Some(asked) => {
            let id = newest(&|id| id <= asked).ok_or(SpecError::PatchTooOld(asked))?;
            if !played.contains(id) {
                return Err(not_played(id));
            }
            id
        }
        None => newest(&|id| played.contains(id)).expect("every regulation is played in a patch"),
    };
    Ok(ps_data::patch(id).expect("the id comes from the list of patches"))
}

/// One side of a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    name: String,
    pokemon: Vec<Pokemon>,
    pub(crate) lineup: Vec<u8>,
    /// Effects on the side, such as Tailwind, named by the move that makes them, with
    /// the turns each has left.
    pub(crate) conditions: BTreeMap<MoveId, u8>,
    /// What refused choices have shown its player in the current decision.
    pub(crate) revealed: Revealed,
}

impl Side {
    fn new(side: SideId, player: &PlayerSpec, patch: &Patch) -> Result<Self, SpecError> {
        let count = player.team.len();
        if !(1..=6).contains(&count) {
            return Err(SpecError::TeamSize {
                player: side.index() + 1,
                size: count,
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
            conditions: BTreeMap::new(),
            revealed: Revealed::default(),
        })
    }

    /// Effects on the side, such as Tailwind, named by the move that makes them, with
    /// the turns each has left, counting this one.
    #[must_use]
    pub const fn conditions(&self) -> &BTreeMap<MoveId, u8> {
        &self.conditions
    }

    /// Whether an effect is on the side, such as Tailwind.
    pub(crate) fn has_condition(&self, id: &str) -> bool {
        self.conditions.keys().any(|key| key.as_str() == id)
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
