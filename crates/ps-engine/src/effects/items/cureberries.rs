//! The berries that cure a status or confusion: Cheri, Chesto, Pecha, Rawst, Aspear,
//! Persim and Lum.
//!
//! Each is eaten whenever Showdown checks for waiting effects (`onUpdate`) and its holder
//! has what it cures: Cheri paralysis, Chesto sleep, Pecha poison or toxic poison, Rawst
//! a burn, Aspear freezing, Persim confusion, and Lum any status or confusion. Eating it
//! ([`Battle::eat_item`]) runs its `onEat`, which cures that: the status's
//! `-curestatus` line, or confusion's end, `-end|p1a: Snorlax|confusion`. A foe's Unnerve
//! stops it being eaten, silently. Lum is also eaten as soon as a status starts on its
//! holder (`onAfterSetStatus`, at priority -1, `after_set_status.rs`), after Synchronize
//! has passed the status on.
//!
//! Each status berry checks the status again as it's eaten, as Showdown's `onEat` does.
//! The status berries share one hook table, which finds the berry by its holder's item
//! to know when to eat it, and by the berry eaten to know what to cure, as a berry can
//! be eaten by a Pokémon that doesn't hold it, as Bug Bite's user does.

use crate::after_set_status::AfterSetStatus;
use crate::battle::Battle;
use crate::conditions::At;
use crate::effects::{Hook, Hooks};
use crate::{ItemId, PokemonId, StatusId};

/// The berries that cure a status, with the statuses each cures, by Showdown's id.
const STATUS_BERRIES: [(&str, &[StatusId]); 5] = [
    ("aspearberry", &[StatusId::Frz]),
    ("cheriberry", &[StatusId::Par]),
    ("chestoberry", &[StatusId::Slp]),
    ("pechaberry", &[StatusId::Psn, StatusId::Tox]),
    ("rawstberry", &[StatusId::Brn]),
];

/// What one of these berries does, or `None` if the item isn't one.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    match id {
        "lumberry" => Some(LUM),
        "persimberry" => Some(PERSIM),
        _ => STATUS_BERRIES
            .iter()
            .any(|(berry, _)| *berry == id)
            .then_some(STATUS),
    }
}

/// A berry that cures one status, which it looks up by its holder's item.
const STATUS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if let Some(item) = battle.state.pokemon(holder).item()
                && has_cured_status(battle, holder, item)
            {
                battle.eat_item(holder, holder)?;
            }
            Ok(())
        },
    }),
    eat: Some(|battle, eater, berry, _| {
        if has_cured_status(battle, eater, berry) {
            battle.cure_status(eater);
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// Persim Berry.
const PERSIM: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if confused(battle, holder) {
                battle.eat_item(holder, holder)?;
            }
            Ok(())
        },
    }),
    eat: Some(|battle, holder, _, _| {
        battle.end_condition(At::Volatile(holder, "confusion"));
        Ok(())
    }),
    ..Hooks::NONE
};

/// Lum Berry.
const LUM: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).status().is_some() || confused(battle, holder) {
                battle.eat_item(holder, holder)?;
            }
            Ok(())
        },
    }),
    after_set_status: Some(AfterSetStatus {
        priority: -1,
        run: |battle, holder, _| {
            battle.eat_item(holder, holder)?;
            Ok(())
        },
    }),
    eat: Some(|battle, holder, _, _| {
        battle.cure_status(holder);
        battle.end_condition(At::Volatile(holder, "confusion"));
        Ok(())
    }),
    ..Hooks::NONE
};

/// Whether a Pokémon has the status a berry cures.
fn has_cured_status(battle: &Battle<'_>, pokemon: PokemonId, berry: ItemId) -> bool {
    let Some(status) = battle.state.pokemon(pokemon).status() else {
        return false;
    };
    let item = berry;
    STATUS_BERRIES
        .iter()
        .any(|(berry, cures)| *berry == item.as_str() && cures.contains(&status))
}

fn confused(battle: &Battle<'_>, holder: PokemonId) -> bool {
    battle
        .state
        .pokemon(holder)
        .volatiles()
        .contains("confusion")
}
