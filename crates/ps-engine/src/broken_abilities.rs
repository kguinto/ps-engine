//! Abilities a move ignores: Mold Breaker's, Teravolt's and Turboblaze's effect on the
//! move their holder uses, as Showdown's `move.ignoreAbility` and `suppressingAbility`.
//!
//! While such a move is being used, every other Pokémon's ability that Showdown marks
//! `breakable` does nothing: Sturdy, Levitate, Clear Body, Lightning Rod and the rest.
//! Its user's own ability still acts, and so does an ability that isn't breakable, such
//! as Rough Skin. Showdown sets the move as active when it's used and clears it at the
//! end of the move's action, after Pokémon it forced out have been dragged out, so a
//! Pokémon dragged in by it comes in under it too. Only while its user is active
//! (`Battle::is_active`): on the field, and not fainted.
//! A Pokémon that comes in for U-turn's user doesn't: Showdown asks for that switch
//! after clearing the move.
//!
//! An ability suppressed by Gastro Acid does nothing either, whoever's move it is
//! (`suppressed_abilities.rs`), and [`Battle::ability_ignored`] covers both.
//!
//! The engine keeps the move as [`ActiveMove`] on the battle, set in `use_move.rs` just
//! before the move is aimed and cleared in `turn.rs` after the drag. Effects that come
//! through `effects::of` are left out there, and the checks of a breakable ability made
//! in place, such as Levitate's, ask [`Battle::has_ability`]. Mycelium Might would do
//! the same for status moves; nothing else in Champions sets `ignoreAbility`.

use ps_data::{AbilityFlag, MoveCategory};

use crate::battle::Battle;
use crate::moves::struggle;
use crate::{AbilityId, MoveId, PokemonId, TypeName};

/// The move being used, as far as ignoring abilities goes: Showdown's `activeMove` and
/// `activePokemon`. It also carries the marks effects leave on the move that last for
/// its whole use and that effects other than the move's own read: Fairy Aura's,
/// Infiltrator's and Sheer Force's.
#[derive(Clone, Copy, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a separate mark Showdown keeps on the active move"
)]
pub(crate) struct ActiveMove {
    /// Who uses it.
    pub user: PokemonId,
    /// Which move it is: Showdown's `activeMove.id`, which Sticky Hold asks to tell
    /// Knock Off (`effects/abilities/stickyhold.rs`).
    pub id: MoveId,
    /// Whether it ignores others' breakable abilities: Showdown's `ignoreAbility`.
    pub ignores_abilities: bool,
    /// The Fairy Aura holder that boosts it, once one has: Showdown's `auraBooster`
    /// (`effects/abilities/fairyaura.rs`).
    pub aura_booster: Option<PokemonId>,
    /// Whether it gets past the target's substitute, and its side's screens and
    /// Safeguard: Showdown's `infiltrates`, which Infiltrator's `onModifyMove` sets
    /// (`effects/abilities/infiltrator.rs`).
    pub infiltrates: bool,
    /// Its category as it's used: its data's, unless Shell Side Arm's `onModifyMove`
    /// changes it, which the move's hints say (`moves/shellsidearm.rs`). The hits' damage
    /// reads the same choice from the move itself (`Usable::category`).
    pub category: MoveCategory,
    /// Whether it hits more than once: Showdown's `multihit`, by its data or as Parental
    /// Bond makes it, which Berserk asks as its holder takes damage
    /// (`effects/abilities/berserk.rs`). Set once its hits are about to start
    /// (`attack.rs`).
    pub multihit: bool,
    /// Whether Steel Beam's cost is still owed: Showdown's `mindBlownRecoil`, from its
    /// data, which the Showdown each patch before 2026.6.17 is checked against clears
    /// once the cost is taken, or once `TryMove` stops the move (`moves/steelbeam.rs`).
    pub recoil_owed: bool,
    /// Whether it has side effects its data doesn't list, as Fling has from the item it
    /// throws, which Showdown pushes onto the move's `secondaries` (`moves/fling.rs`).
    /// Status guards that speak up only for a move with none ask it
    /// (`set_status::plain_move`).
    pub secondaries_added: bool,
    /// Whether Sheer Force took its side effects away as it was used: Showdown's
    /// `hasSheerForce`, which Sheer Force's `onModifyMove` sets, so it holds for the rest
    /// of the move even if its user's ability changes partway through
    /// (`effects/abilities/sheerforce.rs`).
    pub sheer_force: bool,
    /// Its type as it's used: its data's, or `None` for Struggle, until the `ModifyType`
    /// event changes it, as Liquid Voice makes a sound move Water (`modify_move.rs` copies
    /// [`Usable::kind`] here). A move whose own code asks the `TryHit` event of each
    /// Pokémon on the field rebuilds the move with it, as Perish Song does
    /// ([`moves::in_use`]).
    ///
    /// [`Usable::kind`]: crate::moves::Usable::kind
    /// [`moves::in_use`]: crate::moves::in_use
    pub kind: Option<TypeName>,
}

/// The abilities whose holder's moves ignore others' breakable abilities.
const BREAKERS: [&str; 3] = ["moldbreaker", "teravolt", "turboblaze"];

impl Battle<'_> {
    /// Starts `id` being used by `user`, which ignores others' breakable abilities if
    /// its user has Mold Breaker, Teravolt or Turboblaze, and it isn't suppressed, as by
    /// Gastro Acid: Showdown marks the move in the ability's `onModifyMove`.
    pub(crate) fn start_active_move(&mut self, user: PokemonId, id: MoveId) {
        self.hit_targets = None;
        let ability = self.state.pokemon(user).ability().as_str();
        let ignores_abilities = BREAKERS.contains(&ability) && !self.ability_suppressed(user);
        self.protect_bypassed.clear();
        self.active_move = Some(ActiveMove {
            user,
            id,
            ignores_abilities,
            aura_booster: None,
            infiltrates: false,
            category: self.patch.moves[id.as_str()].category,
            multihit: false,
            recoil_owed: self.patch.moves[id.as_str()].mind_blown_recoil == Some(true),
            secondaries_added: false,
            sheer_force: false,
            kind: self.data_kind(id),
        });
    }

    /// Starts move `id` landing for `user` without being used, as Future Sight's hit:
    /// Showdown sets it active, but its user's Mold Breaker never marks it, as that
    /// happens only as a move is used. Whether it `infiltrates` is decided by the move
    /// landing, as Future Sight's is by its user's Infiltrator.
    pub(crate) fn start_landing_move(&mut self, user: PokemonId, id: MoveId, infiltrates: bool) {
        self.protect_bypassed.clear();
        self.active_move = Some(ActiveMove {
            user,
            id,
            ignores_abilities: false,
            aura_booster: None,
            infiltrates,
            category: self.patch.moves[id.as_str()].category,
            multihit: false,
            recoil_owed: false,
            secondaries_added: false,
            sheer_force: false,
            kind: self.data_kind(id),
        });
    }

    /// A move's type by its data, as it starts being used: none for Struggle, as
    /// [`Usable::kind`](crate::moves::Usable::kind) starts.
    fn data_kind(&self, id: MoveId) -> Option<TypeName> {
        (!struggle::is(id)).then_some(self.patch.moves[id.as_str()].r#type)
    }

    /// Whether the move being used, if there is one, gets past substitutes and screens:
    /// Showdown's `move.infiltrates`. Safeguard asks only what the move itself starts
    /// (`moves/safeguard.rs`).
    pub(crate) fn move_infiltrates(&self) -> bool {
        self.active_move.is_some_and(|active| active.infiltrates)
    }

    /// Ends the move being used, as Showdown's `clearActiveMove`.
    pub(crate) fn clear_active_move(&mut self) {
        self.active_move = None;
        self.protect_bypassed.clear();
    }

    /// Whether a move being used now ignores this Pokémon's ability, whatever it is:
    /// Showdown's `suppressingAbility`, which Fairy Aura asks directly.
    pub(crate) fn suppressing_ability(&self, holder: PokemonId) -> bool {
        self.active_move.is_some_and(|active| {
            active.ignores_abilities && active.user != holder && self.is_active(active.user)
        })
    }

    /// Whether this Pokémon's ability does nothing now: it isn't active
    /// ([`Battle::is_active`]), as a Future Sight user that has switched out or fainted
    /// isn't when the attack lands, or one revived in its slot (`revival.rs`), it's
    /// suppressed, as by Gastro Acid (`suppressed_abilities.rs`), or it's breakable and
    /// a move being used ignores it. Showdown's `ignoringAbility` is true for a Pokémon
    /// that isn't active, as `ignoringItem` is ([`Battle::ignoring_item`]).
    pub(crate) fn ability_ignored(&self, holder: PokemonId) -> bool {
        self.ability_handler_ignored(holder, self.state.pokemon(holder).ability())
    }

    /// Whether a handler of `ability` that this Pokémon held when its event's handlers
    /// were found is passed over now, as Showdown's `runEvent` decides: as
    /// [`Battle::ability_ignored`], but a move ignores it for the handler's ability being
    /// breakable (`effect.flags['breakable']`), not for the ability the Pokémon has now.
    /// What suppresses it otherwise is asked of the ability it has now, as Showdown's
    /// `ignoringAbility` reads `getAbility()`.
    pub(crate) fn ability_handler_ignored(&self, holder: PokemonId, ability: AbilityId) -> bool {
        !self.is_active(holder)
            || self.ability_suppressed(holder)
            || (self.suppressing_ability(holder)
                && self.ability_has(ability, AbilityFlag::Breakable))
    }

    /// Whether a Pokémon has an ability and it acts now: for checks of a breakable ability
    /// made in place rather than through its hooks, which a move's Mold Breaker stops as
    /// it stops the ability's hooks. `id` is the ability's id, compared as text, so nothing
    /// is looked up on each call. Showdown's own `hasAbility` ignores Mold Breaker
    /// ([`Battle::ability_works`]).
    pub(crate) fn has_ability(&self, holder: PokemonId, id: &str) -> bool {
        self.state.pokemon(holder).ability().as_str() == id && !self.ability_ignored(holder)
    }
}
