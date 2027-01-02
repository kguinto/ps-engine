//! The end of a turn, once every action has been taken: Showdown's `residual` action and
//! its `Residual` event.
//!
//! Showdown gathers every effect that acts then, and runs them in steps by their
//! `onResidualOrder`, then by the recorded speed of their holders, then by kind. The
//! engine has these: the weather (step 1), Future Sight landing (step 3,
//! `moves/futuresight.rs`), Grassy Terrain healing each Pokémon (step 5), Ingrain (step
//! 7), toxic poison (step 9), burn (step 10), Magnet Rise's condition (step 18), Throat
//! Chop's condition (step 22), Perish Song's count (step 24), Tailwind and Safeguard on
//! each side (step 26), Trick Room then the terrain (step 27), Speed Boost (step 28),
//! White Herb (step 29), and last a step with no number: conditions on a Pokémon that
//! last a set number of turns, such as Helping Hand's, which have no order of their own,
//! with any other condition that has none. That step goes by Speed like the others, with
//! its own roll, `t3:end:effect-order`, for ties. Weather, Tailwind, Trick
//! Room, terrain and those conditions count down first, and end instead of acting when
//! they run out. Tailwind on both sides is tied, as sides have no Speed, and goes by the
//! step's roll as Pokémon do, each side by its first position. Where a holder has more
//! than one effect in a step, as a side with Reflect and Light Screen, the roll orders
//! effects rather than positions.
//!
//! Each step that has effects in it is a moment for rolls, `t3:end-28:effect-order`,
//! counted once when the effects are gathered, whether or not they're tied. The weather
//! then makes every Pokémon on the field react to it, which is the same step's second
//! moment (`end-1#2`), and checks for waiting effects, its third.
//!
//! Pokémon knocked out by an effect faint once it's done (`faint.rs`), and if that wins
//! the battle, the end of the turn stops there, without its `upkeep` line. Showdown tells
//! of knockouts only after an effect that acted, not after one that ran out or was
//! passed over, so Pokémon that Perish Song's end knocks out wait for the next effect
//! that acts, or for after `upkeep`. The check for waiting effects (`Update`) that
//! follows the end of the turn comes only after those faints (`turn.rs`), so a Pokémon
//! knocked out then isn't in it.
//!
//! An ability or item is gathered even while its holder ignores it, and asked whether it
//! acts only when its turn comes, as Showdown does: so an item ignored in Magic Room's
//! last turn takes its place in the order, and acts once the room has ended in step 27.
//!
//! Conditions on the field, a side or a slot come in with their steps from their own
//! hooks (`conditions.rs`); this counts down those that last a number of turns, through
//! `conditions/lifecycle.rs`, then runs what they do if they're still there. What the
//! weather and terrain do is in `conditions/weather.rs` and `conditions/terrain.rs`.

mod residual_order;

use crate::battle::Battle;
use crate::conditions::{At, ConditionKind, ConditionResidual, terrain};
use crate::effects::{self, Residual};
use crate::trace::Bearer;
use crate::{Effect, Handler, LineKind, Moment, PokemonId, Position, Question, StepError};

/// An effect that acts at the end of the turn.
#[derive(Clone, Copy)]
enum Waiting {
    /// A condition on the field, a side, a slot, or a Pokémon that does something then.
    Condition {
        at: At,
        residual: ConditionResidual,
        effect: Effect,
    },
    Effect {
        holder: PokemonId,
        position: Position,
        effect: Effect,
        residual: Residual,
    },
    /// A condition on a Pokémon that runs out, and does nothing else then. None of those
    /// the engine has say anything when they end.
    Lasting {
        holder: PokemonId,
        id: &'static str,
        effect: Effect,
    },
    /// A condition on the field acting on one Pokémon, as Grassy Terrain heals each
    /// (Showdown's `onResidual` on a field condition, run for everyone on the field).
    OnPokemon {
        holder: PokemonId,
        position: Position,
        effect: Effect,
        residual: Residual,
    },
}

impl Waiting {
    /// Its step, or `None` for the last, unnumbered one.
    const fn step(self) -> Option<u8> {
        match self {
            Self::Condition { residual, .. } => residual.order,
            Self::Effect { residual, .. } | Self::OnPokemon { residual, .. } => {
                Some(residual.order)
            }
            Self::Lasting { .. } => None,
        }
    }
}

/// Runs the end of the turn, up to the `upkeep` line.
pub(crate) fn run(battle: &mut Battle<'_>) -> Result<(), StepError> {
    battle.moment = Moment::End;
    battle.add(LineKind::Spacer, Vec::new());
    battle.update_speed()?;
    let speeds = residual_order::Speeds::take(&battle.state);
    let waiting = gather(battle);

    // Each step is counted once, as the effects are gathered.
    // The unnumbered step comes last, as Showdown sorts a handler without an order after
    // every one with an order: a condition that only runs out is still there if a
    // knockout before it ends the battle.
    let mut steps: Vec<Option<u8>> = waiting.iter().map(|w| w.step()).collect();
    steps.sort_unstable_by_key(|step| (step.is_none(), *step));
    steps.dedup();
    let mut names = Vec::new();
    for step in steps {
        battle.moment = moment(step);
        names.push((step, battle.count_moment(Question::EffectOrder)));
    }

    for (step, name) in names {
        battle.moment = moment(step);
        let here: Vec<Waiting> = waiting
            .iter()
            .copied()
            .filter(|w| w.step() == step)
            .collect();
        for w in residual_order::order(battle, &speeds, here, name)? {
            // Showdown tells of knockouts after each effect that acted, and stops if the
            // battle is won.
            if act(battle, w)? == Acted::Ran {
                battle.resolve_faints(true, false)?;
            }
            if battle.state.ended() {
                return Ok(());
            }
        }
    }

    battle.moment = Moment::End;
    battle.add(LineKind::Upkeep, Vec::new());
    Ok(())
}

const fn moment(step: Option<u8>) -> Moment {
    match step {
        Some(step) => Moment::EndStep(step),
        None => Moment::End,
    }
}

fn gather(battle: &Battle<'_>) -> Vec<Waiting> {
    let mut waiting: Vec<Waiting> = battle
        .residual_conditions()
        .into_iter()
        .filter_map(|(at, residual)| {
            let effect = battle.condition_effect(at)?;
            Some(Waiting::Condition {
                at,
                residual,
                effect,
            })
        })
        .collect();
    for (position, holder) in battle.state.active() {
        if battle.state.pokemon(holder).hp() == 0 {
            continue;
        }
        if let Some((effect, residual)) = terrain::on_pokemon(battle) {
            waiting.push(Waiting::OnPokemon {
                holder,
                position,
                effect,
                residual,
            });
        }
        let pokemon = battle.state.pokemon(holder);
        let status = pokemon
            .status_condition()
            .and_then(|status| Some((status.effect(), status.residual()?)));
        if let Some((effect, residual)) = status {
            waiting.push(Waiting::Effect {
                holder,
                position,
                effect,
                residual,
            });
        }
        // Showdown finds a Pokémon's conditions before its ability and item.
        let acting = battle.residual_volatiles(holder);
        for &(at, residual) in &acting {
            if let Some(effect) = battle.condition_effect(at) {
                waiting.push(Waiting::Condition {
                    at,
                    residual,
                    effect,
                });
            }
        }
        // Showdown finds an ability or item it ignores too, as in Magic Room's last turn,
        // and asks whether it acts only as its turn comes.
        for (effect, hooks) in effects::of_even_ignored(battle, holder) {
            if let Some(residual) = hooks.residual {
                waiting.push(Waiting::Effect {
                    holder,
                    position,
                    effect,
                    residual,
                });
            }
        }
        for state in battle.state.pokemon(holder).volatiles().iter() {
            let id = state.condition().id();
            let acts = acting.iter().any(|(at, _)| *at == At::Volatile(holder, id));
            if state.duration().is_some() && !acts {
                waiting.push(Waiting::Lasting {
                    holder,
                    id,
                    effect: state.condition().effect(),
                });
            }
        }
    }
    waiting
}

/// What came of an effect's turn, which decides whether knockouts are told after it, as
/// Showdown's `fieldEvent` tells them only after an effect that acted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Acted {
    /// It acted, counted down, or was passed over as its holder ignores it now.
    Ran,
    /// It ran out, and its end ran instead.
    RanOut,
    /// It was gone, or its holder had fainted, so it was passed over.
    Skipped,
}

fn act(battle: &mut Battle<'_>, waiting: Waiting) -> Result<Acted, StepError> {
    match waiting {
        Waiting::Condition {
            at,
            residual,
            effect,
        } => {
            // A terrain or weather that has replaced the one listed, as a Pokémon taking
            // Psychic Surge by Receiver at the end of the turn sets, is passed over: Showdown
            // checks its handler's state is still the field's.
            if battle.condition_effect(at) != Some(effect) {
                return Ok(Acted::Skipped);
            }
            let handler = match at {
                At::Weather | At::Terrain | At::PseudoWeather(_) => Handler::FieldResidual,
                At::Side(..) => Handler::SideResidual,
                At::Slot(..) | At::Volatile(..) => Handler::Residual,
            };
            battle.trace_handler(effect, at.bearer(), handler);
            if let Some(error) = residual.unported.and_then(|unported| unported(battle)) {
                return Err(error);
            }
            if !battle.count_down(at)? {
                // A terrain running out changes the terrain, which effects react to.
                if at == At::Terrain {
                    battle.terrain_changed()?;
                }
                return Ok(Acted::RanOut);
            }
            if let Some(run) = residual.run {
                run(battle, at.bearer())?;
            }
            Ok(Acted::Ran)
        }
        Waiting::Effect {
            holder,
            effect,
            residual,
            ..
        } => {
            if !effects::still_has(battle, holder, effect) {
                return Ok(Acted::Skipped);
            }
            // One its holder ignores now does nothing, but Showdown's `singleEvent` is
            // still called for it, and knockouts are told after it.
            if !effects::still_acts(battle, holder, effect, Handler::Residual) {
                return Ok(Acted::Ran);
            }
            battle.trace_handler(effect, Bearer::Pokemon(holder), Handler::Residual);
            (residual.run)(battle, holder)?;
            Ok(Acted::Ran)
        }
        Waiting::Lasting { holder, id, .. } => {
            Ok(if battle.count_down(At::Volatile(holder, id))? {
                Acted::Ran
            } else {
                Acted::RanOut
            })
        }
        Waiting::OnPokemon {
            holder,
            effect,
            residual,
            ..
        } => {
            // The terrain may have changed since, or its holder fainted.
            if battle.condition_effect(At::Terrain) != Some(effect) || battle.fainted(holder) {
                return Ok(Acted::Skipped);
            }
            // Showdown runs it for a Pokémon waiting to faint, but healing one does
            // nothing.
            if battle.state.pokemon(holder).hp() > 0 {
                battle.trace_handler(effect, Bearer::Field, Handler::Residual);
                (residual.run)(battle, holder)?;
            }
            Ok(Acted::Ran)
        }
    }
}
