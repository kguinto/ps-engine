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
//! at random. Of the ported effects only Symbiosis has one, and two holders of it side
//! by side with the same speed stop the battle, as their order would take a roll. Items
//! are used up inside calculations that can't return an error, so that stop comes at the
//! next check for waiting effects ([`Battle::stop_later`]).
//!
//! Showdown asks effects whether an item may be taken (`TakeItem`) and given, and runs
//! the taken item's `End`. Of the ported effects only Mega Stones answer, and none has
//! an `End`; a battle stops before any other can come in (`effects.rs`). A given item
//! starts as if its holder had come in (`Start`), as an Air Balloon announces itself. A
//! Choice item's start also ends its holder's choice lock, which a Pokémon that has just
//! used its item can't have.

use std::borrow::Cow;

use crate::Handler;
use crate::battle::Battle;
use crate::effects;
use crate::trace::Holding;
use crate::{AbilityId, Arg, Change, Effect, ItemId, LineKind, MoveId, PokemonId, StepError, Tag};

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
    /// It can't while a foe on the field has Unnerve and it has started, which says
    /// nothing (Showdown's `onFoeTryEatItem`). Ripen says it's about to be eaten. The berry's own effect comes next, then
    /// [`Battle::use_up_item`].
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
    pub(crate) fn use_up_item(&mut self, holder: PokemonId) {
        let Some(item) = self.state.pokemon(holder).item() else {
            return;
        };
        self.state.pokemon_mut(holder).use_up_item();
        self.forget_item_order(holder);
        self.trace_change(|battle| Change::ItemUsedUp {
            pokemon: battle.pokemon_ref(holder),
            item,
        });
        self.after_use_item(holder);
    }

    /// Pops a Pokémon's Air Balloon, writing `-enditem`, then tells its allies' effects
    /// as [`Battle::use_up_item`] does. Unlike an item used up, Showdown doesn't keep it
    /// as the last item its holder used.
    pub(crate) fn pop_item(&mut self, holder: PokemonId) {
        let Some(item) = self.state.pokemon(holder).item() else {
            return;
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
        self.after_use_item(holder);
    }

    /// Showdown's `AfterUseItem`: the effects of a Pokémon that has just lost its item,
    /// and of its allies on the field, that act on it, faster holders first. Showdown
    /// runs it only while the Pokémon is on the field.
    fn after_use_item(&mut self, user: PokemonId) {
        if self.state.position(user).is_none() {
            return;
        }
        let mut found: Vec<_> = self
            .state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side == user.side && self.state.pokemon(*id).hp() > 0)
            .flat_map(|holder| {
                effects::of(self, holder)
                    .into_iter()
                    .filter_map(move |(effect, hooks)| {
                        hooks.ally_after_use_item.map(|hook| (holder, effect, hook))
                    })
            })
            .collect();
        found.sort_by_key(|(holder, ..)| -self.state.pokemon(*holder).recorded_speed());
        if let [first, second, ..] = found.as_slice()
            && self.state.pokemon(first.0).recorded_speed()
                == self.state.pokemon(second.0).recorded_speed()
        {
            self.stop_later(StepError::Unported(Cow::Borrowed(
                "a speed tie between effects that act after an item is used",
            )));
            return;
        }
        for (holder, effect, hook) in found {
            if effects::still_has(self, holder, effect) {
                self.trace_handler(effect, Holding::Pokemon(holder), Handler::AllyAfterUseItem);
                hook(self, holder, user);
            }
        }
    }

    /// Gives a Pokémon's item to another, as Symbiosis does with Showdown's `takeItem` and
    /// `setItem`, and says whether it did. The item then starts on its new holder, as it
    /// would if its holder came in. It isn't given if a Mega Stone either Pokémon could
    /// Mega Evolve with (`onTakeItem`), or if the Pokémon getting it has no HP or isn't
    /// on the field. In the last two cases Showdown has already taken the item, so the
    /// giver keeps it with its state emptied.
    pub(crate) fn give_item(&mut self, giver: PokemonId, receiver: PokemonId) -> bool {
        let Some(item) = self.state.pokemon(giver).item() else {
            return false;
        };
        if self.mega_stone_of(item, giver) {
            return false;
        }
        self.forget_item_order(giver);
        let getting = self.state.pokemon(receiver);
        if self.mega_stone_of(item, receiver)
            || getting.hp() == 0
            || self.state.position(receiver).is_none()
        {
            return false;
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
            if let Err(error) = (start.run)(self, receiver) {
                self.stop_later(error);
            }
        }
        true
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
