//! The berries that halve a hit of one type, such as Occa Berry for Fire: eaten as the
//! final modifiers to damage are worked out (`damage.rs`), if the hit is super
//! effective, or for Chilan Berry if it's Normal. The berry says it weakened the hit
//! after it's eaten, and halves the damage. They work the same way, so they share this
//! file.
//!
//! None is eaten for a hit on its holder's substitute, unless the move goes through it
//! (`moves/substitute.rs`).

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::{Hit, Landed};
use crate::effects::{Hooks, ModifierResult, ModifyDamage};
use crate::trace::Bearer;
use crate::{Arg, Effect, ItemId, LineKind, Tag, TypeName};

/// Each berry, and the type of hit it halves.
const BERRIES: [(&str, TypeName); 18] = [
    ("babiriberry", TypeName::Steel),
    ("chartiberry", TypeName::Rock),
    ("chilanberry", TypeName::Normal),
    ("chopleberry", TypeName::Fighting),
    ("cobaberry", TypeName::Flying),
    ("colburberry", TypeName::Dark),
    ("habanberry", TypeName::Dragon),
    ("kasibberry", TypeName::Ghost),
    ("kebiaberry", TypeName::Poison),
    ("occaberry", TypeName::Fire),
    ("passhoberry", TypeName::Water),
    ("payapaberry", TypeName::Psychic),
    ("rindoberry", TypeName::Grass),
    ("roseliberry", TypeName::Fairy),
    ("shucaberry", TypeName::Ground),
    ("tangaberry", TypeName::Bug),
    ("wacanberry", TypeName::Electric),
    ("yacheberry", TypeName::Ice),
];

/// Whether an item is one of these berries, which Ripen notes being eaten.
pub(crate) fn halves_a_hit(id: ItemId) -> bool {
    BERRIES.iter().any(|(berry, _)| *berry == id.as_str())
}

/// What a berry does, or `None` if it isn't one of these.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    BERRIES
        .iter()
        .any(|(berry, _)| *berry == id)
        .then_some(HOOKS)
}

const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: weaken,
    }),
    ..Hooks::NONE
};

fn weaken(
    battle: &mut Battle<'_>,
    holder: Bearer,
    hit: &Hit<'_>,
    landed: Landed,
) -> ModifierResult {
    let Some(holder) = holder.pokemon() else {
        return Ok(None);
    };
    let Some(berry) = battle.state.pokemon(holder).item() else {
        return Ok(None);
    };
    let Some(&(_, kind)) = BERRIES.iter().find(|(id, _)| *id == berry.as_str()) else {
        return Ok(None);
    };
    // A hit on its holder's substitute doesn't eat it.
    let behind = crate::moves::substitute::hits_substitute(battle, hit.usable, hit.user, holder);
    let weakens = !behind
        && hit.kind() == Some(kind)
        && (kind == TypeName::Normal || landed.effectiveness > 0);
    if !weakens || !battle.eat_item(holder) {
        return Ok(None);
    }
    battle.use_up_item(holder)?;
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Item(berry)),
        Arg::Tag(Tag::Weaken, None),
    ];
    battle.add(LineKind::EndItem, args);
    Ok(Some(Modifier::HALF))
}

#[cfg(test)]
mod tests {
    use super::BERRIES;

    #[test]
    fn each_berry_is_an_item_whose_natural_gift_is_its_type() {
        for (id, kind) in BERRIES {
            let item = crate::ItemId::new(id).unwrap_or_else(|| panic!("{id} isn't an item"));
            let data = &ps_data::data().items[item.as_str()];
            let gift = data[0].data.natural_gift.as_ref().map(|g| g.r#type);
            assert_eq!(gift, Some(kind), "{id}");
        }
    }
}
