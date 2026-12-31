//! Fainting and the end of the battle: Showdown's faint queue, `resolveFaints`,
//! `checkWin` and `checkFainted`.
//!
//! A Pokémon whose HP reaches 0 doesn't faint straight away. Showdown queues it, and says
//! it fainted only when the queue is resolved: after an attack's hits, at the end of a
//! move, after each effect that acts at the end of the turn (not one that runs out,
//! whose end may have queued it, as Perish Song's does), and after each action. Each
//! Pokémon in the queue, in the order it was queued, writes its `faint` line, counts
//! toward its side's total of fainted Pokémon, runs Showdown's `Faint` event, ends its
//! ability (`ability_end.rs`), and loses everything that lasts only on the field, as a
//! Pokémon switching out does. The `Faint` event runs through the event runner
//! (`event_runner.rs`): the fainted Pokémon's own effects (`onFaint`), as Destiny Bond's
//! condition (`moves/destinybond.rs`), and its ally's (`onAllyFaint`), as Receiver. The
//! fainted Pokémon's conditions and its ally's ability can't tie, as their kinds differ,
//! and in doubles a Pokémon has one ally, so the event has no roll name. Illusion's
//! disguise drops then too, saying nothing (`illusion.rs`), but outside the event: its
//! `onFaint` could tie with an ally's ability, and its order can't change anything, as
//! nothing else reads the disguise before the ability ends. A Pokémon queued to faint by
//! one of these, as by Destiny Bond, faints in the same resolution, and the win is
//! checked afterwards even where it wouldn't have been. A move such as Explosion queues
//! its user to faint just after its `move` line, before it hits anyone (`self_destruct`).
//! Damage Showdown deals with `instafaint`, as Steel Beam's cost in the Showdown each
//! patch before 2026.6.17 is checked against, resolves the queue at once, starting with
//! the last queued (`instafaint`).
//!
//! Each Pokémon is queued with who made it run out of HP and whether a move did, as
//! Showdown's `faint` keeps its source and effect; a Pokémon already queued keeps the
//! first. Once the whole queue has fainted, unless the battle has just ended, the last
//! one's cause runs Showdown's `AfterFaint` event once, with how many were in the queue
//! (`after_faint.rs`), as Moxie raises its holder's Attack by that many.
//!
//! The battle is won when the other side has no Pokémon left, counting those queued to
//! faint as left until they do. If neither side has any left, Showdown gives the win to
//! the side whose Pokémon fainted last (`checkWin`), so both sides' last Pokémon fainting
//! together isn't a tie. It's a tie only if the check finds both sides empty with no
//! faint to go by, which nothing the engine has can lead to.
//!
//! At the end of a turn, each side that has a Pokémon to bring in marks its fainted
//! Pokémon on the field to be replaced, and its status becomes `fnt`
//! (`replacements.rs` brings the new ones in). A side with no one left to bring in
//! carries on with the slot empty in all but name: the fainted Pokémon stays there.
//! Before patch 2026.9.9, Showdown's `checkFainted` gave that side's fainted Pokémon the
//! status `fnt` too, though none is replaced.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::event_runner;
use crate::moves::Usable;
use crate::state::{MOST_ACTIVE_PER_SIDE, Progress};
use crate::{
    Arg, BattleResult, Handler, LineKind, PatchId, PokemonId, Position, SideId, StepError,
};

/// The first patch whose Showdown marks the fainted only on a side that has someone to
/// bring in.
const MARKED_ONLY_IF_REPLACED_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// What an effect does as its holder's ally faints: Showdown's `onAllyFaint`, called with
/// the holder and the Pokémon that fainted.
pub(crate) type AllyFaint = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<(), StepError>;

/// What an effect does as its holder faints: Showdown's `onFaint`, called with the holder
/// and the cause of its faint.
pub(crate) type OwnFaint = fn(&mut Battle<'_>, PokemonId, Queued) -> Result<(), StepError>;

/// A handler in the `Faint` event: the fainted Pokémon's own, or its ally's.
#[derive(Clone, Copy)]
enum FaintHook {
    Own(OwnFaint),
    Ally(AllyFaint),
}

/// A Pokémon queued to faint, with what made it run out of HP: Showdown's entry in its
/// `faintQueue`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Queued {
    /// The Pokémon to faint.
    pub target: PokemonId,
    /// Who made it run out of HP, if anyone is named: the user of the move that hit it,
    /// or the holder of the effect that hurt it.
    pub source: Option<PokemonId>,
    /// Whether a move did, as Showdown's `effect.effectType === 'Move'`.
    pub by_move: bool,
    /// Whether that move strikes later, as Future Sight does: Showdown's `futuremove`
    /// flag on the effect.
    pub future_move: bool,
}

impl Battle<'_> {
    /// Makes the user of a move such as Explosion faint, as Showdown's `faint`: straight
    /// to 0 HP, with no line until the faint is told (`use_move.rs` calls it just after the
    /// move line).
    pub(crate) fn self_destruct(&mut self, usable: &Usable, user: PokemonId) {
        if usable.data.selfdestruct == Some(ps_data::SelfDestruct::Always) {
            self.set_hp(user, 0);
            self.queue_faint(user, Some(user), true);
        }
    }

    /// Whether a Pokémon counts as fainted: out of HP, and no longer waiting to faint.
    pub(crate) fn fainted(&self, id: PokemonId) -> bool {
        self.state.pokemon(id).hp() == 0 && !self.queued_to_faint(id)
    }

    /// Whether a Pokémon is active on the field: Showdown's `isActive`. It isn't once
    /// it's off the field, revived in its slot and waiting there to switch back in
    /// (`Battle::inactive_in_slot`), or fainted, though a fainted Pokémon keeps its slot
    /// until it's replaced. A Pokémon waiting in the faint queue still is, as Showdown
    /// clears `isActive` only once it says the Pokémon fainted and its ability and
    /// item have ended. A Pokémon that isn't active ignores its ability and its item
    /// (`suppressed_abilities.rs`, `ignored_items.rs`), and an event on it asks its own
    /// effects only while it or the event's source is active (`event_holders.rs`).
    pub(crate) fn is_active(&self, id: PokemonId) -> bool {
        self.state.position(id).is_some()
            && !self.inactive_in_slot.contains(&id)
            && !self.fainted(id)
    }

    /// Whether a Pokémon is waiting in the faint queue.
    pub(crate) fn queued_to_faint(&self, id: PokemonId) -> bool {
        self.faint_queue.iter().any(|queued| queued.target == id)
    }

    /// Queues a Pokémon that has just run out of HP to faint, as Showdown's `faint`, with
    /// who made it, if anyone is named, and whether a move did. A Pokémon already queued
    /// keeps its first cause.
    pub(crate) fn queue_faint(&mut self, id: PokemonId, source: Option<PokemonId>, by_move: bool) {
        if !self.queued_to_faint(id) {
            let future_move = by_move
                && self.active_move.is_some_and(|active| {
                    self.patch.moves[active.id.as_str()]
                        .flags
                        .contains(&ps_data::MoveFlag::Futuremove)
                });
            self.faint_queue.push(Queued {
                target: id,
                source,
                by_move,
                future_move,
            });
        }
    }

    /// Showdown's `resolveFaints`: says each Pokémon in the queue has fainted, then, if
    /// `check_win`, ends the battle if a side has none left, and if it hasn't ended, runs
    /// the `AfterFaint` event for the last one. `if_none` checks for a win even if no one
    /// was queued.
    ///
    /// # Errors
    ///
    /// If an effect acting as a Pokémon faints returns one.
    pub(crate) fn resolve_faints(
        &mut self,
        mut check_win: bool,
        if_none: bool,
    ) -> Result<(), StepError> {
        if self.state.ended() {
            return Ok(());
        }
        if self.faint_queue.is_empty() {
            if if_none {
                self.check_win(None);
            }
            return Ok(());
        }
        let length = self.faint_queue.len();
        let mut last = None;
        while !self.faint_queue.is_empty() {
            // It's named on the field as it faints, and as its ability ends, so it leaves
            // the queue only then.
            let queued = self.faint_queue[0];
            let left = self.faint_queue.len();
            let id = queued.target;
            let shown = self.pokemon_ref(id);
            self.add(LineKind::Faint, vec![Arg::Pokemon(shown)]);
            self.write_fainted(id);
            self.faint_event(queued)?;
            self.drop_disguise(id);
            self.end_ability(id)?;
            self.faint_queue.remove(0);
            self.leave_field(id);
            // Showdown checks for a win after a faint that queued another, as Destiny
            // Bond's does, even where it wouldn't otherwise.
            if self.faint_queue.len() >= left {
                check_win = true;
            }
            last = Some(queued);
        }
        if check_win && self.check_win(last.map(|queued| queued.target)) {
            return Ok(());
        }
        if let Some(last) = last {
            self.after_faint(last, length)?;
        }
        Ok(())
    }

    /// Showdown's `damage` with `instafaint`, once `id` has lost HP from `before`: if
    /// that left it with none, the faint queue is resolved at once, the last queued
    /// first, and the win checked.
    ///
    /// # Errors
    ///
    /// If an effect acting as a Pokémon faints returns one.
    pub(crate) fn instafaint(&mut self, id: PokemonId, before: u16) -> Result<(), StepError> {
        if before == 0 || self.state.pokemon(id).hp() != 0 {
            return Ok(());
        }
        if let Some(last) = self.faint_queue.pop() {
            self.faint_queue.insert(0, last);
        }
        self.resolve_faints(true, false)
    }

    /// Showdown's `Faint` event for a Pokémon that has just fainted: its own effects that
    /// act then (`onFaint`), and its allies' (`onAllyFaint`), for each ally on the field
    /// with HP left, in the event runner's order.
    fn faint_event(&mut self, queued: Queued) -> Result<(), StepError> {
        let fainted = queued.target;
        // It's still on the field, waiting in the queue, so its own handlers are found,
        // but it's at 0 HP, so it isn't among its allies.
        let holders = self.event_holders(fainted, queued.source);
        let mut found = Vec::new();
        if holders.own {
            found = event_runner::on_pokemon(self, fainted, Handler::Faint, |hooks| {
                hooks.faint.map(|hook| (0, FaintHook::Own(hook)))
            });
        }
        for &ally in &holders.allies {
            found.extend(event_runner::on_pokemon(
                self,
                ally,
                Handler::AllyFaint,
                |hooks| hooks.ally_faint.map(|hook| (0, FaintHook::Ally(hook))),
            ));
        }
        self.run_untied_event(found, |battle, handler| {
            let holder = handler.pokemon().expect("only Pokémon act as one faints");
            match handler.hook {
                FaintHook::Own(run) => run(battle, holder, queued)?,
                FaintHook::Ally(run) => run(battle, holder, fainted)?,
            }
            Ok(ControlFlow::Continue(()))
        })
    }

    /// Resolves the faint queue after a move's hits, as Showdown does for status moves
    /// too, checking for a win only if the user has fainted.
    pub(crate) fn resolve_hit_faints(&mut self, user: PokemonId) -> Result<(), StepError> {
        let user_fainted = self.state.pokemon(user).hp() == 0;
        self.resolve_faints(user_fainted, false)
    }

    /// Resolves the faint queue at the end of a move, then checks for a win whether or
    /// not anyone fainted, as Showdown's `runMove` does.
    pub(crate) fn resolve_move_faints(&mut self) -> Result<(), StepError> {
        self.resolve_faints(true, false)?;
        if !self.state.ended() {
            self.check_win(None);
        }
        Ok(())
    }

    /// What Showdown does after each action: resolves the faint queue and checks for a win
    /// even if no one fainted, then checks for waiting effects (`Update`), which is a
    /// moment. Says whether the battle has ended, when nothing more happens.
    pub(crate) fn after_action(&mut self) -> Result<bool, StepError> {
        self.resolve_faints(true, true)?;
        if self.state.ended() {
            return Ok(true);
        }
        self.check_waiting()?;
        Ok(false)
    }

    /// Showdown's `checkWin`: ends the battle if a side has no Pokémon left, and says
    /// whether it did. `last` is the Pokémon that fainted last, if a faint led here.
    pub(crate) fn check_win(&mut self, last: Option<PokemonId>) -> bool {
        let left = SideId::ALL.map(|side| self.left(side));
        if left == [0, 0] {
            self.win(last.map(|id| id.side));
            return true;
        }
        for side in SideId::ALL {
            if left[side.foe().index()] == 0 {
                self.win(Some(side));
                return true;
            }
        }
        false
    }

    /// How many of a side's Pokémon haven't fainted.
    pub(crate) fn left(&self, side: SideId) -> usize {
        self.state
            .side(side)
            .lineup()
            .iter()
            .filter(|&&index| !self.fainted(PokemonId { side, index }))
            .count()
    }

    /// Ends the battle, won by a side or tied.
    fn win(&mut self, side: Option<SideId>) {
        self.add(LineKind::Spacer, Vec::new());
        match side {
            Some(side) => {
                let name = self.state.side(side).name().to_owned();
                self.add(LineKind::Win, vec![Arg::Text(name.into())]);
            }
            None => self.add(LineKind::Tie, Vec::new()),
        }
        self.state.progress = Progress::Ended(match side {
            Some(side) => BattleResult::Win(side),
            None => BattleResult::Tie,
        });
    }

    /// Showdown's `checkFainted`: marks the fainted Pokémon on the field of each side that
    /// has someone to bring in (of every side, before patch 2026.9.9), and gives the
    /// slots that have to be replaced, if any.
    pub(crate) fn mark_for_replacement(&mut self) -> Option<[[bool; 2]; 2]> {
        let mut slots = [[false; MOST_ACTIVE_PER_SIDE]; 2];
        for side in SideId::ALL {
            let replaced = self.can_bring_in(side);
            if !replaced && self.state.patch() >= MARKED_ONLY_IF_REPLACED_FROM {
                continue;
            }
            for (i, &slot) in self.state.slots().iter().enumerate() {
                let Some(id) = self.state.at(Position::new(side, slot)) else {
                    continue;
                };
                if self.fainted(id) {
                    self.write_marked_fainted(id, true);
                    slots[side.index()][i] = replaced;
                }
            }
        }
        slots.iter().flatten().any(|&s| s).then_some(slots)
    }

    /// Whether a side has a Pokémon off the field that hasn't fainted: Showdown's
    /// `canSwitch`.
    pub(crate) fn can_bring_in(&self, side: SideId) -> bool {
        self.state
            .side(side)
            .lineup()
            .iter()
            .skip(self.state.active_per_side())
            .any(|&index| !self.fainted(PokemonId { side, index }))
    }
}
