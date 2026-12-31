//! A Pokémon's held item being used up, eaten or popped, as Showdown's `useItem` and
//! `eatItem`. Taking, giving and swapping items are in `item_transfer.rs`.
//!
//! Using up an item comes in two calls around the item's own effect: one that writes the
//! `-enditem` line if the item can be used ([`Battle::use_item`], [`Battle::use_gem`]),
//! and [`Battle::use_up_item`], which takes it away and makes it the last item its holder
//! used, this turn (`item_history.rs`). Eating a berry is one call
//! ([`Battle::eat_item`]), which runs the berry's own effect (`onEat`) in between and
//! also marks that its holder has eaten a berry. Teatime and Stuff Cheeks make a Pokémon
//! eat its berry without asking first ([`Battle::force_eat_item`]). A berry can also be
//! eaten by a Pokémon that doesn't hold it, as Bug Bite's user eats the target's, or
//! eaten again, as Cud Chew does: [`Battle::eat_berry`] runs only what eating it does,
//! without using up anything. An Air Balloon pops instead
//! ([`Battle::pop_item`]), which doesn't make it the last item its holder used. Either
//! way Showdown then runs `AfterUseItem` on the holder and its allies on the field: the
//! holder's Unburden starts, and Symbiosis gives its holder's item to the ally that lost
//! one (`item_transfer.rs`). That event runs through the event runner, which breaks ties
//! with a roll named after the item and its user
//! (`t3:p2a:airballoon:after-use-item:effect-order`). The order of two Symbiosis holders
//! side by side matters: if the ally's goes first, the user's own then takes the item it
//! was just given and gives it back to itself, starting it again (an Air Balloon
//! announces itself twice).
//!
//! Effects are asked through the event runner (`event_runner.rs`) whether a berry may be
//! eaten (`TryEatItem`, with a roll for ties named after the berry and its eater,
//! `t3:p2a:sitrusberry:try-eat-item:effect-order`) and told once it has been
//! (`EatItem`), with who Showdown names as the source of the eating, which a heal names
//! with `[of]` (`effects::Eating`).
//!
//! These operations return errors, from those effects, their rolls or a given item's
//! start. Items used up inside the damage calculation or as HP is lost (gems in its base
//! power, resist berries among its modifiers, Focus Sash in the `Damage` event) pass them
//! on too, as those return errors.

use std::ops::ControlFlow;

use crate::Handler;
use crate::battle::Battle;
use crate::effects::{self, Eating, Hooks};
use crate::event_runner;
use crate::trace::Bearer;
use crate::{
    Arg, Effect, EffectMoment, ItemId, LineKind, Moment, MoveId, PatchId, PokemonId, Question,
    Stage, StepError, Tag,
};

/// The first patch whose Showdown names the move a gem strengthens in its `-enditem`
/// line: `[move] Body Slam`. Normal Gem, Champions' only gem, isn't legal before M-C.
const GEM_NAMES_MOVE_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

/// How an item is used up, for its `-enditem` line.
#[derive(Clone, Copy)]
enum Ending {
    Used,
    Eaten,
    /// A gem, strengthening this move.
    Gem(MoveId),
    /// Used against a Pokémon, as a Red Card is against its holder's attacker.
    Against(PokemonId),
}

impl Battle<'_> {
    /// Starts using up a Pokémon's item, as Showdown's `useItem`, and says whether it
    /// can. The item's own effect comes next, then [`Battle::use_up_item`].
    pub(crate) fn use_item(&mut self, holder: PokemonId) -> bool {
        self.end_item(holder, Ending::Used)
    }

    /// Starts using up a Pokémon's item against `source`, as Showdown's `useItem` for a
    /// Red Card, whose `-enditem` line names it: `[of] p1a: Flygon`. The item's own effect
    /// comes next, then [`Battle::use_up_item`].
    pub(crate) fn use_item_against(&mut self, holder: PokemonId, source: PokemonId) -> bool {
        self.end_item(holder, Ending::Against(source))
    }

    /// Starts using up a Pokémon's gem as it strengthens a move, as Showdown's
    /// `useItem` for one, and says whether it can. Unlike other items, a gem can be used
    /// by a Pokémon with no HP left. [`Battle::use_up_item`] comes next.
    pub(crate) fn use_gem(&mut self, holder: PokemonId, by: MoveId) -> bool {
        self.end_item(holder, Ending::Gem(by))
    }

    /// Eats a Pokémon's berry, as Showdown's `eatItem`, and says whether it did. Effects
    /// are asked first (`TryEatItem`): a foe's Unnerve can stop it, silently, and Ripen
    /// says it's about to be eaten. Then the berry's `-enditem` line, its own effect
    /// (`Eat`), the eater's effects that react (`EatItem`), as Ripen notes a berry that
    /// halves a hit, and the berry is used up, as [`Battle::use_up_item`]. `source` is
    /// who Showdown names as the source of the eating ([`Eating::source`]).
    ///
    /// # Errors
    ///
    /// If an effect asked returns one, a roll for their order can't be made, or using
    /// the berry up fails.
    pub(crate) fn eat_item(
        &mut self,
        holder: PokemonId,
        source: PokemonId,
    ) -> Result<bool, StepError> {
        self.eat_held_berry(holder, source, false)
    }

    /// Makes a Pokémon eat its berry without asking its effects or its foes' first
    /// (`TryEatItem`), as Showdown's `eatItem(true)` for Teatime and Stuff Cheeks: so a
    /// foe's Unnerve doesn't stop it, and Ripen says nothing, though it still doubles the
    /// berry's healing.
    ///
    /// # Errors
    ///
    /// As [`Battle::eat_item`].
    pub(crate) fn force_eat_item(
        &mut self,
        holder: PokemonId,
        source: PokemonId,
    ) -> Result<bool, StepError> {
        self.eat_held_berry(holder, source, true)
    }

    fn eat_held_berry(
        &mut self,
        holder: PokemonId,
        source: PokemonId,
        forced: bool,
    ) -> Result<bool, StepError> {
        let pokemon = self.state.pokemon(holder);
        let Some(item) = pokemon.item() else {
            return Ok(false);
        };
        if pokemon.hp() == 0 || self.state.position(holder).is_none() {
            return Ok(false);
        }
        if !forced && !self.try_eat_item(holder, item)? {
            return Ok(false);
        }
        if !self.end_item(holder, Ending::Eaten) {
            return Ok(false);
        }
        let eating = Eating {
            source,
            stolen: false,
        };
        self.eat_berry(holder, item, eating)?;
        self.use_up_item(holder)?;
        Ok(true)
    }

    /// What eating `berry` does to `eater`, once its `-enditem` line is written: the
    /// berry's own effect (Showdown's `singleEvent('Eat')`), the eater's effects that
    /// react (`EatItem`), and the mark that it has eaten a berry (`item_history.rs`),
    /// which every berry in Champions sets, as each has an `onEat`. The berry isn't
    /// used up here: [`Battle::eat_item`] does that for a held berry, while one taken
    /// from another, as Bug Bite does (`moves/bugbite.rs`), or eaten again, as Cud Chew
    /// does, was never the eater's to use up.
    ///
    /// # Errors
    ///
    /// If the berry's effect or one that reacts returns one.
    pub(crate) fn eat_berry(
        &mut self,
        eater: PokemonId,
        berry: ItemId,
        eating: Eating,
    ) -> Result<(), StepError> {
        // Showdown's `singleEvent('Eat')` leaves out the berry of an eater that ignores
        // items, as one with Klutz that's flung a berry.
        let eat = effects::item(berry)
            .and_then(|hooks| hooks.eat)
            .filter(|_| !self.ignoring_item(eater));
        if let Some(eat) = eat {
            let effect = Effect::Item(berry);
            self.run_single_event(effect, Bearer::Pokemon(eater), Handler::Eat, |battle| {
                eat(battle, eater, berry, eating)
            })?;
        }
        self.eat_item_event(eater, berry, eating)?;
        self.update_item_history(eater, |history| history.ate_berry = true);
        Ok(())
    }

    /// Showdown's `TryEatItem`: whether a Pokémon's effects, its foes' and those of its
    /// side and the field let it eat `item`. Its own `onTryEatItem` and each foe's
    /// `onFoeTryEatItem` answer, by priority, then recorded speed, then kind of effect;
    /// the first to say no ends it. Two foes' Unnerve at the same speed tie, which
    /// Showdown shuffles, so the tie is settled by the roll named after the berry and its
    /// eater, `t3:p2a:sitrusberry:try-eat-item:effect-order`, counted each time this is
    /// asked. No ported effect has an `onAllyTryEatItem` or `onAnyTryEatItem`.
    fn try_eat_item(&mut self, eater: PokemonId, item: ItemId) -> Result<bool, StepError> {
        let at = self
            .state
            .position(eater)
            .expect("only a Pokémon on the field eats");
        let moment = Moment::Effect(EffectMoment {
            user: at,
            effect: Effect::Item(item).name(),
            target: None,
            hit: None,
            stage: Some(Stage::TryEatItem),
        });
        let name = self.count_at(moment, Question::EffectOrder);
        let hook = |hooks: &Hooks| hooks.try_eat_item.map(|hook| (hook.priority, hook.run));
        let holders = self.event_holders(eater, None);
        let mut found = Vec::new();
        if holders.own {
            found = event_runner::on_pokemon(self, eater, Handler::TryEatItem, hook);
        }
        for &foe in &holders.foes {
            found.extend(event_runner::on_pokemon(
                self,
                foe,
                Handler::FoeTryEatItem,
                |hooks| hooks.foe_try_eat_item.map(|hook| (hook.priority, hook.run)),
            ));
        }
        if holders.own {
            found.extend(event_runner::on_side(
                &self.state,
                eater.side,
                Handler::TryEatItem,
                hook,
            ));
        }
        found.extend(event_runner::on_field(
            &self.state,
            Handler::TryEatItem,
            hook,
        ));
        let mut allowed = true;
        self.run_event(name, found, |battle, handler| {
            allowed = (handler.hook)(battle, handler.holder, eater, item)?;
            Ok(if allowed {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            })
        })?;
        Ok(allowed)
    }

    /// Showdown's `EatItem`, once a Pokémon has eaten `item`: its effects' `onEatItem`.
    /// Only its ability answers of those ported, so nothing can tie.
    fn eat_item_event(
        &mut self,
        eater: PokemonId,
        item: ItemId,
        eating: Eating,
    ) -> Result<(), StepError> {
        let found = event_runner::on_pokemon(self, eater, Handler::EatItem, |hooks| {
            hooks.eat_item.map(|run| (0, run))
        });
        self.run_untied_event(found, |battle, handler| {
            (handler.hook)(battle, eater, item, eating)?;
            Ok(ControlFlow::Continue(()))
        })
    }

    /// Writes the `-enditem` line for an item about to be used up, if it can be. Showdown
    /// asks effects first (`UseItem`, and `TryEatItem` for a berry, in
    /// [`Battle::eat_item`]); no ported effect answers `UseItem`, so it isn't asked.
    fn end_item(&mut self, holder: PokemonId, ending: Ending) -> bool {
        let pokemon = self.state.pokemon(holder);
        let Some(item) = pokemon.item() else {
            return false;
        };
        let out_of_hp = pokemon.hp() == 0 && !matches!(ending, Ending::Gem(_));
        if out_of_hp || self.state.position(holder).is_none() {
            return false;
        }
        let mut args = vec![self.pokemon_arg(holder), Arg::Effect(Effect::Item(item))];
        match ending {
            Ending::Used => {}
            Ending::Against(source) => args.push(Arg::of(self.pokemon_arg(source))),
            Ending::Eaten => args.push(Arg::Tag(Tag::Eat, None)),
            Ending::Gem(by) => {
                args.push(Arg::from_arg(Arg::Text("gem".into())));
                // No legal 2026.4.11 battle leaves the move out, since Normal Gem isn't in
                // M-A's items. It's kept for teams the engine doesn't validate, and no
                // scenario checks it.
                if self.state.patch() >= GEM_NAMES_MOVE_FROM {
                    let name = self.patch.moves[by.as_str()].name.clone();
                    args.push(Arg::Tag(Tag::Move, Some(Box::new(Arg::Text(name.into())))));
                }
            }
        }
        self.add(LineKind::EndItem, args);
        true
    }

    /// Takes a Pokémon's item away once it's been used, after [`Battle::use_item`] and
    /// the item's own effect, making it the last item its holder used, used this turn
    /// (`item_history.rs`), then tells its effects and its allies' (Showdown's
    /// `AfterUseItem`), as Symbiosis gives its holder's item.
    ///
    /// # Errors
    ///
    /// If a roll for the order of those effects can't be made, or the item given needs
    /// something unported as it starts.
    pub(crate) fn use_up_item(&mut self, holder: PokemonId) -> Result<(), StepError> {
        let Some(item) = self.state.pokemon(holder).item() else {
            return Ok(());
        };
        self.write_item_used_up(holder, item);
        self.update_item_history(holder, |history| {
            history.last = Some(item);
            history.used_this_turn = true;
        });
        self.forget_item_order(holder);
        self.after_use_item(holder, item)
    }

    /// Pops a Pokémon's Air Balloon, writing `-enditem`, then tells its allies' effects
    /// as [`Battle::use_up_item`] does. Unlike an item used up, Showdown doesn't keep it
    /// as the last item its holder used.
    ///
    /// # Errors
    ///
    /// As [`Battle::use_up_item`].
    pub(crate) fn pop_item(&mut self, holder: PokemonId) -> Result<(), StepError> {
        let Some(item) = self.state.pokemon(holder).item() else {
            return Ok(());
        };
        let args = vec![self.pokemon_arg(holder), Arg::Effect(Effect::Item(item))];
        self.add(LineKind::EndItem, args);
        self.write_item_lost(holder, item);
        self.forget_item_order(holder);
        self.after_use_item(holder, item)
    }

    /// Showdown's `AfterUseItem`: the effects of a Pokémon that has just lost `item`
    /// (`onAfterUseItem`, as Unburden's), and of it and its allies on the field with HP
    /// left (`onAllyAfterUseItem`, as Symbiosis's), run by the event runner, with ties
    /// settled by the roll
    /// `…:<position>:<item>:after-use-item:effect-order`, counted each time this comes
    /// up. Showdown runs it only while the Pokémon is on the field. No side's or field's
    /// condition in Champions acts then.
    pub(crate) fn after_use_item(
        &mut self,
        user: PokemonId,
        item: ItemId,
    ) -> Result<(), StepError> {
        let Some(at) = self.state.position(user) else {
            return Ok(());
        };
        let moment = Moment::Effect(EffectMoment {
            user: at,
            effect: Effect::Item(item).name(),
            target: None,
            hit: None,
            stage: Some(Stage::AfterUseItem),
        });
        let name = self.count_at(moment, Question::EffectOrder);
        let own = |hooks: &Hooks| hooks.after_use_item.map(|hook| (hook.priority, hook.run));
        let holders = self.event_holders(user, None);
        let mut found = Vec::new();
        if holders.own {
            found = event_runner::on_pokemon(self, user, Handler::AfterUseItem, own);
        }
        for &holder in &holders.allies {
            let hook = |hooks: &Hooks| {
                hooks
                    .ally_after_use_item
                    .map(|hook| (hook.priority, hook.run))
            };
            found.extend(event_runner::on_pokemon(
                self,
                holder,
                Handler::AllyAfterUseItem,
                hook,
            ));
        }
        self.run_event(name, found, |battle, handler| {
            if let Some(holder) = handler.pokemon() {
                (handler.hook)(battle, holder, user)?;
            }
            Ok(ControlFlow::Continue(()))
        })
    }
}
