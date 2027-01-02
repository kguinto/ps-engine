//! Perish Song: every Pokémon on the field, its user too, faints at the end of the
//! third turn after this one, unless it leaves the field first.
//!
//! It's aimed at the whole field, and its code is the field's `onHitField`. It goes
//! through the Pokémon on the field that haven't fainted, in the order of the field. One
//! out of reach in the middle of a two-turn move, such as Bounce, dodges it, unless No
//! Guard lets it through, written `-miss|p1a: Gengar|p2a: Noivern` (Showdown's
//! `Invulnerability` event, `invulnerability.rs`).
//! One the move is stopped at as it's about to hit (the `TryHit` event, `try_hit.rs`:
//! Psychic Terrain against a Perish Song sped up by Prankster, or the Pokémon's abilities
//! and items) is passed over, as is one already counting down. It asks with the type it's
//! being used with, so a Perish Song that Liquid Voice made Water is stopped by a foe's
//! Water Absorb, which heals it. Showdown's Soundproof would stop it this way, and isn't
//! ported. Each of the rest gets the condition, with
//! `-start|p1a: Gengar|perish3|[silent]`; Showdown writes that line even if something
//! stops the condition starting, which nothing the engine has does. Then, if any got it,
//! `-fieldactivate|move: Perish Song` once. It fails if no one got it, dodged it or
//! stopped it.
//!
//! The condition lasts 4 turns. It counts down in step 24 of the end of the turn, by its
//! holder's recorded speed (`end_of_turn.rs`), saying the turns left as it does:
//! `-start|p1a: Gengar|perish2`. When it runs out it says `perish0` and its holder
//! faints, as Showdown's `faint`: straight to 0 HP, queued to faint with no line yet.
//! Showdown doesn't tell of knockouts after a condition ends, so every Pokémon whose
//! count ran out that turn faints together, after `upkeep`, in the order they ran out,
//! and when that empties both sides the last of them decides the winner (`faint.rs`).
//! Baton Pass passes the condition on, as Showdown has no `noCopy` for it.
//!
//! It also holds the state struct [`PerishSong`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::invulnerability;
use crate::moves::HitOutcome;
use crate::moves::in_use;
use crate::trace::Bearer;
use crate::try_hit;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag};
use serde::{Deserialize, Serialize};

/// How many turns it lasts.
const TURNS: u8 = 4;

fn id() -> MoveId {
    MoveId::new("perishsong").expect("Perish Song is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let perish_song = in_use(battle, id())?;
        let mut worked = false;
        let mut started = false;
        for (_, pokemon) in battle.state.active() {
            if battle.fainted(pokemon) {
                continue;
            }
            if invulnerability::dodges(battle, perish_song.id, user, pokemon)? {
                let args = vec![battle.pokemon_arg(user), battle.pokemon_arg(pokemon)];
                battle.add(LineKind::Miss, args);
                worked = true;
                continue;
            }
            if try_hit::stops(battle, &perish_song, user, pokemon)? {
                worked = true;
                continue;
            }
            if has(battle, pokemon) {
                continue;
            }
            let refused = battle
                .volatile_refused(pokemon, "perishsong", user, Effect::Move(id()))?
                .is_some();
            if !refused {
                battle.start_volatile(pokemon, Volatile::PerishSong(PerishSong {}), Some(TURNS));
            }
            count(battle, pokemon, TURNS - 1, true);
            worked = true;
            started = true;
        }
        if started {
            battle.add(
                LineKind::FieldActivate,
                vec![Arg::Effect(Effect::Move(id()))],
            );
        }
        Ok(HitOutcome::from(worked))
    },
};

/// What the condition does: it lasts 4 turns, counted down in step 24 of the end of the
/// turn, saying how many are left, and makes its holder faint when it runs out.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(24),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                let left = battle
                    .state
                    .pokemon(holder)
                    .volatiles()
                    .entry::<PerishSong>()
                    .and_then(crate::conditions::EffectState::duration)
                    .expect("it's still counting down");
                count(battle, holder, left, false);
            }
            Ok(())
        }),
        unported: None,
    }),
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            count(battle, holder, 0, false);
            battle.set_hp(holder, 0);
            battle.queue_faint(holder, None, false);
        }
    }),
    no_copy: false,
    visibility: Visibility::Log,
};

/// Says how many turns a Pokémon has left: `-start|p1a: Gengar|perish2`.
fn count(battle: &mut Battle<'_>, pokemon: PokemonId, left: u8, silent: bool) {
    let mut args = vec![
        battle.pokemon_arg(pokemon),
        Arg::Text(format!("perish{left}").into()),
    ];
    if silent {
        args.push(Arg::Tag(Tag::Silent, None));
    }
    battle.add(LineKind::VolatileStart, args);
}

/// Whether a Pokémon is counting down from Perish Song.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<PerishSong>()
        .is_some()
}

/// Perish Song's count's state: none of its own, as the turns left are the condition's
/// duration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PerishSong {}
