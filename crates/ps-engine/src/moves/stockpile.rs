//! Stockpile: its user stores up power, up to three times, each time raising its Defense
//! and Special Defense. Spit Up and Swallow use what it has stored (`moves/spitup.rs`,
//! `moves/swallow.rs`).
//!
//! It fails, `-fail|p1a: Swalot` with `[still]`, once its user has stored three times
//! (its own `onTry`). Otherwise the first use starts a condition on its user, and each
//! later one adds a layer to it (`onRestart`), saying how many it now has:
//! `-start|p1a: Swalot|stockpile2`. Then it raises its user's Defense and Special Defense
//! by a stage each, as its user's own change, which Contrary turns and Simple doubles
//! (`stat_changes.rs`). The condition notes each of the two stats that moved, whichever
//! way and however far, and not one that couldn't, as at +6.
//!
//! When it's used up, it lowers each stat by one stage for each time that stat moved,
//! as its user's own change again, then says `-end|p1a: Swalot|Stockpile` ([`use_up`]),
//! and if either stat didn't move every time, a `-hint` saying it counts each stat apart.
//! So with Simple a raise of 2 is taken back as a drop of 2, with Contrary a drop is
//! taken back as a raise, and a stat that was already at +6 doesn't drop. Nothing else
//! ends it while its user is on the field, and Baton Pass leaves it behind (`noCopy`).
//!
//! It also holds the state struct [`Stockpile`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;
use crate::{Arg, BoostStat, Effect, LineKind, MoveId, PokemonId, StepError};
use serde::{Deserialize, Serialize};

/// Its id, which its condition shares.
const ID: &str = "stockpile";

/// The most layers it can store.
const MOST: u8 = 3;

/// What Showdown says once it's used up, if a stat didn't move each time it was used.
const HINT: &str = "In Gen 7, Stockpile keeps track of how many times it successfully altered each stat individually.";

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Stockpile is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| (layers(battle, user) >= MOST).then_some(Refusal::Loud)),
    try_hit: None,
    hit: |battle, user, _| {
        let state = if let Some(&state) = battle.state.pokemon(user).volatiles().get::<Stockpile>()
        {
            let state = Stockpile {
                layers: state.layers + 1,
                ..state
            };
            battle.change_volatile(user, Volatile::Stockpile(state));
            state
        } else {
            if let Some(refusal) = battle.volatile_refused(user, ID, user, effect())? {
                return Ok(refusal.into());
            }
            let state = Stockpile {
                layers: 1,
                ..Stockpile::default()
            };
            battle.start_volatile(user, Volatile::Stockpile(state), None);
            state
        };
        let text = format!("stockpile{}", state.layers);
        battle.add_start(user, Arg::Text(text.into()));
        let before = *battle.state.pokemon(user).boosts();
        let changes = [(BoostStat::Def, 1), (BoostStat::Spd, 1)];
        battle.boost(user, &changes, Some(user), effect(), false)?;
        let after = *battle.state.pokemon(user).boosts();
        let moved = |stat| i8::from(before.get(stat) != after.get(stat));
        let state = Stockpile {
            def: state.def - moved(BoostStat::Def),
            spd: state.spd - moved(BoostStat::Spd),
            ..state
        };
        battle.change_volatile(user, Volatile::Stockpile(state));
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond what Spit Up and Swallow do with it: it lasts while its
/// holder is on the field, and Baton Pass leaves it behind.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// How many layers a Pokémon has stored: 0 without the condition.
pub(crate) fn layers(battle: &Battle<'_>, pokemon: PokemonId) -> u8 {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Stockpile>()
        .map_or(0, |state| state.layers)
}

/// Uses up what a Pokémon has stored, if it has any, as Showdown's
/// `removeVolatile('stockpile')`: the condition ends, then the stats it moved are moved
/// back, and it says so. A Pokémon with no HP left, as after Life Orb's recoil, keeps it.
///
/// # Errors
///
/// If an effect that may change the stat changes returns one.
pub(crate) fn use_up(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(&state) = battle.state.pokemon(holder).volatiles().get::<Stockpile>() else {
        return Ok(());
    };
    if !battle.remove_volatile(holder, ID) {
        return Ok(());
    }
    let changes: Vec<(BoostStat, i8)> = [(BoostStat::Def, state.def), (BoostStat::Spd, state.spd)]
        .into_iter()
        .filter(|&(_, stages)| stages != 0)
        .collect();
    if !changes.is_empty() {
        battle.boost(holder, &changes, Some(holder), effect(), false)?;
    }
    let args = vec![battle.pokemon_arg(holder), Arg::BareEffect(effect())];
    battle.add(LineKind::VolatileEnd, args);
    let all = -i8::try_from(state.layers).expect("at most 3 layers");
    if state.def != all || state.spd != all {
        battle.add(LineKind::Hint, vec![Arg::Text(HINT.into())]);
    }
    Ok(())
}

/// Stockpile's state, which Showdown keeps on its `effectState`: how many layers it has
/// stored, and how far to move each stat back when it's used up, which is minus the times
/// that stat moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Stockpile {
    /// The layers stored, from 1 to 3.
    pub layers: u8,
    /// The stages to move Defense by when it's used up: 0 or less.
    pub def: i8,
    /// The stages to move Special Defense by when it's used up: 0 or less.
    pub spd: i8,
}
