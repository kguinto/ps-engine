//! Trick Room: for 5 turns, slower Pokémon move first.
//!
//! It's an effect on the whole field. Champions makes Speed negative under it when
//! ordering moves and effects (`speed.rs`). Using it again while it's there ends it
//! instead. It counts down in step 27 of the end of the turn, before terrain.

use super::MoveHooks;
use crate::{Arg, Effect, LineKind, MoveId, Tag};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let id = MoveId::new("trickroom").expect("Trick Room is a move");
        let effect = Arg::Effect(Effect::Move(id));
        if battle.state.field.remove(&id).is_some() {
            battle.add(LineKind::FieldEnd, vec![effect]);
            return Ok(true);
        }
        battle.state.field.insert(id, TURNS);
        let of = Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(user)))),
        );
        battle.add(LineKind::FieldStart, vec![effect, of]);
        Ok(true)
    },
};
