//! Trick Room: for 5 turns, slower Pokémon move first.
//!
//! It's an effect on the whole field. Champions makes Speed negative under it when
//! ordering moves and effects (`speed.rs`). Using it again while it's there ends it
//! instead. It counts down in step 27 of the end of the turn, before terrain.

use super::MoveHooks;
use crate::trace::HolderId;
use crate::{Arg, Effect, LineKind, MoveId, Remaining, Tag};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let id = MoveId::new("trickroom").expect("Trick Room is a move");
        let name = Effect::Move(id).name();
        let effect = Arg::Effect(Effect::Move(id));
        if battle.state.field.contains_key(&id) {
            battle.set_condition(HolderId::Field, name, Remaining::Ended);
            battle.add(LineKind::FieldEnd, vec![effect]);
            return Ok(true);
        }
        battle.set_condition(HolderId::Field, name, Remaining::Turns(TURNS));
        let of = Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(user)))),
        );
        battle.add(LineKind::FieldStart, vec![effect, of]);
        Ok(true)
    },
};
