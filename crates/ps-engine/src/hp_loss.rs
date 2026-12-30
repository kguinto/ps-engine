//! Taking HP from a Pokémon: Showdown's `damage` and `spreadDamage`, with the `Damage`
//! event that lets the Pokémon's effects change it first.
//!
//! HP that effects may change the loss of is taken through [`Battle::damage`] or one of
//! its variants, which differ only in how the line names the cause: an effect with its
//! kind, a move's condition as the move alone, the weather alone, a partial trap with
//! its tag, or a species. The Pokémon's effects, and those of everyone on the field
//! that watch anyone's HP, are asked first, through the event runner
//! (`event_runner.rs`), and see what caused it as a [`DamageCause`] and who, as Magic
//! Guard says whose ability it stopped. Showdown writes the `-damage` line even when no
//! HP is taken, unless an effect stopped the damage outright, as Rock Head stops recoil.
//! A Pokémon left with no HP is queued to faint (`faint.rs`). One that lost any keeps the
//! HP it was left with for the rest of the turn (`turn_history.rs`).

use std::ops::ControlFlow;

use crate::Handler;
use crate::battle::Battle;
use crate::event_runner;
use crate::{
    Arg, Effect, LineKind, Moment, MoveId, PokemonId, Position, Question, SpeciesId, StepError, Tag,
};

/// What takes HP from a Pokémon, as its effects' `onDamage` handlers see it: Showdown's
/// `effect` in the `Damage` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DamageCause {
    /// An attack's hit.
    Attack,
    /// A move's condition, an ability, an item or a shared condition, such as `recoil`.
    Effect(Effect),
    /// A species, as Disguise's busted forme hurts its holder: Showdown passes the
    /// species as the effect.
    Species(SpeciesId),
}

/// Whether damage is a move's, as Showdown's `effect.effectType === 'Move'` in a
/// `Damage` handler: an attack's hit, or a confused Pokémon hurting itself, which
/// Showdown deals as a move of its own.
pub(crate) fn by_move(cause: DamageCause) -> bool {
    match cause {
        DamageCause::Attack => true,
        DamageCause::Effect(Effect::Condition(id)) => id.as_str() == "confusion",
        DamageCause::Effect(_) | DamageCause::Species(_) => false,
    }
}

impl Battle<'_> {
    /// Takes HP from a Pokémon, as Showdown's `damage`, writes the `-damage` line, and
    /// returns the HP it took. `cause` is what caused it and who, if it wasn't a move:
    /// `[from] Recoil`, or `[from] ability: Rough Skin|[of] p2a: Garchomp` when it came
    /// from someone else or from an ability. The Pokémon's effects can change it first
    /// (`onDamage`): Sturdy and Focus Sash leave 1 HP, and Rock Head stops recoil, with
    /// no line. A Pokémon it takes the last of the HP of is queued to faint (`faint.rs`).
    ///
    /// # Errors
    ///
    /// If one of the Pokémon's effects returns one as it changes the damage.
    pub(crate) fn damage(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: Option<(Effect, PokemonId)>,
    ) -> Result<u32, StepError> {
        let tags = cause.map_or_else(Vec::new, |(effect, source)| {
            let names_own = matches!(effect, Effect::Ability(_));
            self.cause_tags(Arg::Effect(effect), source, target, names_own)
        });
        let (cause, source) = cause.map_or((DamageCause::Attack, None), |(effect, source)| {
            (DamageCause::Effect(effect), Some(source))
        });
        self.take_hp(target, amount, cause, source, tags)
    }

    /// Takes HP from a Pokémon hit by `user`'s attack, as [`Battle::damage`] with no
    /// cause, noting `user` as who made it faint if it runs out (`faint.rs`). The
    /// Pokémon's effects see no source, as for any attack's damage.
    ///
    /// # Errors
    ///
    /// As [`Battle::damage`].
    pub(crate) fn damage_by_attack(
        &mut self,
        target: PokemonId,
        amount: u32,
        user: PokemonId,
    ) -> Result<u32, StepError> {
        self.take_hp_from(
            target,
            amount,
            DamageCause::Attack,
            None,
            Vec::new(),
            Some(user),
        )
    }

    /// Takes HP from a Pokémon by a move's condition on its side, which the line names as
    /// the move alone: `[from] Stealth Rock`. Otherwise as [`Battle::damage`].
    pub(crate) fn damage_by_move_condition(
        &mut self,
        target: PokemonId,
        amount: u32,
        id: MoveId,
    ) -> Result<u32, StepError> {
        let from = Arg::from_arg(Arg::MoveCondition(id));
        self.take_hp(
            target,
            amount,
            DamageCause::Effect(Effect::Move(id)),
            None,
            vec![from],
        )
    }

    /// Takes HP from a Pokémon by a move's condition on someone else, which the line
    /// names as the move alone, then who holds it: `[from] Spiky Shield|[of] p1a:
    /// Chesnaught`. Otherwise as [`Battle::damage`].
    pub(crate) fn damage_by_move_condition_of(
        &mut self,
        target: PokemonId,
        amount: u32,
        id: MoveId,
        holder: PokemonId,
    ) -> Result<u32, StepError> {
        let tags = self.cause_tags(Arg::MoveCondition(id), holder, target, false);
        self.take_hp(
            target,
            amount,
            DamageCause::Effect(Effect::Move(id)),
            Some(holder),
            tags,
        )
    }

    /// Takes HP from a Pokémon by the weather, which the line names alone:
    /// `[from] Sandstorm`. Otherwise as [`Battle::damage`].
    pub(crate) fn damage_by_weather(
        &mut self,
        target: PokemonId,
        amount: u32,
        weather: Effect,
    ) -> Result<u32, StepError> {
        let from = Arg::from_effect(weather);
        self.take_hp(
            target,
            amount,
            DamageCause::Effect(weather),
            None,
            vec![from],
        )
    }

    /// Takes HP from a Pokémon held by a move such as Whirlpool, at the end of the turn,
    /// which the line names after the move: `[from] move: Whirlpool|[partiallytrapped]`.
    /// The Pokémon's effects see the condition as the cause. Otherwise as
    /// [`Battle::damage`].
    pub(crate) fn damage_by_partial_trap(
        &mut self,
        target: PokemonId,
        amount: u32,
        by_move: MoveId,
    ) -> Result<u32, StepError> {
        let tags = vec![
            Arg::from_effect(Effect::Move(by_move)),
            Arg::Tag(Tag::PartiallyTrapped, None),
        ];
        let cause = crate::conditions::partiallytrapped::effect();
        self.take_hp(target, amount, DamageCause::Effect(cause), None, tags)
    }

    /// Takes HP from a Pokémon by its own species, which the line names with its kind:
    /// `[from] pokemon: Mimikyu-Busted`, as Disguise's busted forme hurts its holder. Its
    /// effects see the species as the cause, which isn't a move. Otherwise as
    /// [`Battle::damage`].
    pub(crate) fn damage_by_species(
        &mut self,
        target: PokemonId,
        amount: u32,
        species: SpeciesId,
    ) -> Result<u32, StepError> {
        let from = Arg::from_arg(Arg::Species(species));
        self.take_hp(
            target,
            amount,
            DamageCause::Species(species),
            None,
            vec![from],
        )
    }

    /// What [`Battle::damage`] does, with the tags for its line.
    fn take_hp(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: DamageCause,
        source: Option<PokemonId>,
        tags: Vec<Arg>,
    ) -> Result<u32, StepError> {
        self.take_hp_from(target, amount, cause, source, tags, source)
    }

    /// [`Battle::take_hp`], with who is noted as making the Pokémon faint if it runs out
    /// of HP, which for an attack isn't the source its effects see.
    fn take_hp_from(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: DamageCause,
        source: Option<PokemonId>,
        tags: Vec<Arg>,
        faint_source: Option<PokemonId>,
    ) -> Result<u32, StepError> {
        // Showdown writes the line even for no damage, but takes none from a Pokémon
        // with no HP left, or one that isn't on the field.
        if self.state.pokemon(target).hp() == 0 || self.inactive_in_slot.contains(&target) {
            return Ok(0);
        }
        let Some(position) = self.state.position(target) else {
            return Ok(0);
        };
        let Some(amount) = self.damage_event(target, position, amount, cause, source)? else {
            return Ok(0);
        };
        let pokemon = self.state.pokemon(target);
        let dealt = amount.min(u32::from(pokemon.hp()));
        let hp = u16::try_from(u32::from(pokemon.hp()) - dealt).expect("it's less than it had");
        self.set_hp(target, hp);
        self.note_hurt(target, dealt);
        if hp == 0 {
            self.queue_faint(target, faint_source, by_move(cause));
        }
        let mut args = vec![self.pokemon_arg(target), Arg::Hp(self.hp_info(target))];
        args.extend(tags);
        self.add_with_hp(target, LineKind::Damage, args);
        Ok(dealt)
    }

    /// Notes the HP a Pokémon was left with, if it lost any, for Assurance: Showdown's
    /// `hurtThisTurn`, which only its `spreadDamage` sets, so a move's own cost, such as
    /// Substitute's, doesn't count (`turn_history.rs`).
    pub(crate) fn note_hurt(&mut self, pokemon: PokemonId, lost: u32) {
        if lost != 0 {
            let hp = self.state.pokemon(pokemon).hp();
            self.update_turn_history(pokemon, |history| history.hurt = Some(hp));
        }
    }

    /// The damage a Pokémon's effects let through, as Showdown's `Damage` event, run by
    /// the event runner (`event_runner.rs`), or `None` if one lets none through. Damage
    /// that isn't 0 is at least 1 before and after. Its ties are named after the
    /// Pokémon's position, counted each time it comes up in the turn, tie or not:
    /// `t3:hp-loss-p2a#2:effect-order`. The Pokémon's own effects answer it
    /// (`onDamage`), and so do those of everyone on the field with HP left that watch
    /// anyone's HP (`onAnyDamage`, `event_holders.rs`), as Damp stops Aftermath's damage. Two tie when their holders'
    /// Speed does at the same priority, as Damp and the Pokémon's own Rock Head can.
    /// Showdown would also ask `onAllyDamage`, `onFoeDamage` and `onSourceDamage`
    /// handlers, but no ported effect has one.
    fn damage_event(
        &mut self,
        target: PokemonId,
        position: Position,
        amount: u32,
        cause: DamageCause,
        source: Option<PokemonId>,
    ) -> Result<Option<u32>, StepError> {
        let at_least_one = |amount: u32| if amount == 0 { 0 } else { amount.max(1) };
        let mut amount = Some(at_least_one(amount));
        let holders = self.event_holders(target, source);
        let mut found = Vec::new();
        if holders.own {
            found = event_runner::on_pokemon(self, target, Handler::Damage, |hooks| {
                hooks.damage.map(|hook| (hook.priority, hook.run))
            });
        }
        for holder in holders.anyone() {
            found.extend(event_runner::on_pokemon(
                self,
                holder,
                Handler::AnyDamage,
                |hooks| hooks.any_damage.map(|hook| (hook.priority, hook.run)),
            ));
        }
        let name = self.count_at(Moment::HpLoss(position), Question::EffectOrder);
        self.run_event(name, found, |battle, handler| {
            let Some(before) = amount else {
                return Ok(ControlFlow::Break(()));
            };
            amount = (handler.hook)(battle, target, before, cause, source)?;
            // Showdown's `runEvent` stops once a handler makes the damage 0, as Disguise
            // does. A handler that gives back 0 when it was given 0 changed nothing.
            Ok(match amount {
                Some(0) if before > 0 => ControlFlow::Break(()),
                Some(_) => ControlFlow::Continue(()),
                None => ControlFlow::Break(()),
            })
        })?;
        Ok(amount.map(at_least_one))
    }

    /// Hurts a Pokémon by an effect of someone else's, such as Rough Skin.
    ///
    /// # Errors
    ///
    /// As [`Battle::damage`].
    pub(crate) fn damage_by(
        &mut self,
        target: PokemonId,
        amount: u32,
        effect: Effect,
        source: PokemonId,
    ) -> Result<u32, StepError> {
        self.damage(target, amount, Some((effect, source)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConditionId;

    #[test]
    fn only_an_attack_and_confusion_are_a_move_s_damage() {
        let condition = |id| DamageCause::Effect(Effect::Condition(ConditionId::new(id).unwrap()));
        assert!(by_move(DamageCause::Attack));
        assert!(by_move(condition("confusion")));
        assert!(!by_move(condition("recoil")));
        let busted = SpeciesId::new("mimikyubusted").unwrap();
        assert!(!by_move(DamageCause::Species(busted)));
    }
}
