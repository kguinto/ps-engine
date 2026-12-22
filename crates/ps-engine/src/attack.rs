//! What an attack does once it's known to hit: Showdown's `hitStepMoveHitLoop` and
//! `spreadMoveHit`, for an attack that hits once.
//!
//! The damage is worked out (`damage.rs`) and dealt, writing a `-damage` line even when
//! it's 0, as Showdown does. A move that drains heals its user by a share of the damage.
//! Then the target's effects that react to being hurt act (Showdown's `DamagingHit`),
//! such as Rough Skin. Showdown then checks for effects waiting to act (`Update`); of
//! those, only Sitrus Berry could act, so the battle stops where it would. Last, a move
//! with recoil hurts its user by a share of the damage, after any Pokémon the hit knocked
//! out has fainted (`faint.rs`).

use crate::battle::Battle;
use crate::damage::{self, Hit};
use crate::effects;
use crate::{Arg, ConditionId, Effect, ItemId, LineKind, PokemonId, StepError, Tag};

/// The hit of an attack on its target.
///
/// # Errors
///
/// If a roll can't be made, or the hit needs something that isn't ported.
pub(crate) fn hit(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<(), StepError> {
    let dealt = damage::damage(battle, hit)?;
    battle.damage(hit.target, dealt, None);
    let data = hit.usable.data;
    if let Some((numerator, denominator)) = data.drain
        && dealt > 0
    {
        // Showdown rounds to the nearest, halves up.
        let amount = (dealt * numerator * 2 + denominator) / (denominator * 2);
        drain(battle, hit.user, amount, hit.target);
    }

    // Effects of the target's that react to being hurt.
    for (effect, hooks) in effects::of(battle, hit.target) {
        if let Some(react) = hooks.damaging_hit
            && effects::still_has(battle, hit.target, effect)
        {
            react(battle, hit.target, hit)?;
        }
    }
    update(battle)?;
    // The hit's knockouts are told now, before recoil. The battle is only checked for a
    // win here if the user has fainted too.
    let user_fainted = battle.state.pokemon(hit.user).hp() == 0;
    battle.resolve_faints(user_fainted, false);

    if let Some((numerator, denominator)) = data.recoil
        && dealt > 0
    {
        let amount = ((dealt * numerator * 2 + denominator) / (denominator * 2)).max(1);
        let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
        battle.damage(hit.user, amount, Some((recoil, hit.user)));
    }
    Ok(())
}

/// Heals the user of a draining move, as Showdown's `heal` for `drain`: by at least 1,
/// unless the share is 0, and not at full HP.
fn drain(battle: &mut Battle<'_>, user: PokemonId, amount: u32, target: PokemonId) {
    let pokemon = battle.state.pokemon(user);
    let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
    if amount == 0 || hp == 0 || hp >= max {
        return;
    }
    let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
    battle.state.pokemon_mut(user).set_hp(healed);
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Hp(battle.hp_info(user)),
        Arg::Tag(Tag::From, Some(Box::new(Arg::Text("drain".into())))),
        Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(target)))),
        ),
    ];
    battle.add_with_hp(user, LineKind::Heal, args);
}

/// Showdown's check for effects waiting to act after a hit (`Update`). Of the effects the
/// engine allows, only Sitrus Berry acts then, once its holder is down to half its HP.
/// An effect ported later with an `onUpdate` (see `effects-with-code.txt` for those
/// Showdown has code for) has to be added here.
fn update(battle: &Battle<'_>) -> Result<(), StepError> {
    let sitrus = ItemId::new("sitrusberry").expect("an item");
    for (_, id) in battle.state.active() {
        let pokemon = battle.state.pokemon(id);
        // A Pokémon out of HP can't eat it.
        if pokemon.item() == Some(sitrus)
            && pokemon.hp() > 0
            && pokemon.hp() <= pokemon.stats().hp / 2
        {
            return Err(StepError::Unported("item: Sitrus Berry".into()));
        }
    }
    Ok(())
}
