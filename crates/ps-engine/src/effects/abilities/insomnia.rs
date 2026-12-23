//! Insomnia: its holder can't fall asleep, or be made drowsy by Yawn.
//!
//! It refuses sleep (Showdown's `onSetStatus`), saying
//! `-immune|p2a: Snorlax|[from] ability: Insomnia` only when a status move such as Spore
//! tried, and refusing loudly. It refuses Yawn's drowsiness (`onTryAddVolatile`), always
//! saying so, and quietly (`status_guards.rs`). A holder that's asleep anyway, as one
//! that gained the ability while asleep would be, wakes at the next check for waiting
//! effects (`onUpdate`): `-activate|p2a: Snorlax|ability: Insomnia`, then its cure.
//! Rest checks for it itself (`moves/rest.rs`).
//!
//! Mold Breaker would get past it, but no ability that does is ported.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::set_status::move_status;
use crate::status_guards::{Attempt, Guard, Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StatusId, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).status() == Some(StatusId::Slp) {
                let args = vec![
                    Arg::Pokemon(battle.pokemon_ref(holder)),
                    Arg::Effect(insomnia()),
                ];
                battle.add(LineKind::Activate, args);
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    stop_starting: Some(Guard {
        refuses: |_, _, attempt| attempt.sleep_or_yawn(),
        refuse,
    }),
    ..Hooks::NONE
};

fn insomnia() -> Effect {
    Effect::Ability(AbilityId::new("insomnia").expect("an ability"))
}

fn refuse(battle: &mut Battle<'_>, holder: PokemonId, attempt: &Attempt) -> Refusal {
    let yawn = attempt.what == Starting::Volatile("yawn");
    if yawn || move_status(battle, attempt.effect).is_some() {
        let from = Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(insomnia()))));
        let args = vec![Arg::Pokemon(battle.pokemon_ref(holder)), from];
        battle.add(LineKind::Immune, args);
    }
    if yawn { Refusal::Quiet } else { Refusal::Loud }
}
