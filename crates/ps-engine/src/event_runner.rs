//! The event runner: the one place that runs an event's handlers, as Showdown's
//! `runEvent` does.
//!
//! Every kind of effect gives one hook table for the moments it acts at
//! ([`Hooks`]): an ability, an item, a Pokémon's conditions, a side's conditions and the
//! field's. Each hook carries Showdown's priority for it, in the effect's own file. An
//! event's caller collects the handlers of the effects involved, as Showdown's
//! `findEventHandlers` does: [`on_pokemon`] for a Pokémon's conditions, ability and
//! item, its status and its slot's conditions, [`on_side`] for a side's conditions and
//! [`on_field`] for the field's (pseudo-weathers, weather and terrain), each picking its
//! event's hook out of every table. Each handler is called with its real holder (a
//! [`Bearer`]): a Pokémon, a slot, a side or the field. Which Pokémon's effects are
//! collected at all, by who is still on the field and who has HP left, is decided once,
//! in `event_holders.rs`. [`Battle::run_event`] does the rest.
//!
//! It puts the handlers in Showdown's order (`comparePriority`, [`Place`]): by order,
//! lowest first and none last; by priority, highest first; by their holders' recorded
//! speed, highest first, where a side or the field has 0; by sub-order, lowest first: 0
//! for a status and a terrain, 2 for a Pokémon's condition, 3 for a slot's, 4 for a
//! side's, 5 for the field's other conditions, 7 for an ability and 8 for an item; and
//! last by start order, which Showdown uses only for `SwitchIn` and `RedirectTarget`
//! and is 0 otherwise. Handlers still tied are put in order by the event's effect-order
//! roll, as Showdown shuffles them, never kept in the order they were found. Then each
//! runs in turn: a status its holder has lost since, an ability or item its holder
//! ignores now, or one whose holder has fainted, is passed over, each one that runs goes
//! in the trace, and a handler can end the event early, as Showdown's does by returning a
//! falsy value. An ability or item its holder has lost since still runs, as in Showdown
//! ([`effects::still_acts`]). Every handler can return an error, which stops the battle.
//!
//! An event in a hit names the roll for its ties after the hit, such as
//! `t3:p1a:earthquake:p2b:power-order`, and the `Damage` event after the Pokémon about
//! to lose HP and which time it is in the turn, such as `t3:hp-loss-p2a#2:effect-order`,
//! and the `DisableMove` event after the Pokémon whose moves are checked, such as
//! `t3:disable-move-p1a:effect-order`, and the `TryEatItem` event after the berry and
//! its eater, such as `t3:p2a:sitrusberry:try-eat-item:effect-order`, and the `TryHeal`
//! event after the Pokémon to be healed and what heals it, such as
//! `t3:p1a:drain:try-heal:effect-order`, and the `AfterUseItem` event after the item and its user, such as
//! `t3:p2a:airballoon:after-use-item:effect-order`, and the `BeforeMove` and
//! `MoveAborted` events after the use the move would be, such as
//! `t3:p1a:nastyplot:before-move:effect-order`, and the `TryMove`, `TryHitSide`,
//! `AfterMoveSecondary` and `AfterMove` events after the use, such as
//! `t3:p1a:explosion:try-move:effect-order`, `t3:p1a:healbell:try-hit-side:effect-order`,
//! `t3:p1a:matchagotcha:after-move-secondary:effect-order` and
//! `t3:p1a:bulletseed:after-move:effect-order`, and the `SetStatus` and
//! `TryAddVolatile` events after the Pokémon and what would start on it, such as
//! `t3:p2a:slp:set-status:effect-order`, and the `TryBoost` event after the Pokémon whose
//! stats change and what caused it, such as `t3:p2a:charm:try-boost:effect-order`, and the
//! `AfterBoost` event the same way, such as `t3:p2a:dragondance:after-boost:effect-order`,
//! and the `ModifySecondaries` event after the hit, such as
//! `t3:p1a:fakeout:p2a:secondaries-order`.
//! The harness gives Showdown's shuffle the same names (`names.ts`).
//! The roll's value names each tied handler by its holder's position and its effect. The
//! field's handlers have no position, and no Speed, so they only tie with each other: a
//! tie among the others is named whether or not the field has a handler too, and a tie
//! between two of the field's stops the battle, as the recordings can't name it, unless
//! its order can't change the battle (see below). No Champions battle reaches the
//! second: the only event in which two field conditions can tie has no roll name
//! (`settle_ties` says why).
//!
//! A few events, `Invulnerability` among them, Showdown sorts by order and priority alone,
//! with no shuffle, keeping tied handlers in the order they were found:
//! [`Battle::run_left_to_right_event`] runs those, with no roll. Showdown asks some of
//! them, such as `TryHit`, of all of a move's targets at once, with one list of every
//! target's handlers, sorted then by the target's index:
//! [`Battle::run_left_to_right_event_on_targets`] runs those.
//!
//! An event Showdown asks with `priorityEvent`, such as `LockMove` (`options/lock.rs`),
//! wants only the first handler's answer, and Showdown sorts its handlers without a
//! shuffle: [`first_answer`] gives that, with no roll and no trace. It's asked as a
//! request is made too, where there is only the state, so its handlers are collected
//! with [`conditions_on_pokemon`], [`on_side`] and [`on_field`], which need no more.
//!
//! # The move's own handler
//!
//! For a few events, `BasePower` and `Damage` among them, Showdown's `runEvent` is
//! called with `onEffect`, and adds the handler of the event's effect, the move being
//! used, such as `onBasePower`, to the list before sorting it, with the event's target
//! as its holder. So it doesn't simply run first: it's sorted with the rest, by its own
//! priority (`onBasePowerPriority`, 0 if it has none), then the recorded speed of the
//! event's target (the attacker for `BasePower`, the Pokémon losing HP for `Damage`),
//! then sub-order 0, which puts it ahead of every condition, ability and item at the
//! same priority and speed. Such a handler joins the list with that place
//! ([`move_handler`]), as Comeuppance's `onModifyTarget` does (`scripted_target.rs`).
//!
//! For others, such as `ModifyMove`, Showdown runs the move's own handler on its own
//! first, with `singleEvent`, and leaves it out of the `runEvent` that follows: it isn't
//! sorted with anything, so it can't tie ([`Battle::run_single_event`]). A move gives
//! its handlers in the same hook table as every other effect (`moves::events`).
//!
//! An event none of whose ported handlers can tie yet has no roll name, and runs with
//! [`Battle::run_untied_event`]. One whose only possible tie can't change the battle,
//! such as `ModifyMove`'s between two field conditions that never act on the same move,
//! runs with [`Battle::run_untied_event_but_for`], which keeps that tie in the order
//! found and stops at any other.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::conditions::ConditionKind;
use crate::effects::{self, Hooks};
use crate::trace::{Bearer, OrderEntry};
use crate::{
    BattleState, Effect, EffectName, Handler, MoveId, PokemonId, Position, RollId, SideId, Slot,
    StepError,
};

/// Where a handler goes in its event's order, as Showdown's `comparePriority` compares
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    /// Showdown's `order`: lower goes first, and none goes last.
    pub order: Option<u8>,
    /// Higher goes first.
    pub priority: i8,
    /// Its holder's recorded speed, or 0 for a side or the field: higher goes first.
    pub speed: i32,
    /// Showdown's sub-order for its kind of effect: lower goes first.
    pub sub_order: u8,
    /// When its state started (`StartOrder`), for the events Showdown orders by it:
    /// lower goes first. 0 for every other event.
    pub start: u32,
}

impl Ord for Place {
    fn cmp(&self, other: &Self) -> Ordering {
        // Showdown's `order || 4294967296` takes an order of 0 as none, too.
        let order = |place: &Self| {
            place
                .order
                .filter(|&order| order != 0)
                .map_or(u16::MAX, u16::from)
        };
        order(self)
            .cmp(&order(other))
            .then(other.priority.cmp(&self.priority))
            .then(other.speed.cmp(&self.speed))
            .then(self.sub_order.cmp(&other.sub_order))
            .then(self.start.cmp(&other.start))
    }
}

impl PartialOrd for Place {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// One handler of an event: whose effect it is, which, and what it does.
pub(crate) struct Found<T> {
    pub holder: Bearer,
    pub effect: Effect,
    /// Which of the effect's handlers it is, for the trace.
    pub handler: Handler,
    pub place: Place,
    /// Whether it's passed over once its holder faints, loses its status, or ignores its
    /// ability or item ([`effects::still_acts`]): for an ability, item or status.
    held: bool,
    pub hook: T,
}

impl<T> Found<T> {
    /// The Pokémon whose effect it is, or `None` for a side's or the field's.
    pub(crate) const fn pokemon(&self) -> Option<PokemonId> {
        self.holder.pokemon()
    }

    /// The same handler, run without checking that its holder still has the effect: for
    /// an event whose handlers change nothing, such as `ModifySpe`, so none can lose its
    /// effect before it runs.
    pub(crate) fn even_if_fainted(self) -> Self {
        Self {
            held: false,
            ..self
        }
    }
}

/// The handlers a Pokémon's effects give for an event, in the order Showdown's
/// `findPokemonEventHandlers` finds them: its status's, its conditions' in the order they
/// started, its ability's and its item's (`effects::of`), then those of the conditions
/// on its slot, if it's on the field. `which` picks each one's hook, with its priority,
/// out of its hook table.
///
/// Each has the Pokémon's recorded speed. A slot's condition is held by the slot, with
/// the speed of the Pokémon in it, as Showdown finds it through that Pokémon.
pub(crate) fn on_pokemon<T>(
    battle: &Battle<'_>,
    holder: PokemonId,
    handler: Handler,
    which: impl Fn(&Hooks) -> Option<(i8, T)>,
) -> Vec<Found<T>> {
    pokemon_handlers(
        &battle.state,
        holder,
        handler,
        effects::of_for(battle, holder, handler),
        which,
    )
}

/// The handler of the move being used for an event Showdown runs with `onEffect`, such
/// as `ModifyTarget`: held by the event's target, `holder`, with its recorded speed, and
/// sub-order 0 (see "The move's own handler" above).
pub(crate) fn move_handler<T>(
    state: &BattleState,
    id: MoveId,
    holder: PokemonId,
    handler: Handler,
    priority: i8,
    hook: T,
) -> Found<T> {
    Found {
        holder: Bearer::Pokemon(holder),
        effect: Effect::Move(id),
        handler,
        place: Place {
            order: None,
            priority,
            speed: state.pokemon(holder).recorded_speed(),
            sub_order: 0,
            start: 0,
        },
        held: false,
        hook,
    }
}

/// The handlers a Pokémon's conditions give for an event, as [`on_pokemon`] finds them
/// but without its ability's and item's: for an event that no ability or item in
/// Champions answers, asked where there's only the state, as a request is made.
pub(crate) fn conditions_on_pokemon<T>(
    state: &BattleState,
    holder: PokemonId,
    handler: Handler,
    which: impl Fn(&Hooks) -> Option<(i8, T)>,
) -> Vec<Found<T>> {
    pokemon_handlers(state, holder, handler, Vec::new(), which)
}

/// The handlers of a Pokémon's status, conditions, the effects given (its ability and
/// item, or none) and its slot's conditions, in that order.
fn pokemon_handlers<T>(
    state: &BattleState,
    holder: PokemonId,
    handler: Handler,
    held_effects: Vec<(Effect, Hooks)>,
    which: impl Fn(&Hooks) -> Option<(i8, T)>,
) -> Vec<Found<T>> {
    let pokemon = state.pokemon(holder);
    let speed = pokemon.recorded_speed();
    let mut found = Vec::new();
    let mut add = |bearer, effect, hooks: &Hooks, sub_order, held| {
        if let Some((priority, hook)) = which(hooks) {
            found.push(Found {
                holder: bearer,
                effect,
                handler,
                place: Place {
                    order: None,
                    priority,
                    speed,
                    sub_order,
                    start: 0,
                },
                held,
                hook,
            });
        }
    };
    let bearer = Bearer::Pokemon(holder);
    // A status's effect type has no sub-order of its own in Showdown, so it has 0, and
    // like an ability or item it's passed over if its holder no longer has it.
    if let Some(status) = pokemon.status_condition() {
        add(bearer, status.effect(), status.events(), 0, true);
    }
    for state in pokemon.volatiles().iter() {
        let condition = state.condition();
        add(bearer, condition.effect(), condition.events(), 2, false);
    }
    for (effect, hooks) in held_effects {
        add(bearer, effect, &hooks, effects::sub_order(effect), true);
    }
    if let Some(position) = state.position(holder) {
        let slot = state.side(position.side).slot_conditions(position.slot);
        for state in slot.iter() {
            let condition = state.condition();
            add(
                Bearer::Slot(position),
                condition.effect(),
                condition.events(),
                3,
                false,
            );
        }
    }
    found
}

/// The handlers a side's conditions give for an event, in the order they started. A side
/// has no Speed.
pub(crate) fn on_side<T>(
    state: &BattleState,
    side: SideId,
    handler: Handler,
    which: impl Fn(&Hooks) -> Option<(i8, T)>,
) -> Vec<Found<T>> {
    let conditions = state.side(side).conditions();
    conditions
        .iter()
        .filter_map(|state| {
            let (priority, hook) = which(state.condition().events())?;
            Some(Found {
                holder: Bearer::Side(side),
                effect: state.condition().effect(),
                handler,
                place: Place {
                    order: None,
                    priority,
                    speed: 0,
                    sub_order: 4,
                    start: 0,
                },
                held: false,
                hook,
            })
        })
        .collect()
}

/// The handlers the field's conditions give for an event, in the order Showdown's
/// `findFieldEventHandlers` finds them: the pseudo-weathers' in the order they started,
/// the weather's, then the terrain's. The field has no Speed.
pub(crate) fn on_field<T>(
    state: &BattleState,
    handler: Handler,
    which: impl Fn(&Hooks) -> Option<(i8, T)>,
) -> Vec<Found<T>> {
    let field = state.field();
    let pseudo_weather = field
        .pseudo_weather()
        .iter()
        .map(|state| (state.condition().effect(), state.condition().events(), 5));
    let weather = field
        .weather()
        .map(|state| (state.condition().effect(), state.condition().events(), 5));
    // Showdown gives a terrain's effect type, `Terrain`, no sub-order, so it has 0.
    let terrain = field
        .terrain()
        .map(|state| (state.condition().effect(), state.condition().events(), 0));
    pseudo_weather
        .chain(weather)
        .chain(terrain)
        .filter_map(|(effect, hooks, sub_order)| {
            let (priority, hook) = which(hooks)?;
            Some(Found {
                holder: Bearer::Field,
                effect,
                handler,
                place: Place {
                    order: None,
                    priority,
                    speed: 0,
                    sub_order,
                    start: 0,
                },
                held: false,
                hook,
            })
        })
        .collect()
}

/// The first answer of an event's handlers, as Showdown's `priorityEvent` gives it: it
/// runs them in order and stops at the first that answers.
///
/// Showdown sorts these handlers differently from [`Battle::run_event`]: with a plain
/// sort by `compareRedirectOrder`, by priority, highest first, then by their holders'
/// recorded speed, highest first, where a side or the field has 0, then by their
/// holders' `effectOrder` when both are Pokémon. It doesn't shuffle a tie, and its sort
/// is stable, so tied handlers run in the order they were found and no roll is made.
/// The handlers found here are a single Pokémon's, with its side's and the field's, so
/// they never need the `effectOrder`.
///
/// Nothing runs between finding the handlers and asking them, so each is still there,
/// and an answer changes nothing, so the handlers don't go in the trace: such an event
/// is asked as a request is made too, where there is no trace.
pub(crate) fn first_answer<T, R>(
    mut found: Vec<Found<T>>,
    ask: impl FnMut(&Found<T>) -> Option<R>,
) -> Option<R> {
    found.sort_by(|a, b| {
        b.place
            .priority
            .cmp(&a.place.priority)
            .then(b.place.speed.cmp(&a.place.speed))
    });
    found.iter().find_map(ask)
}

/// A handler's place as Showdown's `compareLeftToRightOrder` sees it: its order and
/// priority alone.
const fn left_to_right(place: Place) -> Place {
    Place {
        speed: 0,
        sub_order: 0,
        start: 0,
        ..place
    }
}

impl Battle<'_> {
    /// Runs an event's handlers in Showdown's order, settling ties with the roll `name`:
    /// each that's still there goes in the trace, then `run` runs it, and can end the
    /// event.
    ///
    /// # Errors
    ///
    /// If a handler returns one, if a roll can't be made, or if handlers are tied with
    /// one on the whole field, which the recordings can't name.
    pub(crate) fn run_event<T>(
        &mut self,
        name: RollId,
        found: Vec<Found<T>>,
        run: impl FnMut(&mut Self, &Found<T>) -> Result<ControlFlow<()>, StepError>,
    ) -> Result<(), StepError> {
        self.run_sorted(Some(name), found, |_| false, run)
    }

    /// Runs the handlers of an event none of whose ported handlers can tie, as
    /// [`Battle::run_event`] does but with no roll to name, such as `ModifyType`
    /// (`modify_type.rs`). The harness has no name for Showdown's shuffle in such an
    /// event either (`names.ts` records it as unnamed). A handler added
    /// later that can tie with another has to name the event's roll and use
    /// [`Battle::run_event`].
    ///
    /// # Errors
    ///
    /// If a handler returns one, or if two handlers tie after all, naming the event.
    pub(crate) fn run_untied_event<T>(
        &mut self,
        found: Vec<Found<T>>,
        run: impl FnMut(&mut Self, &Found<T>) -> Result<ControlFlow<()>, StepError>,
    ) -> Result<(), StepError> {
        self.run_sorted(None, found, |_| false, run)
    }

    /// Runs the handlers of an event with no roll name, as [`Battle::run_untied_event`]
    /// does, except that a tie among effects for which `order_cannot_matter` is true runs
    /// in the order the handlers were found, with no roll and nothing in the trace. It's
    /// for a tie whose order can't change the battle, as no move is acted on by more than
    /// one of the tied handlers: the caller says why. Any other tie still stops the
    /// battle, naming the event.
    ///
    /// # Errors
    ///
    /// If a handler returns one, or if two handlers tie other than as
    /// `order_cannot_matter` allows, naming the event.
    pub(crate) fn run_untied_event_but_for<T>(
        &mut self,
        found: Vec<Found<T>>,
        order_cannot_matter: impl Fn(&[Effect]) -> bool,
        run: impl FnMut(&mut Self, &Found<T>) -> Result<ControlFlow<()>, StepError>,
    ) -> Result<(), StepError> {
        self.run_sorted(None, found, order_cannot_matter, run)
    }

    /// Runs one effect's own handler for an event, as Showdown's `singleEvent` does: alone,
    /// so with nothing to sort and no roll, after putting it in the trace. A move's own
    /// `onModifyMove` runs this way, before the event's other handlers
    /// (`modify_move.rs`).
    ///
    /// # Errors
    ///
    /// If the handler returns one.
    pub(crate) fn run_single_event<R>(
        &mut self,
        effect: Effect,
        holder: Bearer,
        handler: Handler,
        run: impl FnOnce(&mut Self) -> Result<R, StepError>,
    ) -> Result<R, StepError> {
        self.trace_handler(effect, holder, handler);
        run(self)
    }

    /// Runs an event's handlers sorted as Showdown sorts those of `Invulnerability`,
    /// `TryHit`, `DamagingHit` and `EntryHazard`, with `compareLeftToRightOrder`: by
    /// order, lowest first and none last, then by priority, highest first, and nothing
    /// else. Showdown doesn't shuffle there, and its sort is stable, so tied handlers run
    /// in the order they were found, with no roll. Otherwise as [`Battle::run_event`]:
    /// each that's still there goes in the trace, then `run` runs it, and can end the
    /// event. Showdown's third key, the target's index, tells apart the targets of an event
    /// asked of several at once, as `DamagingHit` is (`one_hit.rs`): the caller gives
    /// their handlers target by target, so the stable sort keeps them in that order. An
    /// event that stops asking a target once its answer is falsy, as `TryHit`, runs with
    /// [`Battle::run_left_to_right_event_on_targets`].
    ///
    /// # Errors
    ///
    /// If a handler returns one.
    pub(crate) fn run_left_to_right_event<T>(
        &mut self,
        mut found: Vec<Found<T>>,
        mut run: impl FnMut(&mut Self, &Found<T>) -> Result<ControlFlow<()>, StepError>,
    ) -> Result<(), StepError> {
        found.sort_by_key(|handler| left_to_right(handler.place));
        for handler in &found {
            if handler.held && !self.still_held(handler) {
                continue;
            }
            self.trace_handler(handler.effect, handler.holder, handler.handler);
            if run(self, handler)?.is_break() {
                break;
            }
        }
        Ok(())
    }

    /// Runs an event asked of several targets at once, as Showdown's `runEvent` is with a
    /// list of targets, such as `TryHit` for a spread move: every target's handlers in one
    /// list, sorted as [`Battle::run_left_to_right_event`] sorts them, then by the
    /// target's index in `found`, with no roll. Each handler comes with its target's
    /// index, and `found` has to list them target by target, in the targets' order: the
    /// sort is stable, so that puts tied handlers in Showdown's order, by target, then as
    /// they were found.
    ///
    /// `run` runs each handler and says whether its target goes on. Once a target
    /// doesn't, its handlers left are passed over, not even traced, and the event ends
    /// once no target goes on, as Showdown's does when every target's answer is falsy.
    /// Gives back whether each target went on.
    ///
    /// # Errors
    ///
    /// If a handler returns one.
    pub(crate) fn run_left_to_right_event_on_targets<T>(
        &mut self,
        targets: usize,
        mut found: Vec<(usize, Found<T>)>,
        mut run: impl FnMut(&mut Self, usize, &Found<T>) -> Result<bool, StepError>,
    ) -> Result<Vec<bool>, StepError> {
        // A stable sort, so tied handlers stay by target, then in the order found.
        found.sort_by_key(|(_, handler)| left_to_right(handler.place));
        let mut going_on = vec![true; targets];
        for (index, handler) in &found {
            if !going_on[*index] || handler.held && !self.still_held(handler) {
                continue;
            }
            self.trace_handler(handler.effect, handler.holder, handler.handler);
            if !run(self, *index, handler)? {
                going_on[*index] = false;
                if going_on.iter().all(|&goes_on| !goes_on) {
                    break;
                }
            }
        }
        Ok(going_on)
    }

    fn run_sorted<T>(
        &mut self,
        name: Option<RollId>,
        mut found: Vec<Found<T>>,
        order_cannot_matter: impl Fn(&[Effect]) -> bool,
        mut run: impl FnMut(&mut Self, &Found<T>) -> Result<ControlFlow<()>, StepError>,
    ) -> Result<(), StepError> {
        // Stable, so the likeliest order of a tie is the order the handlers were found.
        found.sort_by_key(|f| f.place);
        let order = self.settle_ties(name, &found, order_cannot_matter)?;
        if let Some(name) = name.filter(|_| found.len() > 1) {
            self.trace_order(name, |battle| {
                order
                    .iter()
                    .filter_map(|&i| battle.order_entry(&found[i]))
                    .collect()
            });
        }
        for i in order {
            let handler = &found[i];
            if handler.held && !self.still_held(handler) {
                continue;
            }
            self.trace_handler(handler.effect, handler.holder, handler.handler);
            if run(self, handler)?.is_break() {
                break;
            }
        }
        Ok(())
    }

    /// The order to run sorted handlers in, by their indexes, with each group of tied
    /// ones put in order by the event's roll, if it has one. A group whose effects
    /// `order_cannot_matter` lets through stays in the order found.
    fn settle_ties<T>(
        &mut self,
        name: Option<RollId>,
        found: &[Found<T>],
        order_cannot_matter: impl Fn(&[Effect]) -> bool,
    ) -> Result<Vec<usize>, StepError> {
        let mut order: Vec<usize> = (0..found.len()).collect();
        let groups: Vec<Vec<usize>> = order
            .chunk_by(|&a, &b| found[a].place == found[b].place)
            .filter(|group| group.len() > 1)
            .filter(|group| {
                let effects: Vec<Effect> = group.iter().map(|&i| found[i].effect).collect();
                !order_cannot_matter(&effects)
            })
            .map(<[usize]>::to_vec)
            .collect();
        if groups.is_empty() {
            return Ok(order);
        }
        // An event with no roll name is run that way because no two of its handlers in
        // Champions can tie, or only a pair whose order can't matter, which its caller
        // lets through (`order_cannot_matter`). Each caller's module says why, from the
        // handlers Showdown's Champions data has for the event. So this is a guard: a tie
        // here would be a handler ported later without a roll name for its event.
        let Some(name) = name else {
            let handler = found[groups[0][0]].handler.showdown_name();
            return Err(StepError::Unported(Cow::Owned(format!(
                "a tie between `{handler}` handlers, which have no roll name"
            ))));
        };
        // The field's handlers have no holder to name. No Champions battle ties two of
        // them in an event with a roll name. Showdown gives every field condition the
        // field as its holder, so no Speed, and sub-order 5 to the weather and to every
        // pseudo-weather, but 0 to a terrain, whose effect type has none
        // (`findFieldEventHandlers` and `resolvePriority` in `sim/battle.ts`), so only a
        // weather and pseudo-weathers can tie, and only at the same priority in the same
        // event. Of those in Champions, Trick Room and Magic Room have no handler for any
        // event this runs, Fairy Lock only `onTrapPokemon`, the weather only its
        // damage and defense changes and the sun's `onImmunity`, and Gravity
        // `onBeforeMove`, `onDisableMove`, `onModifyAccuracy` and `onModifyMove`, Wonder
        // Room only `onModifyMove` (`data/moves.ts`, `data/conditions.ts`; the Champions
        // mod changes none of them). So the one event with two is `ModifyMove`, which
        // has no roll name (`modify_move.rs`). The rest ended with the primal weathers,
        // Echoed Voice, Ion Deluge, Mud Sport and Water Sport, none of them in
        // Champions (`parity/coverage-excluded.toml`).
        //
        // A Pokémon off the field has no position either, but none of its handlers
        // reach a tie. Showdown still sorts them when it's the source of an event, such
        // as the user of a Future Sight that lands after it has switched out, by the
        // Speed it last had on the field, so its Life Orb can tie with the target's
        // resist berry. But `runEvent` then passes over its item's and ability's
        // handlers, as `ignoringItem` and `ignoringAbility` are true for a Pokémon that
        // isn't active (`sim/pokemon.ts`), so the engine leaves them out as they're found
        // (`effects::of_for`), with nothing to tie. Its volatile conditions ended as it
        // left, and the handlers of the statuses in Champions are only for its own move,
        // its Speed, a hit on it, the end of the turn (burn's, poison's and toxic
        // poison's `onResidual`) or its coming in (toxic poison's `onSwitchIn`)
        // (`data/conditions.ts` and the Champions mod's), none of which happens off the
        // field. The harness records Showdown's shuffle there as
        // an unnamed tie (`tie-values.ts`), so it asks the engine for nothing.
        let mut named = Vec::with_capacity(groups.len());
        for group in &groups {
            let group_named = group
                .iter()
                .map(|&i| self.identity(&found[i]))
                .collect::<Option<Vec<_>>>()
                .ok_or(StepError::Unported(Cow::Borrowed(
                    "a tie with an effect on the whole field",
                )))?;
            named.push(group_named);
        }
        let positions: Vec<Vec<Position>> = named
            .iter()
            .map(|group| group.iter().map(|&(position, _)| position).collect())
            .collect();
        self.trace_tie(name, &positions, true);
        let settled = self.dice.effect_order(name, &named)?;
        for ((group, identities), settled) in groups.iter().zip(&named).zip(settled) {
            for (&place, identity) in group.iter().zip(settled) {
                let from = identities
                    .iter()
                    .position(|&other| other == identity)
                    .expect("a tie is settled in an order of the same effects");
                order[place] = group[from];
            }
        }
        Ok(order)
    }

    /// How a tie's roll names a handler: by its holder's position, a side's first, and
    /// its effect. `None` for the field's, or a Pokémon's that isn't on the field, whose
    /// handlers never tie (`settle_ties` says why).
    fn identity<T>(&self, found: &Found<T>) -> Option<(Position, EffectName)> {
        let position = match found.holder {
            Bearer::Pokemon(id) => self.state.position(id)?,
            Bearer::Side(side) => Position::new(side, Slot::A),
            Bearer::Slot(position) => position,
            Bearer::Field => return None,
        };
        Some((position, found.effect.name()))
    }

    /// A handler as the trace shows it in an order, or `None` for the field's.
    fn order_entry<T>(&self, found: &Found<T>) -> Option<OrderEntry> {
        let (position, _) = self.identity(found)?;
        Some(OrderEntry {
            position,
            what: Some(found.effect),
            priority: Some(found.place.priority),
            fraction: None,
            speed: Some(found.place.speed),
            sub_order: Some(found.place.sub_order),
        })
    }

    /// Whether a handler of an ability, item or status still runs: its holder hasn't
    /// fainted, still has the status, and doesn't ignore the ability or item now
    /// ([`effects::still_acts`]).
    fn still_held<T>(&self, found: &Found<T>) -> bool {
        found
            .pokemon()
            .is_some_and(|holder| effects::still_acts(self, holder, found.effect, found.handler))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn place(priority: i8, speed: i32, sub_order: u8) -> Place {
        Place {
            order: None,
            priority,
            speed,
            sub_order,
            start: 0,
        }
    }

    fn found(holder: Bearer, effect: Effect, speed: i32, answer: u8) -> Found<u8> {
        Found {
            holder,
            effect,
            handler: Handler::LockMove,
            place: place(0, speed, 2),
            held: false,
            hook: answer,
        }
    }

    #[test]
    fn the_first_answer_goes_by_speed_then_the_order_found_without_a_roll() {
        let pokemon = Bearer::Pokemon(PokemonId {
            side: SideId::P1,
            index: 0,
        });
        let condition = |id| Effect::Condition(crate::ConditionId::new(id).expect("a condition"));
        let tailwind = Effect::Move(crate::MoveId::new("tailwind").expect("a move"));
        let handlers = || {
            vec![
                found(Bearer::Side(SideId::P1), tailwind, 0, 1),
                found(pokemon, condition("lockedmove"), 80, 2),
                found(pokemon, condition("mustrecharge"), 80, 3),
            ]
        };
        // The side's handler has no speed, so it comes last; the Pokémon's two tie, and
        // go in the order they were found.
        assert_eq!(first_answer(handlers(), |f| Some(f.hook)), Some(2));
        assert_eq!(
            first_answer(handlers(), |f| (f.hook != 2).then_some(f.hook)),
            Some(3)
        );
        assert_eq!(first_answer(handlers(), |_| None::<u8>), None);
    }

    #[test]
    fn an_event_with_no_roll_name_stops_at_a_tie_without_running_anything() {
        let state = crate::sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, crate::Rolls::likeliest(), false);
        let holder = Bearer::Pokemon(PokemonId {
            side: SideId::P1,
            index: 0,
        });
        let condition = |id| Effect::Condition(crate::ConditionId::new(id).expect("a condition"));
        let tied = vec![
            found(holder, condition("lockedmove"), 80, 1),
            found(holder, condition("mustrecharge"), 80, 2),
        ];
        let mut ran = 0;
        let result = battle.run_untied_event(tied, |_, _| {
            ran += 1;
            Ok(ControlFlow::Continue(()))
        });
        assert!(
            matches!(&result, Err(StepError::Unported(why)) if why.contains("`onLockMove`")),
            "{result:?}"
        );
        assert_eq!(ran, 0);
        // Handlers that don't tie run in order.
        let untied = vec![
            found(holder, condition("lockedmove"), 50, 1),
            found(holder, condition("mustrecharge"), 80, 2),
        ];
        let mut order = Vec::new();
        battle
            .run_untied_event(untied, |_, handler| {
                order.push(handler.hook);
                Ok(ControlFlow::Continue(()))
            })
            .unwrap();
        assert_eq!(order, [2, 1]);
    }

    #[test]
    fn a_tie_whose_order_cannot_matter_runs_in_the_order_found_and_any_other_stops() {
        let state = crate::sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, crate::Rolls::likeliest(), false);
        let holder = Bearer::Pokemon(PokemonId {
            side: SideId::P1,
            index: 0,
        });
        let condition = |id| Effect::Condition(crate::ConditionId::new(id).expect("a condition"));
        let lockedmove = condition("lockedmove");
        let only_lockedmove = |effects: &[Effect]| effects.iter().all(|&e| e == lockedmove);
        let tied = vec![
            found(holder, lockedmove, 80, 1),
            found(holder, lockedmove, 80, 2),
            found(holder, condition("mustrecharge"), 50, 3),
        ];
        let mut order = Vec::new();
        battle
            .run_untied_event_but_for(tied, only_lockedmove, |_, handler| {
                order.push(handler.hook);
                Ok(ControlFlow::Continue(()))
            })
            .unwrap();
        assert_eq!(order, [1, 2, 3]);
        let other = vec![
            found(holder, lockedmove, 80, 1),
            found(holder, condition("mustrecharge"), 80, 2),
        ];
        let result = battle
            .run_untied_event_but_for(other, only_lockedmove, |_, _| Ok(ControlFlow::Continue(())));
        assert!(
            matches!(&result, Err(StepError::Unported(why)) if why.contains("`onLockMove`")),
            "{result:?}"
        );
    }

    #[test]
    fn a_left_to_right_event_keeps_ties_in_the_order_found_without_a_roll() {
        let state = crate::sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, crate::Rolls::likeliest(), false);
        let holder = Bearer::Pokemon(PokemonId {
            side: SideId::P1,
            index: 0,
        });
        let condition = |id| Effect::Condition(crate::ConditionId::new(id).expect("a condition"));
        let with = |speed, priority, answer| Found {
            place: place(priority, speed, 2),
            ..found(holder, condition("lockedmove"), speed, answer)
        };
        // Speed doesn't count, so the two at priority 0 tie and keep the order found.
        let handlers = vec![with(50, 0, 1), with(80, 0, 2), with(10, 1, 3)];
        let mut order = Vec::new();
        battle
            .run_left_to_right_event(handlers, |_, handler| {
                order.push(handler.hook);
                Ok(ControlFlow::Continue(()))
            })
            .unwrap();
        assert_eq!(order, [3, 1, 2]);
    }

    #[test]
    fn an_event_on_several_targets_goes_by_priority_then_target_and_skips_stopped_ones() {
        let state = crate::sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, crate::Rolls::likeliest(), false);
        let holder = Bearer::Pokemon(PokemonId {
            side: SideId::P1,
            index: 0,
        });
        let condition = |id| Effect::Condition(crate::ConditionId::new(id).expect("a condition"));
        let with = |target, priority, answer| {
            let handler = Found {
                place: place(priority, 0, 2),
                ..found(holder, condition("lockedmove"), 0, answer)
            };
            (target, handler)
        };
        // Listed target by target, as Showdown finds them. Handler 2 stops target 0, so
        // handler 3, target 0's other, is passed over; handler 5 stops target 1 too,
        // which ends the event before handler 6.
        let handlers = vec![
            with(0, 0, 3),
            with(0, 3, 2),
            with(1, 3, 4),
            with(1, 0, 5),
            with(1, -1, 6),
        ];
        let mut order = Vec::new();
        let going_on = battle
            .run_left_to_right_event_on_targets(2, handlers, |_, _, handler| {
                order.push(handler.hook);
                Ok(handler.hook != 2 && handler.hook != 5)
            })
            .unwrap();
        assert_eq!(order, [2, 4, 5]);
        assert_eq!(going_on, [false, false]);
        // With a target still going on, every handler of its runs.
        let handlers = vec![with(0, 3, 2), with(1, 0, 5), with(1, -1, 6)];
        let mut order = Vec::new();
        let going_on = battle
            .run_left_to_right_event_on_targets(2, handlers, |_, _, handler| {
                order.push(handler.hook);
                Ok(handler.hook != 2)
            })
            .unwrap();
        assert_eq!(order, [2, 5, 6]);
        assert_eq!(going_on, [false, true]);
    }

    #[test]
    fn places_compare_as_showdown_compares_handlers() {
        let mut places = vec![
            place(0, 50, 8),
            place(0, 50, 7),
            place(0, 100, 8),
            place(1, 0, 8),
            Place {
                order: Some(3),
                ..place(-5, 0, 9)
            },
        ];
        places.sort();
        assert_eq!(
            places,
            [
                Place {
                    order: Some(3),
                    ..place(-5, 0, 9)
                },
                place(1, 0, 8),
                place(0, 100, 8),
                place(0, 50, 7),
                place(0, 50, 8),
            ]
        );
    }
}
