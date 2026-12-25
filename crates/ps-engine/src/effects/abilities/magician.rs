//! Magician: once its holder has used an attack, it takes the item of a Pokémon the
//! attack reached, if it holds none of its own.
//!
//! Showdown's `onAfterMoveSecondarySelf` (`after_move_secondary_self.rs`), so not after
//! a move whose side effects Sheer Force took away, nor once its holder has fainted. It
//! does nothing if its holder holds an item or used up a gem for the move, as Thief
//! checks ([`can_steal`]), or for Fling, which isn't ported. Showdown also skips it for a
//! holder marked to switch out by an effect such as Emergency Exit, but that can't be a
//! Pokémon with Magician that holds no item; U-turn's mark isn't that one.
//!
//! It goes through the Pokémon the attack reached (Showdown's `hitTargets`), even one
//! that fainted or whose substitute took the hit, fastest first by the Speed recorded
//! for each, other than its holder. Each time it sorts them, it names the sort after the
//! holder and the ability, `t3:p1a:magician:effect-order`, which rolls only for a tie.
//! From each in turn, it takes the item for its holder (`item_transfer.rs`), so that
//! Pokémon's effects are asked, as Sticky Hold keeps it, saying so, and Unburden starts.
//! Unlike Thief, it doesn't then ask the item itself. If its holder gets the item, it
//! says `-item|p1a: Delphox|Leftovers|[from] ability: Magician|[of] p2b: Mudsdale` and
//! stops; otherwise the item goes straight back, and it tries the next.

use crate::after_move_secondary_self::{AfterMoveSecondarySelf, Used};
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::item_transfer::Taken;
use crate::moves::thief::can_steal;
use crate::speed::{Precedence, Ranked};
use crate::{
    AbilityId, Arg, Effect, EffectMoment, LineKind, Moment, PokemonId, Question, StepError,
};

pub(super) const HOOKS: Hooks = Hooks {
    after_move_secondary_self: Some(AfterMoveSecondarySelf {
        priority: 0,
        run: take,
    }),
    ..Hooks::NONE
};

fn take(battle: &mut Battle<'_>, holder: PokemonId, used: &Used<'_>) -> Result<(), StepError> {
    if !can_steal(battle, holder) || used.usable.id.as_str() == "fling" {
        return Ok(());
    }
    let Some(position) = battle.state.position(holder) else {
        return Ok(());
    };
    let magician = Effect::Ability(AbilityId::new("magician").expect("an ability"));
    let moment = Moment::Effect(EffectMoment {
        user: position,
        effect: magician.name(),
        target: None,
        hit: None,
        stage: None,
    });
    let name = battle.count_at(moment, Question::EffectOrder);
    let ranked = used
        .targets
        .iter()
        .filter_map(|&target| {
            let speed = battle.state.pokemon(target).recorded_speed();
            let at = battle.state.position(target)?;
            Some(Ranked::new(Precedence::speed(speed), at))
        })
        .collect();
    for at in battle.speed_sort(ranked, name)? {
        let Some(target) = battle.state.at(at) else {
            continue;
        };
        if target == holder {
            continue;
        }
        let Taken::Took(item) = battle.take_item(target, holder)? else {
            continue;
        };
        if !battle.set_item(holder, item)? {
            battle.put_item_back(target, item);
            continue;
        }
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Effect(Effect::Item(item)),
            Arg::from_effect(magician),
            Arg::of(battle.pokemon_arg(target)),
        ];
        battle.add(LineKind::Item, args);
        return Ok(());
    }
    Ok(())
}
