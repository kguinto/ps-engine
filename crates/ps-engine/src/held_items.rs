//! A Pokémon's held item being used up, eaten or popped, as Showdown's `useItem` and
//! `eatItem`. Taking, giving and swapping items are in `item_transfer.rs`.
//!
//! Using up an item comes in two calls around the item's own effect: one that writes the
//! `-enditem` line if the item can be used ([`Battle::use_item`], [`Battle::use_gem`]),
//! and [`Battle::use_up_item`], which takes it away and makes it the last item its holder
//! used, this turn (`item_history.rs`). Eating a berry is one call
//! ([`Battle::eat_item`]), which runs the berry's own effect (`onEat`) in between and
//! also marks that its holder has eaten a berry. An Air Balloon pops instead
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
//! (`EatItem`).
//!
//! These operations return errors, from those effects, their rolls or a given item's
//! start. Items used up inside the damage calculation or as HP is lost (gems in its base
//! power, resist berries among its modifiers, Focus Sash in the `Damage` event) pass them
//! on too, as those return errors.

use std::ops::ControlFlow;

use crate::Handler;
use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::event_runner;
use crate::trace::Bearer;
use crate::{
    Arg, Effect, EffectMoment, ItemId, LineKind, Moment, MoveId, PokemonId, Question, Stage,
    StepError, Tag,
};

/// How an item is used up, for its `-enditem` line.
#[derive(Clone, Copy)]
enum Ending {
    Used,
    Eaten,
    /// A gem, strengthening this move.
    Gem(MoveId),
}

impl Battle<'_> {
    /// Starts using up a Pokémon's item, as Showdown's `useItem`, and says whether it
    /// can. The item's own effect comes next, then [`Battle::use_up_item`].
    pub(crate) fn use_item(&mut self, holder: PokemonId) -> bool {
        self.end_item(holder, Ending::Used)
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
    /// halves a hit, and the berry is used up, as [`Battle::use_up_item`].
    ///
    /// # Errors
    ///
    /// If an effect asked returns one, a roll for their order can't be made, or using
    /// the berry up fails.
    pub(crate) fn eat_item(&mut self, holder: PokemonId) -> Result<bool, StepError> {
        let pokemon = self.state.pokemon(holder);
        let Some(item) = pokemon.item() else {
            return Ok(false);
        };
        if pokemon.hp() == 0 || self.state.position(holder).is_none() {
            return Ok(false);
        }
        if !self.try_eat_item(holder, item)? || !self.end_item(holder, Ending::Eaten) {
            return Ok(false);
        }
        if let Some(eat) = effects::item(item).and_then(|hooks| hooks.eat) {
            let effect = Effect::Item(item);
            self.run_single_event(effect, Bearer::Pokemon(holder), Handler::Eat, |battle| {
                eat(battle, holder)
            })?;
        }
        self.eat_item_event(holder, item)?;
        self.update_item_history(holder, |history| history.ate_berry = true);
        self.use_up_item(holder)?;
        Ok(true)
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
        let mut found = event_runner::on_pokemon(self, eater, Handler::TryEatItem, hook);
        for foe in self.foes(eater) {
            found.extend(event_runner::on_pokemon(
                self,
                foe,
                Handler::FoeTryEatItem,
                |hooks| hooks.foe_try_eat_item.map(|hook| (hook.priority, hook.run)),
            ));
        }
        found.extend(event_runner::on_side(
            &self.state,
            eater.side,
            Handler::TryEatItem,
            hook,
        ));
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
    fn eat_item_event(&mut self, eater: PokemonId, item: ItemId) -> Result<(), StepError> {
        let found = event_runner::on_pokemon(self, eater, Handler::EatItem, |hooks| {
            hooks.eat_item.map(|run| (0, run))
        });
        self.run_untied_event(found, |battle, handler| {
            (handler.hook)(battle, eater, item)?;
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
            Ending::Eaten => args.push(Arg::Tag(Tag::Eat, None)),
            Ending::Gem(by) => {
                let name = self.patch.moves[by.as_str()].name.clone();
                args.push(Arg::from_arg(Arg::Text("gem".into())));
                args.push(Arg::Tag(Tag::Move, Some(Box::new(Arg::Text(name.into())))));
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
    fn after_use_item(&mut self, user: PokemonId, item: ItemId) -> Result<(), StepError> {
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
        let mut found = event_runner::on_pokemon(self, user, Handler::AfterUseItem, own);
        for (_, holder) in self.state.active() {
            if holder.side != user.side || self.state.pokemon(holder).hp() == 0 {
                continue;
            }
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
