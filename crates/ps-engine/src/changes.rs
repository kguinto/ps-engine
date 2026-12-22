//! The ways effects change a battle: HP, stat stages, items, abilities, weather and
//! terrain.
//!
//! Effects never change the state themselves; they call these, which change it and
//! write the log lines, as Showdown's `damage`, `heal`, `boost`, `useItem`,
//! `setAbility`, `setWeather` and `setTerrain` do. Showdown also asks other effects
//! first whether each change may happen, and tells them afterwards. No effect the
//! engine has ported answers either, and a battle stops before one that isn't ported
//! can come in (`effects.rs`), so there's nothing to ask yet.

use std::borrow::Cow;

use ps_data::AbilityFlag;

use crate::battle::Battle;
use crate::effects;
use crate::state::Lasting;
use crate::{
    AbilityId, Arg, BoostStat, ConditionId, Effect, ItemId, LineKind, MoveId, PokemonId, Question,
    StepError, Tag,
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
    /// ported.
    ///
    /// # Errors
    ///
    /// If it knocks the Pokémon out, since fainting isn't ported.
    pub(crate) fn damage(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: Option<(Effect, PokemonId)>,
    ) -> Result<(), StepError> {
        let pokemon = self.state.pokemon(target);
        // Showdown writes the line even for no damage.
        if pokemon.hp() == 0 {
            return Ok(());
        }
        let Some(hp) = u32::from(pokemon.hp())
            .checked_sub(amount)
            .filter(|&hp| hp > 0)
        else {
            // The line is never written: fainting stops the battle first.
            return Err(StepError::Unported(Cow::Borrowed("fainting")));
        };
        let hp = u16::try_from(hp).expect("it's less than the HP it had");
        self.state.pokemon_mut(target).set_hp(hp);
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
        Ok(())
    }

    /// Hurts a Pokémon by an effect of someone else's, such as Rough Skin.
    ///
    /// # Errors
    ///
    /// If it knocks the Pokémon out.
    pub(crate) fn damage_by(
        &mut self,
        target: PokemonId,
        amount: u16,
        effect: Effect,
        source: PokemonId,
    ) -> Result<(), StepError> {
        self.damage(target, u32::from(amount), Some((effect, source)))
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
            let boosts = self.state.pokemon_mut(target).boosts_mut();
            let before = boosts.get(stat);
            let after = (before + change).clamp(-6, 6);
            boosts.set(stat, after);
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

    /// Sets the weather, as Showdown's `setWeather` for weather from an ability.
    pub(crate) fn set_weather(&mut self, weather: ConditionId, source: PokemonId, effect: Effect) {
        if self.state.weather.is_some_and(|now| now.id == weather) {
            return;
        }
        let rock = match weather.as_str() {
            "raindance" => "damprock",
            "sunnyday" => "heatrock",
            "sandstorm" => "smoothrock",
            "snowscape" => "icyrock",
            other => unreachable!("{other} isn't weather"),
        };
        let turns = self.lasting(source, rock);
        self.state.weather = Some(Lasting { id: weather, turns });
        let args = self.started_by(Arg::Effect(Effect::Condition(weather)), source, effect);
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
        match hooks.switch_in {
            Some(start) => (start.run)(self, pokemon),
            None => Ok(()),
        }
    }

    /// Sets the terrain, as Showdown's `setTerrain` for terrain from an ability.
    pub(crate) fn set_terrain(&mut self, terrain: MoveId, source: PokemonId, effect: Effect) {
        if self.state.terrain.is_some_and(|now| now.id == terrain) {
            return;
        }
        let turns = self.lasting(source, "terrainextender");
        self.state.terrain = Some(Lasting { id: terrain, turns });
        let args = self.started_by(Arg::Effect(Effect::Move(terrain)), source, effect);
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
