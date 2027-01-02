//! The working battle during one step: the state being changed, with the log written so
//! far, the step's random results, its trace (`trace.rs`), and the count of each moment
//! that can have a speed tie.
//!
//! A step changes its own copy of the state, so the caller's is never touched. Once the
//! step is done, [`Battle::finish`] hands back the new state with everything else the
//! step produced. A step that stops with an error hands back, with [`Battle::stop`], what
//! it produced up to there, but not its half-changed state.
//!
//! Moments are counted whenever they come up, tied or not, so that a tie early in a turn
//! doesn't change the names of later ones (see `roll_name.rs`). Showdown counts them in the
//! same places: each time it sorts the Pokémon on the field to run an event on each.

use std::collections::BTreeMap;

use ps_data::Patch;

use crate::broken_abilities::ActiveMove;
use crate::dice::Dice;
use crate::moves::Usable;
use crate::state::{Progress, TurnCounts};
use crate::trace::Recorder;
use crate::use_move::MoveAction;
use crate::{
    AbilityId, Arg, BattleState, EffectName, Line, LineKind, LogEntry, Moment, MoveId, PokemonId,
    PokemonRef, Position, Question, RollId, Rolls, StepError, StepOutput, StoppedStep, Tag,
    patch_data,
};

/// A battle partway through a step.
pub(crate) struct Battle<'a> {
    pub state: BattleState,
    pub patch: &'static Patch,
    pub dice: Dice<'a>,
    log: Vec<LogEntry>,
    /// The moment rolls are named after.
    pub moment: Moment,
    counts: BTreeMap<(u16, Moment, Question), u8>,
    /// How many times each position has used each move, or effect that rolls, this
    /// step, which numbers the rolls made during it.
    uses: BTreeMap<(Position, EffectName), u8>,
    /// How many times the weather or the terrain has changed in each use of a move this
    /// step, by the roll name of the first change, which names the use and the question
    /// (`terrain_change.rs`). A use never spans two steps, so it isn't kept in the state.
    pub field_changes: BTreeMap<RollId, u8>,
    /// Pokémon whose moves this turn are still to come, once for each move: one that
    /// Instruct told to move again has two (`moves/instruct.rs`).
    pub pending: Vec<PokemonId>,
    /// The move actions still to come this turn, each with its fraction of priority, in
    /// the order the queue was last sorted, while a move is being used. Round may move one
    /// of them up, and Instruct add one (`prioritized.rs`).
    pub queue: Vec<(MoveAction, i8)>,
    /// The move used from inside the one being used, as by Sleep Talk, or sent back by
    /// Magic Bounce, once it's done: Showdown's active move then, which the `AfterMove`
    /// event is about (`called_move.rs`, `bounced_move.rs`).
    pub used_inside: Option<Usable>,
    /// Where the last `move` line is in the log, for details added to it later.
    last_move_line: Option<usize>,
    /// Pokémon out of HP that haven't fainted yet, in the order they ran out
    /// (`faint.rs`).
    pub faint_queue: Vec<crate::faint::Queued>,
    /// Pokémon a move has forced out, each with the name of the roll for who replaces
    /// it, waiting for the move's action to end (`drag.rs`).
    pub forced_out: Vec<(PokemonId, RollId)>,
    /// Pokémon marked to switch out, each with the move it used that switches it out,
    /// if one did, waiting for the action to end (`self_switch.rs`): Showdown's
    /// `switchFlag`.
    pub switching_out: Vec<(PokemonId, Option<MoveId>)>,
    /// What the engine has done so far, for the step's trace.
    pub recorder: Recorder,
    /// The move being used, whose user's Mold Breaker may make others' abilities do
    /// nothing (`broken_abilities.rs`).
    pub active_move: Option<ActiveMove>,
    /// Whom the attack being used reached, once the steps of a hit are done: Showdown's
    /// `hitTargets`, which Sparkling Aria's `onAfterMove` reads
    /// (`moves/sparklingaria.rs`). `None` until an attack gets that far in the action.
    pub hit_targets: Option<Vec<PokemonId>>,
    /// The targets whose protection the move being used got through by its user's
    /// ability, each with the ability, as Unseen Fist does: Showdown's `bypassProtect` in
    /// the move's hit data (`moves/protect.rs`), which weakens the hit (`damage.rs`).
    pub protect_bypassed: Vec<(PokemonId, AbilityId)>,
    /// A Pokémon whose Cloud Nine is ending, which no longer suppresses the weather while
    /// everyone reacts to the change: Showdown's `abilityState.ending`
    /// (`effective_weather.rs`).
    pub weather_suppression_ending: Option<PokemonId>,
    /// A Pokémon has come in whose effects of coming in haven't run yet: Showdown's
    /// `runSwitch` waiting next in its queue, which Commander waits for
    /// (`effects/abilities/commander.rs`).
    pub awaiting_switch_in: bool,
    /// Actions of their own that moves bring with them when Encore changes a Pokémon's
    /// move partway through the turn, each with its user, to run once the current action
    /// is over: Showdown's `beforeTurnMove` and `priorityChargeMove` actions, which its
    /// `changeAction` puts at the front of the queue (`moves/encore.rs`).
    ///
    /// They aren't kept in saved state, since no switch request can come between
    /// Encore's action and theirs. Showdown asks for one after an action only if a
    /// Pokémon has its `switchFlag` set (`runAction` in `sim/battle.ts`; fainted ones
    /// are flagged only by `checkFainted`, once the queue is empty). Encore is a status
    /// move with no `selfSwitch`, no contact, no damage and no stat change, so its
    /// action sets none: Eject Button needs a damaging move, Emergency Exit damage, and
    /// Eject Pack a stat lowered. Nor can a Pokémon faint in it, so the battle can't end
    /// before they run.
    pub charges_to_come: Vec<(PokemonId, MoveId)>,
    /// The Pokémon Revival Blessing brought back in the slots they fainted in, while
    /// something runs before they switch back in, such as the end of the turn: Showdown
    /// keeps each there with HP but with `isActive` false, so it's named without its
    /// position, its ability and item do nothing, and nothing changes its HP or stats
    /// (`revival.rs`). Two at most, one on each side, when both sides revive at once
    /// (`both_revivals.rs`).
    pub inactive_in_slot: Vec<PokemonId>,
    /// Whether the switches back in of the Pokémon in [`Battle::inactive_in_slot`] have
    /// been sorted ahead of the moves left, behind only a move moved up, so that they go
    /// next once it's over, with no sort between (`switch_back.rs`). Showdown's
    /// `instaswitch` stays at the end of its queue until the queue is sorted.
    pub inactive_sorted_ahead: bool,
    /// The Pokémon that used Revival Blessing this turn and whose players passed on
    /// reviving anyone, by sides, one for each at most, as when both pass in one request
    /// (`both_revivals.rs`): Showdown's `switchFlag`, which a pass leaves on it, so its
    /// player is asked again after each action that follows while the mark is on its
    /// slot (`revival.rs`). When the turn stops to ask again, the state keeps them as the
    /// turn waiting for Revival Blessing (`RestOfTurn`), alone or with other switches, so
    /// they need no place of their own there.
    pub revival_passed: Vec<PokemonId>,
    /// Pokémon are coming in with nothing of the turn left after them, at the start of
    /// the battle or as the last replacements come in at the end of a turn, so Showdown
    /// has no action left in its queue: see [`Battle::queue_empty`]. Set only while
    /// their effects of coming in run, and cleared right after.
    pub nothing_queued: bool,
    /// White Herb checks queued after moves before 2026.6.17, to run as actions of their
    /// own once the move's action is over (`event_actions.rs`).
    pub herb_checks: Vec<crate::event_actions::HerbCheck>,
    /// Pokémon that came in partway through the turn whose effects of coming in wait
    /// behind a move moved up, as Showdown's `runSwitch` action waits in its queue
    /// (`waiting_switch_in.rs`). Not kept in saved state, since nothing can stop the turn
    /// while they wait.
    pub switch_ins_waiting: Vec<PokemonId>,
}

impl<'a> Battle<'a> {
    /// A battle starting a step from `state`, recording a trace if `trace` is on.
    pub(crate) fn new(state: &BattleState, rolls: Rolls<'a>, trace: bool) -> Self {
        Self {
            patch: patch_data::patch(state.patch()),
            state: state.clone(),
            dice: Dice::new(rolls),
            log: Vec::new(),
            moment: Moment::Start,
            counts: state
                .counts
                .moments
                .iter()
                .map(|(id, n)| ((id.turn, id.moment, id.question), *n))
                .collect(),
            uses: state
                .counts
                .uses
                .iter()
                .map(|&(at, effect, n)| ((at, effect), n))
                .collect(),
            field_changes: BTreeMap::new(),
            pending: Vec::new(),
            queue: Vec::new(),
            used_inside: None,
            last_move_line: None,
            faint_queue: Vec::new(),
            forced_out: Vec::new(),
            switching_out: Vec::new(),
            recorder: Recorder::new(trace),
            active_move: None,
            hit_targets: None,
            protect_bypassed: Vec::new(),
            weather_suppression_ending: None,
            awaiting_switch_in: false,
            charges_to_come: Vec::new(),
            inactive_in_slot: Vec::new(),
            inactive_sorted_ahead: false,
            revival_passed: Vec::new(),
            nothing_queued: false,
            herb_checks: Vec::new(),
            switch_ins_waiting: Vec::new(),
        }
    }

    /// Whether Showdown's queue has no action left, as Cud Chew asks (`queue.peek()`):
    /// at the end of the turn, which its moment tells, and while Pokémon come in with
    /// nothing of the turn left after them, as at the start of the battle.
    pub(crate) fn queue_empty(&self) -> bool {
        matches!(self.moment, Moment::EndStep(_) | Moment::End) || self.nothing_queued
    }

    /// How many entries the log has so far.
    pub(crate) const fn log_len(&self) -> usize {
        self.log.len()
    }

    /// Writes a line that everyone sees the same.
    pub(crate) fn add(&mut self, kind: LineKind, args: Vec<Arg>) {
        self.trace_rolls();
        self.log.push(LogEntry::Line(Line { kind, args }));
    }

    /// Writes a line with a Pokémon's HP in it, which its own player sees exactly and
    /// everyone else as a share.
    pub(crate) fn add_with_hp(&mut self, pokemon: PokemonId, kind: LineKind, args: Vec<Arg>) {
        self.trace_rolls();
        let line = Line { kind, args };
        self.log.push(LogEntry::Split {
            side: pokemon.side,
            secret: line.clone(),
            public: Some(line),
        });
    }

    /// A Pokémon as it is now, for the log. One that has fainted is no longer on the
    /// field to Showdown, so it's named without its position, though it keeps its place
    /// until it's replaced. One that Illusion disguises looks like the other Pokémon, in
    /// the species that one has now (`illusion.rs`).
    pub(crate) fn pokemon_ref(&self, id: PokemonId) -> PokemonRef {
        let (looks_like, species) = match self.disguise(id) {
            Some(other) => (other, self.state.pokemon(other).species()),
            None => (id, self.state.pokemon(id).base_species()),
        };
        PokemonRef {
            id,
            looks_like,
            species,
            position: self
                .state
                .position(id)
                .filter(|_| !self.fainted(id) && !self.inactive_in_slot.contains(&id)),
        }
    }

    /// Writes the line saying a Pokémon used a move, which later details can be added
    /// to with [`Battle::attr_last_move`].
    pub(crate) fn add_move_line(&mut self, args: Vec<Arg>) {
        self.last_move_line = Some(self.log.len());
        self.add(LineKind::Move, args);
    }

    /// Writes an `-anim` line for a later hit of a move, as Dragon Darts' second, which
    /// takes the place of the `move` line for details added later, as Showdown's
    /// `addMove`.
    pub(crate) fn add_anim_line(&mut self, args: Vec<Arg>) {
        self.last_move_line = Some(self.log.len());
        self.add(LineKind::Anim, args);
    }

    /// Makes the last `move` line name another target, as Showdown's
    /// `retargetLastMove`.
    pub(crate) fn retarget_last_move(&mut self, target: PokemonId) {
        let target = self.pokemon_arg(target);
        if let Some(LogEntry::Line(line)) = self.last_move_line.and_then(|i| self.log.get_mut(i))
            && let Some(shown) = line.args.get_mut(2)
        {
            *shown = target;
        }
    }

    /// Adds a detail to the last `move` line, as Showdown's `attrLastMove`. A move with
    /// no animation, marked `[still]`, doesn't show its target.
    ///
    /// # Errors
    ///
    /// [`StepError::Unported`] for `[still]` on a line that has an `-anim`, which Showdown
    /// takes back out.
    pub(crate) fn attr_last_move(&mut self, tag: Tag, value: Option<Arg>) -> Result<(), StepError> {
        // Showdown takes an `-anim` line back out for `[still]`, which would move every
        // later line's place in the trace. No Champions battle reaches it: only Dragon
        // Darts' later hit and a charge skipped in sun or rain (Solar Beam, Solar Blade,
        // Electro Shot) write an `-anim`, and Power Herb and Spectral Thief aren't in
        // Champions. After Dragon Darts' `-anim` the hit's target has already passed the
        // type check, and nothing between its hits can make it immune; after a skipped
        // charge, none of those moves has an `onTry` or `onPrepareHit` that fails, and no
        // `onTryHit` in Champions returns `false` for an attack (absorbing abilities and
        // protection return `null`). Showdown's `getSpreadDamage` `-fail` can't happen at
        // all, as it sets `damage[i]` to `undefined` just before testing it for `false`.
        if tag == Tag::Still
            && let Some(LogEntry::Line(line)) = self.last_move_line.and_then(|i| self.log.get(i))
            && line.kind == LineKind::Anim
        {
            return Err(StepError::Unported(std::borrow::Cow::Borrowed(
                "a later hit's animation taken back for a failed hit",
            )));
        }
        let Some(LogEntry::Line(line)) = self.last_move_line.and_then(|i| self.log.get_mut(i))
        else {
            return Ok(());
        };
        if tag == Tag::Still
            && let Some(target) = line.args.get_mut(2)
        {
            *target = Arg::Text("".into());
        }
        line.args.push(Arg::Tag(tag, value.map(Box::new)));
        Ok(())
    }

    /// Whether anyone still has to act this turn, as Showdown's `willAct`: a Pokémon that
    /// has fainted still counts, as its action stays in Showdown's queue, but one dragged
    /// out doesn't.
    pub(crate) fn will_act(&self) -> bool {
        self.pending
            .iter()
            .any(|&pokemon| self.state.position(pokemon).is_some())
    }

    /// Whether a Pokémon's move this turn is still to come, as Showdown's `willMove`.
    pub(crate) fn will_move(&self, pokemon: PokemonId) -> bool {
        self.state.pokemon(pokemon).hp() > 0 && self.pending.contains(&pokemon)
    }

    /// Counts a use of a move, or an effect that rolls, by whoever is in a position, for
    /// the names of rolls during it.
    pub(crate) fn count_use(&mut self, user: Position, effect: EffectName) -> u8 {
        let count = self.uses.entry((user, effect)).or_insert(0);
        *count += 1;
        *count
    }

    /// Which use of a move, or an effect that rolls, by whoever is in a position the
    /// next one will be, without counting it.
    pub(crate) fn next_use(&self, user: Position, effect: EffectName) -> u8 {
        self.uses.get(&(user, effect)).copied().unwrap_or(0) + 1
    }

    /// Counts the current moment for a question, and names a roll for it.
    pub(crate) fn count_moment(&mut self, question: Question) -> RollId {
        self.count_at(self.moment, question)
    }

    /// Counts a moment for a question, and names a roll for it, as
    /// [`Battle::count_moment`] does for the current one.
    pub(crate) fn count_at(&mut self, moment: Moment, question: Question) -> RollId {
        let turn = self.state.turn();
        let count = self.counts.entry((turn, moment, question)).or_insert(0);
        *count += 1;
        RollId {
            turn,
            moment,
            occurrence: *count,
            question,
        }
    }

    /// The new state, and everything else the step produced.
    pub(crate) fn finish(mut self) -> StepOutput {
        // A step that ends partway through a turn keeps its counts for the next.
        self.state.counts = if matches!(self.state.progress, Progress::Switch(_)) {
            TurnCounts {
                moments: self
                    .counts
                    .iter()
                    .map(|(&(turn, moment, question), &n)| {
                        let id = RollId {
                            turn,
                            moment,
                            occurrence: 1,
                            question,
                        };
                        (id, n)
                    })
                    .collect(),
                uses: self
                    .uses
                    .iter()
                    .map(|(&(at, effect), &n)| (at, effect, n))
                    .collect(),
            }
        } else {
            TurnCounts::default()
        };
        self.trace_rolls();
        let trace = std::mem::take(&mut self.recorder).finish();
        let thrown = self.dice.finish();
        StepOutput {
            state: self.state,
            log: self.log,
            rolls: thrown.records,
            consumed: thrown.consumed,
            unused: thrown.unused,
            trace,
        }
    }

    /// Everything the step produced before it stopped, with why.
    pub(crate) fn stop(mut self, error: StepError) -> StoppedStep {
        self.trace_rolls();
        let trace = std::mem::take(&mut self.recorder).finish();
        StoppedStep {
            error,
            log: self.log,
            rolls: self.dice.finish().records,
            trace,
        }
    }
}
