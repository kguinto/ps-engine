//! Not an ability: what the abilities that change their holder's stats when an attack
//! hurts it share, such as Justified and Stamina. Each is the ability's `onDamagingHit`,
//! run by the event runner (`one_hit.rs`), and the change goes through Showdown's boost
//! events (`stat_changes.rs`).

use crate::battle::Battle;
use crate::damage::Hit;
use crate::{AbilityId, BoostStat, Effect, PokemonId, StepError, TypeName};

/// The reaction of Justified, Rattled, Stamina, Thermal Exchange and Water Compaction to
/// being hurt by an attack: it changes its holder's stats if the attack is of one of
/// `kinds`, or of any type for `None`. The attacker causes the change, as Showdown's
/// `boost` takes it from the event, and the line shows the ability, named by `id`.
pub(super) fn raise_when_hit(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    kinds: Option<&[TypeName]>,
    changes: &[(BoostStat, i8)],
    id: &str,
) -> Result<(), StepError> {
    if kinds.is_some_and(|kinds| !hit.kind().is_some_and(|kind| kinds.contains(&kind))) {
        return Ok(());
    }
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    battle.boost(holder, changes, Some(hit.user), ability, false)?;
    Ok(())
}
