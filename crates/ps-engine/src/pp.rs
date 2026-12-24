//! What using a move costs in PP: one as it's used, and more for each foe's Pressure
//! once its `move` line is written (`use_move.rs`). Struggle costs none, nor does the
//! strike of a two-turn move, which Showdown uses as a locked move (`two_turn.rs`).

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::moves::{self, Usable};
use crate::{AbilityId, Arg, Effect, LineKind, MoveId, MoveTarget, PokemonId};

/// Takes another PP for each Pokémon the move is aimed at whose Pressure counts against
/// it, as Showdown's `DeductPP` event: a foe's, not an ally's. A move aimed at the whole
/// field counts its user's foes; one aimed at either side, none. Some moves, such as
/// those that strike later, name every foe in their data instead. A move with no target
/// left counts nobody.
pub(crate) fn pressure(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    targets: &[PokemonId],
) {
    // Struggle has no PP to take.
    if targets.is_empty() || moves::struggle::is(usable.id) {
        return;
    }
    let pressured: Vec<PokemonId> = if usable.data.flags.contains(&MoveFlag::Mustpressure) {
        battle.foes(user)
    } else {
        match usable.data.target {
            MoveTarget::All => battle.foes(user),
            MoveTarget::AllySide | MoveTarget::FoeSide => Vec::new(),
            _ => targets.to_vec(),
        }
    };
    let pressure = AbilityId::new("pressure").expect("an ability");
    let extra = pressured
        .iter()
        .filter(|&&id| id.side != user.side && battle.state.pokemon(id).ability() == pressure)
        .count();
    if extra == 0 {
        return;
    }
    let id = usable.id;
    let pp = battle
        .state
        .pokemon(user)
        .moves()
        .iter()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's")
        .pp;
    let extra = u8::try_from(extra).expect("at most a few foes");
    battle.set_pp(user, id, pp.saturating_sub(extra));
}

/// Takes a PP for the move, or says it can't be used if there's none left. The move
/// counts as used either way. Struggle isn't one of its user's moves, and takes none.
pub(crate) fn take(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if moves::struggle::is(id) {
        return true;
    }
    let slot = battle
        .state
        .pokemon_mut(user)
        .moves_mut()
        .iter_mut()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's");
    slot.used = true;
    let pp = slot.pp;
    if pp == 0 {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Text("nopp".into()),
            Arg::Effect(Effect::Move(id)),
        ];
        battle.add(LineKind::Cant, args);
        return false;
    }
    battle.set_pp(user, id, pp - 1);
    true
}
