//! Forewarn: as its holder comes in, it names the strongest move among the foes on the
//! field: `-activate|p1a: Musharna|ability: Forewarn|Close Combat|[of] p2a: Machamp`.
//! It's Showdown's `onStart`, run with the other abilities that act then.
//!
//! A move's strength is its base power, with Showdown's exceptions: 150 for a move that
//! knocks out in one hit, 120 for Counter, Mirror Coat and Metal Burst, and 80 for an
//! attack whose power isn't fixed, as Low Kick's isn't. A status move has none, so
//! Forewarn says nothing when no foe has an attack.
//!
//! Showdown picks at random among the strongest: it lists each move with its user, foes
//! from the left and each foe's moves in order, and samples the list, by the roll named
//! after the holder, `t3:p1a:forewarn:move`. The answer is the move, as the harness gives
//! it, so two foes with the same strongest move make one answer twice as likely. The
//! number drawn tells which of them it names, as in Showdown, but a caller who sets the
//! answer by name gets the first.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::{
    AbilityId, Arg, Effect, EffectMoment, LineKind, Moment, MoveId, Pick, PokemonId, Question,
    RollId, RollValue,
};
use ps_data::MoveCategory;

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let forewarn = Effect::Ability(AbilityId::new("forewarn").expect("an ability"));
            let mut strongest: Vec<(MoveId, PokemonId)> = Vec::new();
            let mut power = 1;
            for foe in battle.foes(holder) {
                for slot in battle.state.pokemon(foe).moves() {
                    let this = warning_power(battle, slot.id);
                    if this > power {
                        strongest.clear();
                        power = this;
                    }
                    if this == power {
                        strongest.push((slot.id, foe));
                    }
                }
            }
            let Some(position) = battle.state.position(holder) else {
                return Ok(());
            };
            if strongest.is_empty() {
                return Ok(());
            }
            let effect = forewarn.name();
            let name = RollId {
                turn: battle.state.turn(),
                moment: Moment::Effect(EffectMoment {
                    user: position,
                    effect,
                    target: None,
                    hit: None,
                    stage: None,
                }),
                occurrence: battle.count_use(position, effect),
                question: Question::Move,
            };
            let list: Vec<RollValue> = strongest
                .iter()
                .map(|(id, _)| RollValue::Pick(Pick::Move(*id)))
                .collect();
            let (id, foe) = strongest[battle.dice.sample_place(name, &list)?];
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::KindedEffect(forewarn),
                Arg::BareEffect(Effect::Move(id)),
                Arg::of(battle.pokemon_arg(foe)),
            ];
            battle.add(LineKind::Activate, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// How strong Forewarn counts a move: 0 for a status move.
fn warning_power(battle: &Battle<'_>, id: MoveId) -> u32 {
    let data = battle.patch.moves[id.as_str()];
    if data.ohko.is_some() {
        return 150;
    }
    if matches!(id.as_str(), "counter" | "metalburst" | "mirrorcoat") {
        return 120;
    }
    match data.base_power {
        1 => 80,
        0 if data.category != MoveCategory::Status => 80,
        power => power,
    }
}
