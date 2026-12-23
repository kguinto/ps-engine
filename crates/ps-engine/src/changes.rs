//! The ways effects change a battle: HP, PP, stat stages, status, items, abilities,
//! weather and terrain.
//!
//! Effects never change the state themselves; they call these, which change it and write
//! the log lines, as Showdown's `damage`, `heal`, `setStatus`, `useItem`, `setAbility`,
//! `setWeather` and `setTerrain` do. Stats are changed in `stat_changes.rs`, where
//! effects such as Clear Body are asked first. Showdown also asks other effects whether
//! each of these changes may happen, and tells them afterwards. Of the effects the
//! engine has ported, Endure, Sturdy, Rock Head and Focus Sash answer for damage, and
//! Unnerve for eating a berry; a battle stops before one that isn't ported can come in
//! (`effects.rs`). Electric Terrain does answer whether a status may start, but only to
//! stop sleep.
//!
//! Some are only the change itself, with no line of their own, such as [`Battle::set_hp`]:
//! their callers write the line. Weather and terrain, like every condition, start
//! through `conditions/lifecycle.rs`; states that Showdown numbers are numbered as
//! `numbering.rs` says. Each change is recorded
//! in the step's trace (`trace.rs`). The engine's own bookkeeping between turns, in
//! `next_turn.rs`, doesn't come through here.

use std::borrow::Cow;

use ps_data::AbilityFlag;

use crate::Handler;
use crate::battle::Battle;
use crate::conditions::{ConditionKind, Endure, Status, Terrain, Weather};
use crate::effects;
use crate::id::status_condition;
use crate::modifier::Modifier;
use crate::trace::Holding;
use crate::type_chart;
use crate::{
    AbilityId, Arg, Change, Effect, ItemId, LineKind, MoveId, PokemonId, Question, StatusId,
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

/// How long weather and terrain last, unless their setter holds the item that makes
/// them last longer.
const TURNS: u8 = 5;
const LONGER_TURNS: u8 = 8;

/// What heals a Pokémon, as a heal's line names it.
#[derive(Clone, Copy)]
pub(crate) enum HealedBy {
    /// A move, ability or item: `[from] item: Sitrus Berry`.
    Effect(Effect),
    /// A move's condition, which Showdown names as the move alone: `[from] Ingrain`.
    MoveCondition(MoveId),
}

impl From<Effect> for HealedBy {
    fn from(effect: Effect) -> Self {
        Self::Effect(effect)
    }
}

impl Battle<'_> {
    /// The foes of a Pokémon that are on the field and haven't fainted, from the left.
    pub(crate) fn foes(&self, pokemon: PokemonId) -> Vec<PokemonId> {
        self.state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side != pokemon.side && self.state.pokemon(*id).hp() > 0)
            .collect()
    }

    /// Takes HP from a Pokémon, as Showdown's `damage`, writes the `-damage` line, and
    /// returns the HP it took. `cause` is what caused it and who, if it wasn't a move:
    /// `[from] Recoil`, or `[from] ability: Rough Skin|[of] p2a: Garchomp` when it came
    /// from someone else or from an ability. The Pokémon's effects can change it first
    /// (`onDamage`): Sturdy and Focus Sash leave 1 HP, and Rock Head stops recoil, with
    /// no line. A Pokémon it takes the last of the HP of is queued to faint (`faint.rs`).
    pub(crate) fn damage(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: Option<(Effect, PokemonId)>,
    ) -> u32 {
        // Showdown writes the line even for no damage, but takes none from a Pokémon
        // with no HP left.
        if self.state.pokemon(target).hp() == 0 {
            return 0;
        }
        let Some(amount) = self.damage_event(target, amount, cause.map(|(effect, _)| effect))
        else {
            return 0;
        };
        let pokemon = self.state.pokemon(target);
        let dealt = amount.min(u32::from(pokemon.hp()));
        let hp = u16::try_from(u32::from(pokemon.hp()) - dealt).expect("it's less than it had");
        self.set_hp(target, hp);
        if hp == 0 {
            self.queue_faint(target);
        }
        let mut args = vec![
            Arg::Pokemon(self.pokemon_ref(target)),
            Arg::Hp(self.hp_info(target)),
        ];
        if let Some((effect, source)) = cause {
            args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))));
            if source != target || matches!(effect, Effect::Ability(_)) {
                let of = Arg::Pokemon(self.pokemon_ref(source));
                args.push(Arg::Tag(Tag::Of, Some(Box::new(of))));
            }
        }
        self.add_with_hp(target, LineKind::Damage, args);
        dealt
    }

    /// The damage a Pokémon's effects let through, as Showdown's `Damage` event, by
    /// priority, or `None` if one lets none through. Damage that isn't 0 is at least 1
    /// before and after.
    fn damage_event(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: Option<Effect>,
    ) -> Option<u32> {
        let at_least_one = |amount: u32| if amount == 0 { 0 } else { amount.max(1) };
        let mut amount = at_least_one(amount);
        let mut hooks: Vec<_> = effects::of(self, target)
            .into_iter()
            .filter_map(|(effect, hooks)| hooks.damage.map(|hook| (effect, hook)))
            .collect();
        // Endure's condition answers too, at priority -10.
        let endure = self
            .state
            .pokemon(target)
            .volatiles()
            .get::<Endure>()
            .is_some();
        if endure {
            hooks.push((crate::moves::endure::effect(), crate::moves::endure::DAMAGE));
        }
        hooks.sort_by_key(|(_, hook)| -hook.priority);
        for (effect, hook) in hooks {
            let condition = endure && effect == crate::moves::endure::effect();
            if condition || effects::still_has(self, target, effect) {
                self.trace_handler(effect, Holding::Pokemon(target), Handler::Damage);
                amount = (hook.run)(self, target, amount, cause)?;
            }
        }
        Some(at_least_one(amount))
    }

    /// Gives a Pokémon HP, as Showdown's `heal`, and writes the `-heal` line, returning
    /// the HP it gave. `cause` is what heals and who it's from: the line names it, and
    /// who it's from if that's someone else. Nothing is healed at full HP or with none
    /// left. Showdown rounds a share down, but heals at least 1 for a share that isn't 0;
    /// the caller does that.
    pub(crate) fn heal(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: (impl Into<HealedBy>, PokemonId),
    ) -> u32 {
        let (by, source) = (cause.0.into(), cause.1);
        let pokemon = self.state.pokemon(target);
        let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
        // Ripen doubles what a berry heals, as Showdown's `TryHeal` event.
        let ripen = AbilityId::new("ripen").expect("an ability");
        let berry = matches!(by, HealedBy::Effect(Effect::Item(item))
            if self.patch.items[item.as_str()].is_berry == Some(true));
        let amount = if berry && pokemon.ability() == ripen {
            Modifier::DOUBLE.apply(amount)
        } else {
            amount
        };
        if amount == 0 || hp == 0 || hp >= max || self.state.position(target).is_none() {
            return 0;
        }
        let healed = (hp + amount).min(max);
        self.set_hp(
            target,
            u16::try_from(healed).expect("it's at most the maximum"),
        );
        let from = match by {
            HealedBy::Effect(effect) => Arg::Effect(effect),
            HealedBy::MoveCondition(id) => Arg::MoveCondition(id),
        };
        let mut args = vec![
            Arg::Pokemon(self.pokemon_ref(target)),
            Arg::Hp(self.hp_info(target)),
            Arg::Tag(Tag::From, Some(Box::new(from))),
        ];
        if source != target {
            let of = Arg::Pokemon(self.pokemon_ref(source));
            args.push(Arg::Tag(Tag::Of, Some(Box::new(of))));
        }
        self.add_with_hp(target, LineKind::Heal, args);
        healed - hp
    }

    /// Hurts a Pokémon by an effect of someone else's, such as Rough Skin.
    pub(crate) fn damage_by(
        &mut self,
        target: PokemonId,
        amount: u16,
        effect: Effect,
        source: PokemonId,
    ) {
        self.damage(target, u32::from(amount), Some((effect, source)));
    }

    /// Gives a Pokémon the status a move's data names, such as Thunder Wave's
    /// paralysis, as Showdown's `trySetStatus`, and says whether it did. It fails if
    /// the Pokémon already has a status: Showdown names the status if it's the same
    /// one, and otherwise says the user's move failed. A Pokémon whose type can't have
    /// the status is immune.
    ///
    /// Safeguard on its side stops a status from someone else, saying so
    /// (`moves/safeguard.rs`).
    ///
    /// The line that starts the status is the same for every status but sleep and
    /// freeze, which moves can't give yet (`moves.rs`).
    ///
    /// # Errors
    ///
    /// If something unported would decide it, as Infiltrator against Safeguard.
    pub(crate) fn set_status_by_move(
        &mut self,
        target: PokemonId,
        status: StatusId,
        user: PokemonId,
    ) -> Result<bool, StepError> {
        let pokemon = self.state.pokemon(target);
        if pokemon.hp() == 0 || self.state.position(target).is_none() {
            return Ok(false);
        }
        let text = |status| Arg::Text(status_condition(status).as_str().into());
        if let Some(now) = pokemon.status() {
            if now == status {
                let args = vec![Arg::Pokemon(self.pokemon_ref(target)), text(now)];
                self.add(LineKind::Fail, args);
            } else {
                self.add(LineKind::Fail, vec![Arg::Pokemon(self.pokemon_ref(user))]);
                self.attr_last_move(Tag::Still, None);
            }
            return Ok(false);
        }
        if type_chart::immune_to_status(status, pokemon.types()) {
            self.add(
                LineKind::Immune,
                vec![Arg::Pokemon(self.pokemon_ref(target))],
            );
            return Ok(false);
        }
        // Safeguard on its side stops a status from someone else, and says so.
        if crate::moves::safeguard::stops(self, target, user)? {
            let safeguard = Effect::Move(MoveId::new("safeguard").expect("a move"));
            let args = vec![
                Arg::Pokemon(self.pokemon_ref(target)),
                Arg::Effect(safeguard),
            ];
            self.add(LineKind::Activate, args);
            return Ok(false);
        }
        self.set_status(target, status);
        let args = vec![Arg::Pokemon(self.pokemon_ref(target)), text(status)];
        self.add(LineKind::Status, args);
        Ok(true)
    }

    /// Gives a Pokémon a status from a move's side effect, as Showdown's `trySetStatus`
    /// for one: nothing is said if it already has a status, or its type can't have
    /// this one. Only paralysis is ported; the caller stops before any other.
    pub(crate) fn set_status_by_side_effect(&mut self, target: PokemonId, status: StatusId) {
        let pokemon = self.state.pokemon(target);
        if pokemon.hp() == 0
            || self.state.position(target).is_none()
            || pokemon.status().is_some()
            || type_chart::immune_to_status(status, pokemon.types())
        {
            return;
        }
        self.set_status(target, status);
        let text = Arg::Text(status_condition(status).as_str().into());
        let args = vec![Arg::Pokemon(self.pokemon_ref(target)), text];
        self.add(LineKind::Status, args);
    }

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

    /// Gives a Pokémon a status, with no line.
    fn set_status(&mut self, pokemon: PokemonId, status: StatusId) {
        let started = Status::starting(status).expect("only statuses the engine plays are set");
        self.number_status(pokemon);
        self.state.pokemon_mut(pokemon).set_status(started);
        self.trace_change(|battle| Change::Status {
            pokemon: battle.pokemon_ref(pokemon),
            status,
        });
    }

    /// Sets a Pokémon's HP, with no line.
    pub(crate) fn set_hp(&mut self, pokemon: PokemonId, to: u16) {
        let from = self.state.pokemon(pokemon).hp();
        self.state.pokemon_mut(pokemon).set_hp(to);
        if from == to {
            return;
        }
        self.trace_change(|battle| Change::Hp {
            pokemon: battle.pokemon_ref(pokemon),
            from,
            to,
        });
    }

    /// Sets the PP of one of a Pokémon's moves, with no line.
    pub(crate) fn set_pp(&mut self, pokemon: PokemonId, id: MoveId, to: u8) {
        let slot = self
            .state
            .pokemon_mut(pokemon)
            .moves_mut()
            .iter_mut()
            .find(|slot| slot.id == id)
            .expect("only a move the Pokémon has");
        let from = slot.pp;
        slot.pp = to;
        if from == to {
            return;
        }
        self.trace_change(|battle| Change::Pp {
            pokemon: battle.pokemon_ref(pokemon),
            id,
            from,
            to,
        });
    }

    /// Takes a Pokémon's item away once it's been used, after [`Battle::use_item`] and
    /// the item's own effect.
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
    }

    /// Sets the weather, as Showdown's `setWeather` for weather from an ability or a
    /// move, and says whether it did: not if the same weather is already there.
    pub(crate) fn set_weather(
        &mut self,
        weather: Weather,
        source: PokemonId,
        effect: Effect,
    ) -> bool {
        if self.state.field.weather_is(weather) {
            return false;
        }
        let rock = match weather {
            Weather::RainDance => "damprock",
            Weather::SunnyDay => "heatrock",
            Weather::Sandstorm => "smoothrock",
            Weather::Snowscape => "icyrock",
        };
        let turns = self.lasting(source, rock);
        self.start_weather(weather, turns);
        let args = self.started_by(Arg::Effect(weather.effect()), source, effect);
        self.add(LineKind::Weather, args);
        // Showdown runs `WeatherChange` on everyone on the field. Nothing ported reacts.
        let name = self.count_moment(Question::WeatherOrder);
        self.trace_field_ties(name);
        true
    }

    /// Gives a Pokémon another Pokémon's ability through an ability of its own, as Trace
    /// does, with Showdown's `setAbility`. Its new ability then starts: only what it does
    /// when its holder comes in runs (Showdown's `Start`), not what it does when anyone
    /// does. One that acts at `Update` acts at the next one. Nothing happens if it has fainted, or either ability can't be
    /// suppressed. Showdown also ends the old ability, which none that can be replaced
    /// this way has code for.
    ///
    /// # Errors
    ///
    /// If the new ability isn't ported.
    pub(crate) fn set_ability(
        &mut self,
        pokemon: PokemonId,
        ability: AbilityId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<(), StepError> {
        let old = self.state.pokemon(pokemon).ability();
        let cant_suppress = |id: AbilityId| {
            self.patch.abilities[id.as_str()]
                .flags
                .contains(&AbilityFlag::Cantsuppress)
        };
        if self.state.pokemon(pokemon).hp() == 0 || cant_suppress(ability) || cant_suppress(old) {
            return Ok(());
        }
        let Some(hooks) = effects::ability(ability) else {
            let name = &self.patch.abilities[ability.as_str()].name;
            return Err(StepError::Unported(Cow::Owned(format!("ability: {name}"))));
        };
        let args = vec![
            Arg::Pokemon(self.pokemon_ref(pokemon)),
            Arg::Effect(Effect::Ability(ability)),
            Arg::Effect(Effect::Ability(old)),
            Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))),
            Arg::Tag(
                Tag::Of,
                Some(Box::new(Arg::Pokemon(self.pokemon_ref(source)))),
            ),
        ];
        self.add(LineKind::Ability, args);
        self.state.pokemon_mut(pokemon).set_ability(ability);
        self.number_ability(pokemon);
        self.trace_change(|battle| Change::Ability {
            pokemon: battle.pokemon_ref(pokemon),
            from: old,
            to: ability,
        });
        match hooks.switch_in {
            Some(start) => {
                let effect = Effect::Ability(ability);
                self.trace_handler(effect, Holding::Pokemon(pokemon), Handler::Start);
                (start.run)(self, pokemon)
            }
            None => Ok(()),
        }
    }

    /// Sets the terrain, as Showdown's `setTerrain` for terrain from an ability.
    pub(crate) fn set_terrain(&mut self, terrain: Terrain, source: PokemonId, effect: Effect) {
        if self.state.field.terrain_is(terrain) {
            return;
        }
        let turns = self.lasting(source, "terrainextender");
        self.start_terrain(terrain, turns);
        let args = self.started_by(Arg::Effect(terrain.effect()), source, effect);
        self.add(LineKind::FieldStart, args);
        // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
        let name = self.count_moment(Question::TerrainOrder);
        self.trace_field_ties(name);
    }

    fn lasting(&self, source: PokemonId, item: &str) -> u8 {
        let holds = self.state.pokemon(source).item() == ItemId::new(item);
        if holds { LONGER_TURNS } else { TURNS }
    }

    /// A field effect's line, saying which ability started it and whose it was.
    fn started_by(&self, what: Arg, source: PokemonId, effect: Effect) -> Vec<Arg> {
        let mut args = vec![what];
        if matches!(effect, Effect::Ability(_)) {
            args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))));
            args.push(Arg::Tag(
                Tag::Of,
                Some(Box::new(Arg::Pokemon(self.pokemon_ref(source)))),
            ));
        }
        args
    }
}
