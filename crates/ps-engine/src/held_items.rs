//! A Pokémon's held item being used up, eaten, popped or given to it, as Showdown's
//! `useItem`, `eatItem`, `takeItem` and `setItem`.
//!
//! Using up an item comes in two calls around the item's own effect: one that writes the
//! `-enditem` line if the item can be used ([`Battle::use_item`], [`Battle::eat_item`],
//! [`Battle::use_gem`]), and [`Battle::use_up_item`], which takes it away. An Air Balloon
//! pops instead ([`Battle::pop_item`]), which doesn't make it the last item its holder
//! used. Either way Showdown then runs `AfterUseItem` on the holder and its allies on the
//! field, where Symbiosis gives its holder's item to the ally that lost one
//! ([`Battle::give_item`]). Showdown sorts that event's handlers by speed and breaks ties
//! at random, which the engine names after the item and its user
//! (`t3:p2a:airballoon:after-use-item:effect-order`). Of the ported effects only
//! Symbiosis has one. The order of two holders of it side by side matters: if the ally's
//! goes first, the user's own then takes the item it was just given and gives it back
//! to itself, starting it again (an Air Balloon announces itself twice).
//!
//! These operations return errors, from that roll or a given item's start. Some items
//! are used up inside calculations that can't return one (Focus Sash in the damage step,
//! resist berries among its modifiers, gems in its base power); their callers hand the
//! error to [`Battle::stop_later`], which stops the step at the next check for waiting
//! effects.
//!
//! Showdown asks effects whether an item may be taken (`TakeItem`) and given, and runs
//! the taken item's `End`. Of the ported effects only Mega Stones answer, and none has
//! an `End`; a battle stops before any other can come in (`effects.rs`). A given item
//! starts as if its holder had come in (`Start`), as an Air Balloon announces itself. A
//! Choice item's start also ends its holder's choice lock, which a Pokémon that has just
//! used its item can't have.

use crate::Handler;
use crate::battle::Battle;
use crate::effects;
use crate::speed::{Precedence, Ranked};
use crate::trace::Holding;
use crate::{
    AbilityId, Arg, Change, Effect, EffectMoment, ItemId, LineKind, Moment, MoveId, PokemonId,
    Question, Stage, StepError, Tag,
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

    /// Starts eating a Pokémon's berry, as Showdown's `eatItem`, and says whether it can.
    /// It can't while a foe on the field has Unnerve and has started, which says nothing
    /// (Showdown's `onFoeTryEatItem`). Ripen says it's about to be eaten. The berry's own
    /// effect comes next, then [`Battle::use_up_item`].
    pub(crate) fn eat_item(&mut self, holder: PokemonId) -> bool {
        let pokemon = self.state.pokemon(holder);
        let Some(item) = pokemon.item() else {
            return false;
        };
        if pokemon.hp() == 0 || self.state.position(holder).is_none() {
            return false;
        }
        let unnerve = AbilityId::new("unnerve").expect("an ability");
        let unnerved = self.foes(holder).into_iter().any(|foe| {
            let foe = self.state.pokemon(foe);
            foe.ability() == unnerve && foe.ability_state.seeking
        });
        if unnerved {
            return false;
        }
        // Ripen says so as its holder is about to eat (`onTryEatItem`), and notes a berry
        // that halves a hit, to halve it again (`onEatItem`).
        let ripen = AbilityId::new("ripen").expect("an ability");
        let ripened = self.state.pokemon(holder).ability() == ripen;
        if ripened {
            let args = vec![
                Arg::Pokemon(self.pokemon_ref(holder)),
                Arg::Effect(Effect::Ability(ripen)),
            ];
            self.add(LineKind::Activate, args);
        }
        let eaten = self.end_item(holder, Ending::Eaten);
        if eaten && ripened {
            self.state.pokemon_mut(holder).ability_state.berry_weaken = effects::halves_a_hit(item);
        }
        eaten
    }

    /// Writes the `-enditem` line for an item about to be used up, if it can be. Showdown
    /// asks effects first (`UseItem`, and `TryEatItem` for a berry); of those ported,
    /// only Unnerve and Ripen answer, in [`Battle::eat_item`].
    fn end_item(&mut self, holder: PokemonId, ending: Ending) -> bool {
        let pokemon = self.state.pokemon(holder);
        let Some(item) = pokemon.item() else {
            return false;
        };
        let out_of_hp = pokemon.hp() == 0 && !matches!(ending, Ending::Gem(_));
        if out_of_hp || self.state.position(holder).is_none() {
            return false;
        }
        let mut args = vec![
            Arg::Pokemon(self.pokemon_ref(holder)),
            Arg::Effect(Effect::Item(item)),
        ];
        match ending {
            Ending::Used => {}
            Ending::Eaten => args.push(Arg::Tag(Tag::Eat, None)),
            Ending::Gem(by) => {
                let name = self.patch.moves[by.as_str()].name.clone();
                args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Text("gem".into())))));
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
    /// something unported as it starts. Where an error can't be returned, as in a damage
    /// calculation, the caller hands it to [`Battle::stop_later`].
    pub(crate) fn use_up_item(&mut self, holder: PokemonId) -> Result<(), StepError> {
        let Some(item) = self.state.pokemon(holder).item() else {
            return Ok(());
        };
        self.state.pokemon_mut(holder).use_up_item();
        self.forget_item_order(holder);
        self.trace_change(|battle| Change::ItemUsedUp {
            pokemon: battle.pokemon_ref(holder),
            item,
        });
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
        let args = vec![
            Arg::Pokemon(self.pokemon_ref(holder)),
            Arg::Effect(Effect::Item(item)),
        ];
        self.add(LineKind::EndItem, args);
        self.state.pokemon_mut(holder).lose_item();
        self.forget_item_order(holder);
        self.trace_change(|battle| Change::ItemUsedUp {
            pokemon: battle.pokemon_ref(holder),
            item,
        });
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
                self.trace_handler(effect, Holding::Pokemon(holder), Handler::AllyAfterUseItem);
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
    /// would if its holder came in. It isn't given if a Mega Stone either Pokémon could
    /// Mega Evolve with (`onTakeItem`), or if the Pokémon getting it has no HP or isn't
    /// on the field. In the last two cases Showdown has already taken the item, so the
    /// giver keeps it with its state emptied. A Pokémon can give its item to itself,
    /// which empties its state and starts it again.
    ///
    /// # Errors
    ///
    /// If the item needs something unported as it starts.
    pub(crate) fn give_item(
        &mut self,
        giver: PokemonId,
        receiver: PokemonId,
    ) -> Result<bool, StepError> {
        let Some(item) = self.state.pokemon(giver).item() else {
            return Ok(false);
        };
        if self.mega_stone_of(item, giver) {
            return Ok(false);
        }
        self.forget_item_order(giver);
        let getting = self.state.pokemon(receiver);
        if self.mega_stone_of(item, receiver)
            || getting.hp() == 0
            || self.state.position(receiver).is_none()
        {
            return Ok(false);
        }
        self.state.pokemon_mut(giver).lose_item();
        self.state.pokemon_mut(receiver).set_item(item);
        self.number_item(receiver);
        self.trace_change(|battle| Change::ItemGiven {
            from: battle.pokemon_ref(giver),
            to: battle.pokemon_ref(receiver),
            item,
        });
        if let Some(start) = effects::item(item).and_then(|hooks| hooks.switch_in) {
            let effect = Effect::Item(item);
            self.trace_handler(effect, Holding::Pokemon(receiver), Handler::Start);
            (start.run)(self, receiver)?;
        }
        Ok(true)
    }

    /// Whether an item is a Mega Stone for a Pokémon's species, which Showdown won't let
    /// anyone take from or give to it.
    fn mega_stone_of(&self, item: ItemId, pokemon: PokemonId) -> bool {
        let species = self.state.pokemon(pokemon).species();
        let data = &self.patch.pokedex[species.data_id()];
        let base = data.base_species.as_deref().unwrap_or(&data.name);
        self.patch.items[item.as_str()]
            .mega_stone
            .as_ref()
            .is_some_and(|stones| stones.contains_key(base))
    }
}
