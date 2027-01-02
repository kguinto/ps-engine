//! Red Card: once an attack is done with its holder, the holder uses it up and the
//! attacker is forced out, as Roar would.
//!
//! It's Showdown's `onAfterMoveSecondary`, with no priority, run by the event runner
//! once the attack is done (`after_move_secondary.rs`). It acts only for another
//! Pokémon's attack, while both have HP, the attacker is active (Showdown's `isActive`,
//! so not a Future Sight user that Revival Blessing brought back, while it waits in its
//! slot to switch back in) with someone to bring in, and neither is already being
//! forced out (Showdown's `forceSwitchFlag`).
//! The card is used up first, naming the attacker:
//! `-enditem|p2a: Milotic|Red Card|[of] p1a: Flygon`. So it's used up even when the
//! attacker's effects then keep it in, as Suction Cups or Ingrain do (Showdown's
//! `DragOut` event, `drag.rs`).
//!
//! The attacker is dragged out once the action is over, as a move forces out its
//! target, with a Pokémon picked at random from its side (`drag.rs`). When Future Sight
//! hits the holder, that's once the end of the turn is over. The roll is named
//! after the card's holder and the attacker: `t3:p2a:redcard:p1a:dragged-in`. A
//! U-turn user dragged out this way doesn't switch out again (`self_switch.rs`).

use crate::after_move_secondary::AfterMoveSecondary;
use crate::battle::Battle;
use crate::drag;
use crate::effects::Hooks;
use crate::moves::Usable;
use crate::{Effect, EffectMoment, ItemId, PokemonId, RollTarget, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    after_move_secondary: Some(AfterMoveSecondary {
        priority: 0,
        run: show,
    }),
    ..Hooks::NONE
};

fn show(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    usable: &Usable,
    _: u32,
) -> Result<(), StepError> {
    let has_hp = |id: PokemonId| battle.state.pokemon(id).hp() > 0;
    if user == holder
        || !has_hp(user)
        || !has_hp(holder)
        || usable.category == ps_data::MoveCategory::Status
    {
        return Ok(());
    }
    // A Future Sight user revived by Revival Blessing and waiting in its slot to
    // switch back in has HP and a slot, but isn't active, so the card stays.
    if !battle.is_active(user) {
        return Ok(());
    }
    let (Some(holder_at), Some(user_at)) =
        (battle.state.position(holder), battle.state.position(user))
    else {
        return Ok(());
    };
    if !battle.can_bring_in(user.side) || battle.forced_out(user) || battle.forced_out(holder) {
        return Ok(());
    }
    if !battle.use_item_against(holder, user) {
        return Ok(());
    }
    battle.use_up_item(holder)?;
    let card = Effect::Item(ItemId::new("redcard").expect("an item")).name();
    let occurrence = battle.count_use(holder_at, card);
    let moment = EffectMoment {
        user: holder_at,
        effect: card,
        target: Some(RollTarget::Position(user_at)),
        hit: None,
        stage: None,
    };
    let name = drag::roll_name(battle, moment, occurrence);
    battle.force_out(holder, user, name).map(|_| ())
}
