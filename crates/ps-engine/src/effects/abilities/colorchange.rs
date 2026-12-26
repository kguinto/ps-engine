//! Color Change: an attack that reaches its holder makes the holder the attack's type.
//!
//! Showdown's `onAfterMoveSecondary`, with no priority, run by the event runner once the
//! attack is done (`after_move_secondary.rs`), sets the holder's types to the attack's
//! type as it was used (`set_type.rs`) and says so:
//! `-start|p1a: Kecleon|typechange|Fire|[from] ability: Color Change`. It does nothing
//! once the holder has fainted or left the field, for a status move, for Struggle, which
//! is typeless, or if the holder has the type already, an added one included. Then, in
//! a battle with two Pokémon on each side, a holder in its side's second slot that's
//! still to use Curse this turn aims it at its partner (`curse_glitch.rs`).

use ps_data::MoveCategory;

use crate::after_move_secondary::AfterMoveSecondary;
use crate::curse_glitch;
use crate::effects::Hooks;
use crate::pokemon_types::PokemonType;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    after_move_secondary: Some(AfterMoveSecondary {
        priority: 0,
        run: |battle, holder, _, usable, _| {
            let pokemon = battle.state.pokemon(holder);
            if pokemon.hp() == 0
                || battle.state.position(holder).is_none()
                || usable.category == MoveCategory::Status
            {
                return Ok(());
            }
            let Some(kind) = usable.kind.filter(|kind| !pokemon.types().contains(kind)) else {
                return Ok(());
            };
            battle.set_type(holder, vec![PokemonType::Typed(kind)]);
            let effect = Effect::Ability(AbilityId::new("colorchange").expect("an ability"));
            battle.say_types(holder, Some(effect));
            curse_glitch::aim_at_partner(battle, holder);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
