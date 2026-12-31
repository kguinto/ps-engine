//! Giving a Pokémon another ability mid-battle: Showdown's `setAbility`, and its
//! `skillSwap`, which swaps two Pokémon's abilities at once.
//!
//! `setAbility` does nothing to a Pokémon with no HP left, and nothing if either the new
//! ability or the one it has can't be suppressed (`cantsuppress`, as Disguise). Showdown
//! then asks the `SetAbility` event, which only the item Ability Shield answers, and
//! Champions doesn't have it. Otherwise the old ability ends (`ability_end.rs`), the new
//! one takes its place with its state made anew and numbered (`numbering.rs`), the log
//! says so, and the new ability starts: only what it does when its holder comes in runs
//! (Showdown's `Start`), not what it does when anyone does. One that acts at `Update`
//! acts at the next one. The line is `-ability|p2a: Snorlax|Simple|Honey Gather|[from]
//! move: Simple Beam`, with `[of]` the Pokémon it came from when there is one, except
//! for Mummy's, which says `-activate|p1a: Cofagrigus|ability: Mummy|p2a:
//! Machamp|[ability] Guts`. Moves and abilities check their own refusals first, such as
//! Role Play's `failroleplay`.
//!
//! `skillSwap` fails if either Pokémon has fainted, or either ability can't be swapped
//! (`failskillswap`). The log says `-activate|p1a: Alakazam|Skill Swap|Drought|Honey
//! Gather|[of] p2a: Torkoal`, naming the abilities only between foes; between allies
//! they're left blank, and Showdown adds a hint saying why, though not the Showdown each
//! patch before 2026.6.17 is checked against. Both old abilities end, the user's first,
//! both new ones are set, and both start, the target's first. Two Pokémon with the same
//! ability still swap, as only older generations stop that.
//!
//! A new ability doesn't start while its holder is under Gastro Acid, unless it can't be
//! suppressed (`suppressed_abilities.rs`), as Showdown's `singleEvent` leaves out a
//! suppressed ability's handlers, but the old one's end runs anyway. Giving a Pokémon an
//! ability the engine hasn't ported stops the battle. Showdown also marks the Pokémon
//! for its endless-battle check (`volatileStaleness`), which Champions doesn't use.

use std::borrow::Cow;

use ps_data::AbilityFlag;

use crate::Handler;
use crate::battle::Battle;
use crate::effects;
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, LineKind, PatchId, PokemonId, StepError, Tag};

/// The first patch whose Showdown adds a hint to Skill Swap between allies.
const ALLY_SWAP_HINT_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

impl Battle<'_> {
    /// Gives a Pokémon an ability, as Showdown's `setAbility`, caused by `effect`, from
    /// `source` if it came from another Pokémon. Says whether it did: not if the Pokémon
    /// has no HP left, or either ability can't be suppressed.
    ///
    /// # Errors
    ///
    /// If the new ability isn't ported, or its start returns one.
    pub(crate) fn set_ability(
        &mut self,
        pokemon: PokemonId,
        ability: AbilityId,
        source: Option<PokemonId>,
        effect: Effect,
    ) -> Result<bool, StepError> {
        let old = self.state.pokemon(pokemon).ability();
        if self.state.pokemon(pokemon).hp() == 0
            || self.ability_has(ability, AbilityFlag::Cantsuppress)
            || self.ability_has(old, AbilityFlag::Cantsuppress)
        {
            return Ok(false);
        }
        self.check_ported(ability)?;
        self.end_ability(pokemon)?;
        self.write_ability(pokemon, ability);
        self.number_ability(pokemon);
        let is_mummy = matches!(effect, Effect::Ability(id) if id.as_str() == "mummy");
        let args = match source {
            Some(source) if is_mummy => vec![
                self.pokemon_arg(source),
                Arg::Effect(effect),
                self.pokemon_arg(pokemon),
                Arg::Tag(
                    Tag::Ability,
                    Some(Box::new(Arg::BareEffect(Effect::Ability(old)))),
                ),
            ],
            _ => {
                let mut args = vec![
                    self.pokemon_arg(pokemon),
                    Arg::Effect(Effect::Ability(ability)),
                    Arg::Effect(Effect::Ability(old)),
                    Arg::from_effect(effect),
                ];
                if let Some(source) = source {
                    args.push(Arg::of(self.pokemon_arg(source)));
                }
                args
            }
        };
        let kind = if is_mummy {
            LineKind::Activate
        } else {
            LineKind::Ability
        };
        self.add(kind, args);
        self.start_ability(pokemon)?;
        Ok(true)
    }

    /// Swaps the abilities of a move's user and its target, as Showdown's `skillSwap`, for
    /// Skill Swap and Wandering Spirit. Says whether it did: not if either has fainted, or
    /// either ability can't be swapped.
    ///
    /// # Errors
    ///
    /// If a new ability's start returns one.
    pub(crate) fn skill_swap(
        &mut self,
        user: PokemonId,
        target: PokemonId,
    ) -> Result<bool, StepError> {
        if self.fainted(user) || self.fainted(target) {
            return Ok(false);
        }
        let mine = self.state.pokemon(user).ability();
        let yours = self.state.pokemon(target).ability();
        if self.ability_has(mine, AbilityFlag::Failskillswap)
            || self.ability_has(yours, AbilityFlag::Failskillswap)
        {
            return Ok(false);
        }
        let allies = user.side == target.side;
        let named = |id: AbilityId| {
            if allies {
                Arg::Text(Cow::Borrowed(""))
            } else {
                Arg::Effect(Effect::Ability(id))
            }
        };
        let args = vec![
            self.pokemon_arg(user),
            Arg::Text(Cow::Borrowed("Skill Swap")),
            named(yours),
            named(mine),
            Arg::of(self.pokemon_arg(target)),
        ];
        self.add(LineKind::Activate, args);
        if allies && self.state.patch() >= ALLY_SWAP_HINT_FROM {
            let hint = "Skill Swap does not announce the abilities of the Pokémon when used \
                        between allies.";
            self.add(LineKind::Hint, vec![Arg::Text(Cow::Borrowed(hint))]);
        }
        self.end_ability(user)?;
        self.end_ability(target)?;
        self.write_ability(user, yours);
        self.write_ability(target, mine);
        self.number_ability(user);
        self.number_ability(target);
        self.start_ability(target)?;
        self.start_ability(user)?;
        Ok(true)
    }

    /// Starts a Pokémon's ability, which it has just been given, as Showdown's
    /// `singleEvent('Start')` for it: what it does when its holder comes in. Not while
    /// Gastro Acid suppresses it.
    ///
    /// # Errors
    ///
    /// If its start returns one.
    pub(crate) fn start_ability(&mut self, pokemon: PokemonId) -> Result<(), StepError> {
        let ability = self.state.pokemon(pokemon).ability();
        if self.ability_suppressed(pokemon) {
            return Ok(());
        }
        let start = effects::ability(ability).and_then(|hooks| hooks.start.or(hooks.switch_in));
        let Some(start) = start else {
            return Ok(());
        };
        let effect = Effect::Ability(ability);
        self.trace_handler(effect, Bearer::Pokemon(pokemon), Handler::Start);
        (start.run)(self, pokemon)
    }

    /// Whether an ability has one of Showdown's flags, such as `cantsuppress`.
    pub(crate) fn ability_has(&self, ability: AbilityId, flag: AbilityFlag) -> bool {
        self.patch.abilities[ability.as_str()].flags.contains(&flag)
    }

    /// Stops the battle if an ability a Pokémon is about to be given isn't ported.
    pub(crate) fn check_ported(&self, ability: AbilityId) -> Result<(), StepError> {
        if effects::ability(ability).is_some() {
            return Ok(());
        }
        let name = &self.patch.abilities[ability.as_str()].name;
        Err(StepError::Unported(Cow::Owned(format!("ability: {name}"))))
    }
}
