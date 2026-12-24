//! Perish Song: every Pokémon on the field, its user too, faints at the end of the
//! third turn after this one, unless it leaves the field first.
//!
//! It's aimed at the whole field, and its code is the field's `onHitField`. It goes
//! through the Pokémon on the field that haven't fainted, in the order of the field. A
//! Pokémon whose abilities or items stop the move as it's about to hit (Showdown's
//! `TryHit` event, `hit_steps.rs`) is passed over, as one already counting down is.
//! Showdown's Soundproof would stop it this way, and isn't ported. Each of the rest gets
//! the condition, with `-start|p1a: Gengar|perish3|[silent]`; Showdown writes that line
//! even if something stops the condition starting, which nothing the engine has does.
//! Then, if any got it, `-fieldactivate|move: Perish Song` once. It fails if no one got
//! it and no one stopped it. Showdown first asks each Pokémon whether it's out of reach
//! (the `Invulnerability` event), which only a move that takes its user off the field
//! for a turn, such as Fly, answers, and none is ported.
//!
//! The condition lasts 4 turns. It counts down in step 24 of the end of the turn, by its
//! holder's recorded speed (`end_of_turn.rs`), saying the turns left as it does:
//! `-start|p1a: Gengar|perish2`. When it runs out it says `perish0` and its holder
//! faints, as Showdown's `faint`: straight to 0 HP, queued to faint with no line yet.
//! Showdown doesn't tell of knockouts after a condition ends, so every Pokémon whose
//! count ran out that turn faints together, after `upkeep`, in the order they ran out,
//! and when that empties both sides the last of them decides the winner (`faint.rs`).
//! Baton Pass passes the condition on, as Showdown has no `noCopy` for it.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, PerishSong, Volatile};
use crate::hit_steps::try_hit_effects;
use crate::moves::usable;
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag};

/// How many turns it lasts.
const TURNS: u8 = 4;

fn id() -> MoveId {
    MoveId::new("perishsong").expect("Perish Song is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let perish_song = usable(battle, id())?;
        let mut worked = false;
        let mut started = false;
        for (_, pokemon) in battle.state.active() {
            if battle.fainted(pokemon) {
                continue;
            }
            if !try_hit_effects(battle, &perish_song, user, pokemon)? {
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
        Ok(worked)
    },
};

/// What the condition does: it lasts 4 turns, counted down in step 24 of the end of the
/// turn, saying how many are left, and makes its holder faint when it runs out.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(24),
        sub_order: 2,
        run: Some(|battle, holding| {
            if let Holding::Pokemon(holder) = holding {
                let left = battle
                    .state
                    .pokemon(holder)
                    .volatiles()
                    .entry::<PerishSong>()
                    .and_then(crate::EffectState::duration)
                    .expect("it's still counting down");
                count(battle, holder, left, false);
            }
            Ok(())
        }),
        unported: None,
    }),
    end: Some(|battle, holding, _| {
        if let Holding::Pokemon(holder) = holding {
            count(battle, holder, 0, false);
            battle.set_hp(holder, 0);
            battle.queue_faint(holder);
        }
    }),
    no_copy: false,
    drag_out: None,
};

/// Says how many turns a Pokémon has left: `-start|p1a: Gengar|perish2`.
fn count(battle: &mut Battle<'_>, pokemon: PokemonId, left: u8, silent: bool) {
    let mut args = vec![
        Arg::Pokemon(battle.pokemon_ref(pokemon)),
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
