//! A Pokémon turning into a copy of another: Showdown's `transformInto`, which the move
//! Transform (`moves/transform.rs`) and the ability Imposter
//! (`effects/abilities/imposter.rs`) call.
//!
//! It fails, saying nothing itself, if the target has fainted, has a substitute or has
//! transformed, if the user has transformed, or if either is disguised by Illusion
//! (`illusion.rs`). Showdown also checks Eternamax and Terastallization, which aren't in
//! Champions.
//!
//! Otherwise the user copies, in Showdown's order:
//!
//! - the target's species and types, with any type an effect set or added, as a forme
//!   that lasts while it's on the field (`state/writes/transform.rs`). Its weight is its
//!   species', as the target's is. With Roost's condition the target's Flying type still
//!   counts, as Showdown copies the types from before Roost took it away. Its foes don't
//!   know its types unless the target is its ally and its types were known, as Showdown's
//!   `knownType`;
//! - the target's stats other than HP, as its stats in battle, so its player's request
//!   still shows its own; and how many times the target has been attacked;
//! - the target's moves, each with 5 PP, or its maximum if that's lower, as copies kept
//!   apart from its own (`pokemon/transformed.rs`);
//! - the target's stat stages, and the conditions that raise its critical-hit stage
//!   (`crit_raises.rs`), whose `[silent]` lines come before the `-transform` line;
//!
//! then says `-transform|p1a: Ditto|p2a: Garchomp`, with `[from] ability: Imposter` for
//! Imposter, and takes the target's ability as Showdown's `setAbility` does for
//! Transform, which it calls as for a change of forme: even if either ability can't be
//! suppressed (`cantsuppress`), as Disguise, with no line of its own, and starting it only
//! if it differs from the one the user had. The user's own
//! conditions stay, as Power Trick's, whose swap of the stats in battle is lost to the
//! copied stats but comes back when it ends.
//!
//! What the user copied lasts until it leaves the field, which gives it back its own
//! species, types, stats, moves and ability (`Pokemon::leave_field`). While it lasts,
//! the abilities that change their holder's forme do nothing for it, and an ability
//! marked `notransform`, as Hunger Switch, is suppressed (`suppressed_abilities.rs`).

use crate::battle::Battle;
use crate::conditions::Substitute;
use crate::pokemon_types::TypeChange;
use crate::{
    AbilityId, Arg, Boosts, Effect, LineKind, MoveId, MoveSlot, PokemonId, StatsTable, StepError,
};

/// The PP a copied move has, at most: Showdown's `Math.min(5, move.pp)`.
const COPIED_PP: u8 = 5;

impl Battle<'_> {
    /// Turns `user` into a copy of `target`, as Showdown's `transformInto`, because of
    /// `effect`: Imposter, or `None` for the move Transform. Says whether it did.
    ///
    /// # Errors
    ///
    /// If an effect asked about a copied condition returns one, the ability taken isn't
    /// ported, or its start returns one.
    pub(crate) fn transform_into(
        &mut self,
        user: PokemonId,
        target: PokemonId,
        effect: Option<Effect>,
    ) -> Result<bool, StepError> {
        let copied = self.state.pokemon(target);
        if self.fainted(target)
            || copied.volatiles().get::<Substitute>().is_some()
            || copied.transformed()
            || self.state.pokemon(user).transformed()
            || self.disguise(user).is_some()
            || self.disguise(target).is_some()
        {
            return Ok(false);
        }
        let species = copied.species();
        let types = copied.forme_types().to_vec();
        let mut type_change: TypeChange = copied.type_change().clone();
        type_change.unknown = user.side != target.side || copied.type_change().unknown;
        let stats = *copied.stats();
        let times_attacked = copied.times_attacked();
        let boosts = *copied.boosts();
        let ability = copied.ability();
        // Checked before anything changes, so an error leaves the battle as it was.
        self.check_ported(ability)?;
        let patch = self.patch;
        let moves = copied
            .moves()
            .iter()
            .map(|slot| {
                let pp = patch.moves[slot.id.as_str()].pp.min(COPIED_PP);
                MoveSlot {
                    id: slot.id,
                    pp,
                    max_pp: pp,
                    disabled: false,
                    hidden: false,
                    used: false,
                }
            })
            .collect();
        self.write_transformed(user, species, types, moves, patch);
        self.write_type_change(user, type_change);
        let own_hp = self.state.pokemon(user).base_stored_stats().hp;
        self.write_stored_stats(
            user,
            StatsTable {
                hp: own_hp,
                ..stats
            },
        );
        self.write_times_attacked(user, times_attacked);
        for stat in Boosts::STATS {
            self.write_boost(user, stat, boosts.get(stat));
        }
        let cause =
            effect.unwrap_or_else(|| Effect::Move(MoveId::new("transform").expect("a move")));
        // Showdown's `addVolatile` takes the Pokémon its event is about as the source:
        // the target, for the move's `onHit`; the user, for Imposter's `onSwitchIn`.
        let source = if effect.is_some() { user } else { target };
        self.copy_crit_raises(user, target, source, cause)?;
        let mut args = vec![self.pokemon_arg(user), self.pokemon_arg(target)];
        args.extend(effect.map(Arg::from_effect));
        self.add(LineKind::Transform, args);
        self.take_copied_ability(user, ability)?;
        Ok(true)
    }

    /// Gives a Pokémon that transformed its target's ability, as Showdown's `setAbility`
    /// with `isTransform`.
    fn take_copied_ability(
        &mut self,
        user: PokemonId,
        ability: AbilityId,
    ) -> Result<(), StepError> {
        let old = self.state.pokemon(user).ability();
        if self.state.pokemon(user).hp() == 0 {
            return Ok(());
        }
        self.end_ability(user)?;
        self.write_ability(user, ability);
        self.number_ability(user);
        if ability != old {
            self.start_ability(user)?;
        }
        Ok(())
    }
}
