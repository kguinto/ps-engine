//! A Pokémon's held item being used up, eaten, popped or given to it, as Showdown's
//! `useItem`, `eatItem`, `takeItem` and `setItem`.
//!
//! Using up an item comes in two calls around the item's own effect: one that writes the
//! `-enditem` line if the item can be used ([`Battle::use_item`], [`Battle::use_gem`]),
//! and [`Battle::use_up_item`], which takes it away. Eating a berry is one call
//! ([`Battle::eat_item`]), which runs the berry's own effect (`onEat`) in between. An Air
//! Balloon pops instead ([`Battle::pop_item`]), which doesn't make it the last item its
//! holder used. Either way Showdown then runs `AfterUseItem` on the holder and its allies
//! on the field, where Symbiosis gives its holder's item to the ally that lost one
//! ([`Battle::give_item`]). Showdown sorts that event's handlers by speed and breaks ties
//! at random, which the engine names after the item and its user
//! (`t3:p2a:airballoon:after-use-item:effect-order`). Only an ability that gives items has
//! one. The order of two holders of it side by side matters: if the ally's goes first, the
//! user's own then takes the item it was just given and gives it back to itself, starting
//! it again (an Air Balloon announces itself twice).
//!
//! Effects are asked through the event runner (`event_runner.rs`) whether a berry may be
//! eaten (`TryEatItem`, with a roll for ties named after the berry and its eater,
//! `t3:p2a:sitrusberry:try-eat-item:effect-order`) and told once it has been
//! (`EatItem`), and asked whether an item may be taken (`TakeItem`) and, by the item
//! itself, given. Showdown runs the taken item's `End`, which no ported item has; a
//! battle stops before any other effect that answers can come in (`effects.rs`). A given
//! item starts as if its holder had come in (`Start`), as an Air Balloon announces
//! itself. A Choice item's start also ends its holder's choice lock, which a Pokémon that
//! has just used its item can't have.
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
use crate::speed::{Precedence, Ranked};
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
    /// the item's own effect, then tells its allies' effects (Showdown's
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

    /// Showdown's `AfterUseItem`: the effects of a Pokémon that has just lost `item`, and
    /// of its allies on the field, that act on it. They go by recorded speed, then
    /// abilities before items, with ties settled by the roll
    /// `…:<position>:<item>:after-use-item:effect-order`, counted each time this comes
    /// up. Showdown runs it only while the Pokémon is on the field.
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
        let mut found: Vec<_> = self
            .state
            .active()
            .into_iter()
            .filter(|(_, id)| id.side == user.side && self.state.pokemon(*id).hp() > 0)
            .flat_map(|(position, holder)| {
                effects::of(self, holder)
                    .into_iter()
                    .filter_map(move |(effect, hooks)| {
                        hooks
                            .ally_after_use_item
                            .map(|hook| (position, holder, effect, hook))
                    })
            })
            .collect();
        if found.is_empty() {
            return Ok(());
        }
        found.sort_by_key(|(position, holder, effect, _)| {
            (self.precedence_of(*holder, *effect), *position)
        });
        let ranked: Vec<Ranked> = found
            .iter()
            .map(|&(position, holder, effect, _)| {
                Ranked::new(self.precedence_of(holder, effect), position).of(effect)
            })
            .collect();
        let order = self.speed_sort(ranked, name)?;
        // A holder with two such effects is in the order twice: each time, its next one
        // acts.
        let mut done = vec![false; found.len()];
        for position in order {
            let next = (0..found.len()).find(|&i| !done[i] && found[i].0 == position);
            let Some(i) = next else { continue };
            done[i] = true;
            let (_, holder, effect, hook) = found[i];
            if effects::still_has(self, holder, effect) {
                self.trace_handler(effect, Bearer::Pokemon(holder), Handler::AllyAfterUseItem);
                hook(self, holder, user)?;
            }
        }
        Ok(())
    }

    /// Where a holder's effect goes in [`Battle::after_use_item`]'s order.
    fn precedence_of(&self, holder: PokemonId, effect: Effect) -> Precedence {
        let speed = self.state.pokemon(holder).recorded_speed();
        Precedence::speed(speed).sub_order(effects::sub_order(effect))
    }

    /// Gives a Pokémon's item to another, as Symbiosis does with Showdown's `takeItem` and
    /// `setItem`, and says whether it did. The item then starts on its new holder, as it
    /// would if its holder came in.
    ///
    /// Effects are asked twice whether the item may go. First the giver's, its side's
    /// and the field's, as it's taken (`TakeItem`, [`Battle::take_item`]); if they say
    /// no, the giver keeps it as it was. Then the item's own, for the Pokémon getting it
    /// (Showdown's `singleEvent('TakeItem')`, run alone): a Mega Stone says no to a
    /// Pokémon that could Mega Evolve with it. If it says no, or the Pokémon getting it
    /// has no HP or isn't on the field, Showdown has already taken the item, so the giver
    /// keeps it with its state emptied. A Pokémon can give its item to itself, which
    /// empties its state and starts it again.
    ///
    /// # Errors
    ///
    /// If an effect asked returns one, or the item needs something unported as it
    /// starts.
    pub(crate) fn give_item(
        &mut self,
        giver: PokemonId,
        receiver: PokemonId,
    ) -> Result<bool, StepError> {
        let Some(item) = self.state.pokemon(giver).item() else {
            return Ok(false);
        };
        if !self.take_item(giver, item)? {
            return Ok(false);
        }
        self.forget_item_order(giver);
        let effect = Effect::Item(item);
        if let Some(take) = effects::item(item).and_then(|hooks| hooks.take_item) {
            let holder = Bearer::Pokemon(giver);
            let allowed = self.run_single_event(effect, holder, Handler::TakeItem, |battle| {
                take(battle, item, receiver, giver)
            })?;
            if !allowed {
                return Ok(false);
            }
        }
        let getting = self.state.pokemon(receiver);
        if getting.hp() == 0 || self.state.position(receiver).is_none() {
            return Ok(false);
        }
        self.write_item_given(giver, receiver, item);
        self.number_item(receiver);
        if let Some(start) = effects::item(item).and_then(|hooks| hooks.switch_in) {
            self.trace_handler(effect, Bearer::Pokemon(receiver), Handler::Start);
            (start.run)(self, receiver)?;
        }
        Ok(true)
    }

    /// Showdown's `TakeItem`, as a Pokémon's item is about to be taken by itself, as
    /// Symbiosis takes its holder's: whether the effects of the Pokémon, its side and the
    /// field let it go. Of those ported, only a Mega Stone answers, for itself, so nothing
    /// can tie. No ported effect has an `onAllyTakeItem`, `onFoeTakeItem`,
    /// `onAnyTakeItem` or `onSourceTakeItem`.
    fn take_item(&mut self, holder: PokemonId, item: ItemId) -> Result<bool, StepError> {
        let hook = |hooks: &Hooks| hooks.take_item.map(|run| (0, run));
        let mut found = event_runner::on_pokemon(self, holder, Handler::TakeItem, hook);
        found.extend(event_runner::on_side(
            &self.state,
            holder.side,
            Handler::TakeItem,
            hook,
        ));
        found.extend(event_runner::on_field(&self.state, Handler::TakeItem, hook));
        let mut allowed = true;
        self.run_untied_event(found, |battle, handler| {
            allowed = (handler.hook)(battle, item, holder, holder)?;
            Ok(if allowed {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            })
        })?;
        Ok(allowed)
    }

    /// Whether an item is a Mega Stone for a Pokémon's species, which Showdown won't let
    /// anyone take from or give to it.
    pub(crate) fn mega_stone_of(&self, item: ItemId, pokemon: PokemonId) -> bool {
        let species = self.state.pokemon(pokemon).species();
        let data = &self.patch.pokedex[species.data_id()];
        let base = data.base_species.as_deref().unwrap_or(&data.name);
        self.patch.items[item.as_str()]
            .mega_stone
            .as_ref()
            .is_some_and(|stones| stones.contains_key(base))
    }
}
