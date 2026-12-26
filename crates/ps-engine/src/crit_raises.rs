//! Copying the conditions that raise another Pokémon's critical-hit stage, as Psych Up,
//! Costar and Transform do.
//!
//! Showdown copies four: Dragon Cheer's, Focus Energy's, Laser Focus's and G-Max Chi
//! Strike's, of which only the first two are in Champions. It takes all of them away from
//! the Pokémon copying first, silently, so that one can't keep the other out, then starts
//! on it each the other has, in that order, as Showdown's `addVolatile` does: the effects
//! that keep conditions off are asked (`status_guards.rs`), and each says it started with
//! `[silent]`, as `-start|p1a: Alakazam|move: Dragon Cheer|[silent]`, since the copying
//! effect is one Showdown names for it. Dragon Cheer's keeps whether the other was a
//! Dragon type when its own started (`moves/dragoncheer.rs`).

use crate::battle::Battle;
use crate::conditions::{At, DragonCheer, Volatile};
use crate::moves::focusenergy;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError, Tag};

impl Battle<'_> {
    /// Gives `to` the conditions raising `from`'s critical-hit stage, in place of its own,
    /// because of `effect`, with `source` as the Pokémon the conditions come from in
    /// Showdown's `addVolatile`.
    ///
    /// # Errors
    ///
    /// If an effect asked whether a condition can start returns one.
    pub(crate) fn copy_crit_raises(
        &mut self,
        to: PokemonId,
        from: PokemonId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<(), StepError> {
        self.remove_condition(At::Volatile(to, "dragoncheer"));
        self.remove_condition(At::Volatile(to, focusenergy::ID));
        let cheer = self
            .state
            .pokemon(from)
            .volatiles()
            .get::<DragonCheer>()
            .copied();
        if let Some(cheer) = cheer
            && self
                .volatile_refused(to, "dragoncheer", source, effect)?
                .is_none()
        {
            self.start_volatile(to, Volatile::DragonCheer(cheer), None);
            let dragon_cheer = Effect::Move(MoveId::new("dragoncheer").expect("a move"));
            let args = vec![
                self.pokemon_arg(to),
                Arg::Effect(dragon_cheer),
                Arg::Tag(Tag::Silent, None),
            ];
            self.add(LineKind::VolatileStart, args);
        }
        if focusenergy::has(self, from)
            && self
                .volatile_refused(to, focusenergy::ID, source, effect)?
                .is_none()
        {
            focusenergy::start(self, to, true);
        }
        Ok(())
    }
}
