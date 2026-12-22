//! The ways effects change a battle: HP, PP, stat stages, status, items, abilities,
//! weather and terrain, and conditions on a Pokémon.
//!
//! Effects never change the state themselves; they call these, which change it and
//! write the log lines, as Showdown's `damage`, `heal`, `boost`, `setStatus`, `useItem`,
//! `setAbility`, `setWeather` and `setTerrain` do. Showdown also asks other effects first
//! whether each change may happen, and tells them afterwards. No effect the engine has
//! ported answers either, and a battle stops before one that isn't ported can come in
//! (`effects.rs`), so there's nothing to ask yet. Electric Terrain does answer whether
//! a status may start, but only to stop sleep.
//!
//! Some are only the change itself, with no line of their own, such as [`Battle::set_hp`]
//! and [`Battle::set_condition`]: their callers write the line. Weather and terrain, like
//! every condition on the field, a side or a slot, start through `conditions/lifecycle.rs`;
//! states that Showdown numbers are numbered as `numbering.rs` says. Each change is recorded
//! in the step's trace (`trace.rs`). The engine's own bookkeeping between turns, in
//! `next_turn.rs`, doesn't come through here.

use std::borrow::Cow;

use ps_data::AbilityFlag;

use crate::Handler;
use crate::battle::Battle;
use crate::conditions::{ConditionKind, Terrain, Weather};
use crate::effects;
use crate::id::status_condition;
use crate::trace::Holding;
use crate::type_chart;
use crate::{
    AbilityId, Arg, BoostStat, Change, Effect, EffectName, ItemId, LineKind, MoveId, PokemonId,
    Question, Remaining, StatusId, StepError, Tag,
};

/// How long weather and terrain last, unless their setter holds the item that makes
/// them last longer.
const TURNS: u8 = 5;
const LONGER_TURNS: u8 = 8;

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

    /// Takes HP from a Pokémon, as Showdown's `damage`, and writes the `-damage` line.
    /// `cause` is what caused it and who, if it wasn't a move: `[from] Recoil`, or
    /// `[from] ability: Rough Skin|[of] p2a: Garchomp` when it came from someone else
    /// or from an ability. Nothing can stop or change it: no effect that would is
    /// ported. A Pokémon it takes the last of the HP of is queued to faint (`faint.rs`).
    pub(crate) fn damage(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: Option<(Effect, PokemonId)>,
    ) {
        let pokemon = self.state.pokemon(target);
        // Showdown writes the line even for no damage.
        if pokemon.hp() == 0 {
            return;
        }
        let hp = u32::from(pokemon.hp()).saturating_sub(amount);
        let hp = u16::try_from(hp).expect("it's less than the HP it had");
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

    /// Raises or lowers stats, as Showdown's `boost`. `secondary` is for a change that
    /// comes with something else, such as Intimidate's, which says so even when the
    /// stat can't go any further.
    pub(crate) fn boost(
        &mut self,
        target: PokemonId,
        changes: &[(BoostStat, i8)],
        effect: Effect,
        secondary: bool,
    ) {
        if self.state.pokemon(target).hp() == 0 || self.state.position(target).is_none() {
            return;
        }
        let foe = target.side.foe();
        let foe_left = self
            .state
            .side(foe)
            .lineup()
            .iter()
            .any(|&index| self.state.pokemon(PokemonId { side: foe, index }).hp() > 0);
        if !foe_left {
            return;
        }
        // Whether the ability has been shown.
        let mut shown = secondary;
        for &(stat, change) in changes {
            let before = self.state.pokemon(target).boosts().get(stat);
            let after = (before + change).clamp(-6, 6);
            self.set_boost(target, stat, after);
            let by = after - before;
            let (kind, by) = if change < 0 || after == -6 {
                (LineKind::Unboost, -by)
            } else {
                (LineKind::Boost, by)
            };
            let line = |battle: &Self| {
                vec![
                    Arg::Pokemon(battle.pokemon_ref(target)),
                    Arg::Stat(stat),
                    Arg::Number(i32::from(by)),
                ]
            };
            if by != 0 {
                match effect {
                    Effect::Move(_) => self.add(kind, line(self)),
                    Effect::Item(_) => {
                        let mut args = line(self);
                        args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))));
                        self.add(kind, args);
                    }
                    Effect::Ability(_) | Effect::Condition(_) => {
                        if matches!(effect, Effect::Ability(_)) && !shown {
                            let args = vec![
                                Arg::Pokemon(self.pokemon_ref(target)),
                                Arg::Effect(effect),
                                Arg::Text("boost".into()),
                            ];
                            self.add(LineKind::Ability, args);
                            shown = true;
                        }
                        self.add(kind, line(self));
                    }
                }
            } else if matches!(effect, Effect::Ability(_)) == secondary {
                // Nothing changed. An ability's side effect still says so, and so does
                // any other change that isn't a side effect.
                self.add(kind, line(self));
            }
        }
    }

    /// Gives a Pokémon the status a move's data names, such as Thunder Wave's
    /// paralysis, as Showdown's `trySetStatus`, and says whether it did. It fails if
    /// the Pokémon already has a status: Showdown names the status if it's the same
    /// one, and otherwise says the user's move failed. A Pokémon whose type can't have
    /// the status is immune.
    ///
    /// The line that starts the status is the same for every status but sleep and
    /// freeze, which moves can't give yet (`moves.rs`).
    pub(crate) fn set_status_by_move(
        &mut self,
        target: PokemonId,
        status: StatusId,
        user: PokemonId,
    ) -> bool {
        let pokemon = self.state.pokemon(target);
        if pokemon.hp() == 0 || self.state.position(target).is_none() {
            return false;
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
            return false;
        }
        if type_chart::immune_to_status(status, pokemon.types()) {
            self.add(
                LineKind::Immune,
                vec![Arg::Pokemon(self.pokemon_ref(target))],
            );
            return false;
        }
        self.set_status(target, status);
        let args = vec![Arg::Pokemon(self.pokemon_ref(target)), text(status)];
        self.add(LineKind::Status, args);
        true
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
    /// can. The item's own effect comes next, then [`Pokemon::use_up_item`](crate::Pokemon).
    pub(crate) fn use_item(&mut self, holder: PokemonId) -> bool {
        let pokemon = self.state.pokemon(holder);
        let Some(item) = pokemon.item() else {
            return false;
        };
        if pokemon.hp() == 0 || self.state.position(holder).is_none() {
            return false;
        }
        let args = vec![
            Arg::Pokemon(self.pokemon_ref(holder)),
            Arg::Effect(Effect::Item(item)),
        ];
        self.add(LineKind::EndItem, args);
        true
    }

    /// Sets a stat stage, with no line.
    pub(crate) fn set_boost(&mut self, pokemon: PokemonId, stat: BoostStat, to: i8) {
        let boosts = self.state.pokemon_mut(pokemon).boosts_mut();
        let from = boosts.get(stat);
        boosts.set(stat, to);
        if from != to {
            self.trace_change(|battle| Change::Boost {
                pokemon: battle.pokemon_ref(pokemon),
                stat,
                from,
                to,
            });
        }
    }

    /// Gives a Pokémon a status, with no line.
    fn set_status(&mut self, pokemon: PokemonId, status: StatusId) {
        self.number_status(pokemon);
        self.state.pokemon_mut(pokemon).set_status(status);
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

    /// Starts a condition on a Pokémon, changes how long it has left, or ends it, with no
    /// line. One that starts is numbered as Showdown numbers it (`numbering.rs`).
    pub(crate) fn set_condition(&mut self, on: PokemonId, name: EffectName, left: Remaining) {
        let turns = match left {
            Remaining::Turns(turns) => Some(Some(turns)),
            Remaining::UntilEnded => Some(None),
            Remaining::Ended => None,
        };
        let starts = turns.is_some() && !self.state.pokemon(on).volatiles().contains_key(&name);
        if starts {
            self.number_volatile(on);
        }
        let volatiles = self.state.pokemon_mut(on).volatiles_mut();
        match turns {
            Some(turns) => volatiles.insert(name, turns),
            None => volatiles.remove(&name),
        };
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(Holding::Pokemon(on)),
            name,
            left,
        });
    }

    /// Sets the weather, as Showdown's `setWeather` for weather from an ability.
    pub(crate) fn set_weather(&mut self, weather: Weather, source: PokemonId, effect: Effect) {
        if self.state.field.weather_is(weather) {
            return;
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
        self.count_moment(Question::WeatherOrder);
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
        self.count_moment(Question::TerrainOrder);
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
