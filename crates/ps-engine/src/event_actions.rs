//! Actions of the turn that run an event on one Pokémon: Showdown's `event` choice. Only
//! White Herb adds them, before 2026.6.17, when Champions' `onAnyAfterMove` queues a
//! `WhiteHerb` event at order 99 after every move while its holder is on the field
//! (`effects/items/whiteherb.rs`).
//!
//! Order 99 puts them ahead of every move and switch still to come, but behind a
//! switch a player chooses partway through the turn (order 3) and the two actions
//! below that go ahead of them. So they run once the move's action is over, with its
//! faints, its check for waiting effects and any switch request it ends with, and
//! after the switch lines of the Pokémon that request brings in, but before their
//! effects of coming in, whose `runSwitch` action (order 101) is queued behind them
//! (`replacements.rs`). Each action is followed by its own check for waiting effects
//! (`Update`), a moment named after the holder (`t1:after-p2a`), and the moves still
//! to come are sorted again only after the last of them, at that moment, as Showdown
//! sorts its queue only when a move is next.
//!
//! Showdown's `insertChoice` puts each new action among those already queued by the
//! holder's Speed at that time, fastest first, without sorting them again. One tied
//! with another holder's goes at a random place among them, Showdown's
//! `random(first, last + 1)`: the roll `t1:after-p1a#2:event-place`, named after the
//! move's action and counted for every action queued, says how many of those tied go
//! ahead of it, each number as likely, and by default none do. Ties with the same
//! holder's own actions only, as when Dancer uses a move again in the action, change
//! nothing and roll nothing.
//!
//! A holder that leaves the field before its action has the action taken away, as
//! Showdown's `switchIn` cancels every action of the Pokémon going out. One that
//! fainted keeps it, and the action runs but finds no item to use.
//!
//! Only a move run as an action of the turn queues one, since Showdown runs `AfterMove`
//! only in `runMove`: a chosen move, Encore's or not, one moved up by Instruct or moved
//! last by Quash, and a move Dancer uses again inside that action. A move used from
//! inside another, as Copycat's or one Magic Bounce sends back, runs through `useMove`
//! and queues nothing of its own. Neither do the actions Encore adds for Counter, Mirror
//! Coat or Focus Punch (`beforeTurnMove` and `priorityChargeMove`), which run a callback
//! and no move. Champions has no Pursuit (ps-data has no `data/moves/pursuit.json`),
//! the one move Showdown runs outside an action of its own, so in the engine every
//! check is queued inside a move's action in `turn.rs`, and runs right after it or after
//! what goes ahead of it (below). If one is still queued as another move starts, other
//! than one moved up, or as the turn ends, the engine stops with an error naming it,
//! rather than run it in the wrong place.
//!
//! Two actions go ahead of them: a move moved up to go next (order 3, as after After You
//! or Instruct), and Counter's or Mirror Coat's action of its own after Encore changes a
//! move to it (`beforeTurnMove`, order 5). Behind a move moved up, the checks wait: the
//! next move is one, so Showdown sorts its whole queue at the end of the action, the
//! checks with it, by their holders' Speed then, and the moves are sorted at that moment
//! as usual. The move moved up then goes, its own checks are placed among those waiting,
//! by its holder's Speed, and they all run once its action is over, unless it moved up
//! another move in turn, which then goes first, so each holder may have two checks at
//! the next sort. Checks tied in Speed at a sort are shuffled by Showdown: the roll
//! `t1:after-p1a:event-order`, counted at every sort with a check in it, puts them in
//! order where two holders tie, as an order of positions that names a holder once for
//! each check, and by default keeps them in the order of their positions. Counter's
//! action goes before the checks, and since it isn't a move the queue isn't sorted
//! after it (`turn.rs`).
//!
//! The actions still to come are kept in saved state when a switch request stops the
//! turn (`TurnQueue`). Not ported, each stopping with an error naming it: checks waiting
//! through a switch request with a move moved up to go next, which would go before them
//! and the effects of those coming in; and a switch request for Revival Blessing with
//! checks waiting, which no Champions battle can reach before 2026.6.17, since no
//! Pokémon in regulation M-A has the move (`self_switch.rs`).

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects::white_herb_queued_check;
use crate::speed_sort::{Precedence, Ranked};
use crate::state::TurnQueue;
use crate::{Effect, ItemId, Moment, PokemonId, Question, RollId, RollValue, StepError, speed};

/// A queued White Herb check: its holder, and the holder's Speed for ordering when it
/// was queued, which places the actions queued after it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HerbCheck {
    pub holder: PokemonId,
    speed: i32,
}

impl Battle<'_> {
    /// Queues White Herb's check for `holder`, as Showdown's `insertChoice` places it
    /// among the checks already queued: after the faster ones, and at a random place among
    /// those tied with it, named `event-place` after the moment, which is counted for
    /// every check queued.
    pub(crate) fn queue_herb_check(&mut self, holder: PokemonId) -> Result<(), StepError> {
        let name = self.count_moment(Question::EventPlace);
        let speed = speed::action_speed(self, holder)?;
        let first = self
            .herb_checks
            .iter()
            .position(|queued| queued.speed <= speed)
            .unwrap_or(self.herb_checks.len());
        let last = self
            .herb_checks
            .iter()
            .position(|queued| queued.speed < speed)
            .unwrap_or(self.herb_checks.len());
        let tied = self.herb_checks[first..last].to_vec();
        let ahead = place(self, name, holder, &tied)?;
        self.herb_checks
            .insert(first + ahead, HerbCheck { holder, speed });
        Ok(())
    }

    /// The holders of the White Herb checks queued, in order.
    pub(crate) fn queued_herb_checks(&self) -> Vec<PokemonId> {
        self.herb_checks
            .iter()
            .map(|queued| queued.holder)
            .collect()
    }
}

/// How many of the checks `tied` with a new one for `holder` go ahead of it: Showdown's
/// random place among them, the roll `name`, each place as likely, and by default none.
/// Among only the holder's own checks, as after Dancer, the place changes nothing, and
/// nothing is rolled, as the harness names the pick only when another holder's is tied.
fn place(
    battle: &mut Battle<'_>,
    name: RollId,
    holder: PokemonId,
    tied: &[HerbCheck],
) -> Result<usize, StepError> {
    if tied.iter().all(|queued| queued.holder == holder) {
        return Ok(0);
    }
    let places: Vec<RollValue> = (0..=tied.len())
        .map(|n| RollValue::Number(u8::try_from(n).expect("a few checks are queued")))
        .collect();
    match battle.dice.sample(name, &places)? {
        RollValue::Number(n) => Ok(usize::from(n)),
        _ => unreachable!("a place is picked from numbers"),
    }
}

/// Runs the White Herb checks queued after a move's action, each as an action of its own,
/// then says whether the battle is over. A move moved up to go next goes first, so the
/// caller doesn't run them while one is waiting ([`sort_queued`]).
pub(crate) fn run_queued(battle: &mut Battle<'_>) -> Result<bool, StepError> {
    if battle.herb_checks.is_empty() {
        return Ok(false);
    }
    let holders = battle.queued_herb_checks();
    battle.herb_checks.clear();
    run(battle, &holders)
}

/// Sorts the White Herb checks still queued, by their holders' Speed now, as Showdown
/// sorts its whole queue before a move moved up to go next with checks waiting behind it.
/// Showdown records each one's Speed again first, which places the checks the move moved
/// up queues. Checks of holders no longer on the field were taken away as they left.
///
/// The roll `event-order` is counted at the moment whenever a check is left to sort,
/// tied or not, as the harness counts it at every sort with an event action in the queue.
/// Checks tied in Speed are shuffled by Showdown: where two holders' checks tie, the roll
/// settles every tied group, as an order of positions that names a holder once for each
/// of its checks, after a move moved up moved another up and each holder queued two.
/// Ties among one holder's own checks change nothing and roll nothing.
pub(crate) fn sort_queued(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let mut checks = std::mem::take(&mut battle.herb_checks);
    checks.retain(|queued| battle.state.position(queued.holder).is_some());
    if checks.is_empty() {
        return Ok(());
    }
    let name = battle.count_moment(Question::EventOrder);
    for queued in &mut checks {
        queued.speed = speed::action_speed(battle, queued.holder)?;
    }
    // Ties among one holder's own checks change nothing, so a stable sort will do.
    checks.sort_by_key(|queued| std::cmp::Reverse(queued.speed));
    let tied = checks.iter().enumerate().any(|(i, queued)| {
        checks[..i]
            .iter()
            .any(|other| other.speed == queued.speed && other.holder != queued.holder)
    });
    if tied {
        let herb = ItemId::new("whiteherb").map(Effect::Item);
        let items = checks
            .iter()
            .map(|queued| {
                let at = battle
                    .state
                    .position(queued.holder)
                    .expect("checks are kept only for holders on the field");
                let ranked = Ranked::new(Precedence::speed(queued.speed).order(99), at);
                herb.map_or(ranked, |herb| ranked.of(herb))
            })
            .collect();
        let order = battle.speed_sort(items, name)?;
        let mut left = checks;
        checks = order
            .into_iter()
            .map(|at| {
                let next = left
                    .iter()
                    .position(|queued| battle.state.position(queued.holder) == Some(at))
                    .expect("an order of the same positions");
                left.remove(next)
            })
            .collect();
    }
    battle.herb_checks = checks;
    Ok(())
}

/// Returns an error naming `place` if a White Herb check is still queued there, as when
/// a move run outside the turn's move actions queued it: it would otherwise run after
/// the next move, in the wrong place. Only a move moved up to go next may start with
/// checks waiting (`turn.rs`).
pub(crate) fn none_queued(battle: &Battle<'_>, place: &'static str) -> Result<(), StepError> {
    if battle.herb_checks.is_empty() {
        Ok(())
    } else {
        Err(StepError::Unported(Cow::Owned(format!(
            "White Herb's queued check still waiting {place}, before 2026.6.17"
        ))))
    }
}

/// Runs the White Herb checks kept with the rest of a turn that stopped for a switch,
/// taking them from it, and says whether the battle is over.
pub(crate) fn run_kept(
    battle: &mut Battle<'_>,
    queue: Option<&mut TurnQueue>,
) -> Result<bool, StepError> {
    let Some(queue) = queue else {
        return Ok(false);
    };
    let holders = std::mem::take(&mut queue.white_herb_checks);
    run(battle, &holders)
}

/// Runs White Herb checks in order, each as an action followed by its check for waiting
/// effects, and says whether the battle is over.
fn run(battle: &mut Battle<'_>, holders: &[PokemonId]) -> Result<bool, StepError> {
    for &holder in holders {
        let Some(at) = battle.state.position(holder) else {
            continue;
        };
        battle.moment = Moment::After(at);
        white_herb_queued_check(battle, holder)?;
        if battle.after_action()? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{Position, Rest, RollRecord, Rolls, sample_battle};

    /// Both Snorlax, tied in Speed: p1a's holds White Herb, and p2a's is given one.
    fn holders(battle: &Battle<'_>) -> (PokemonId, PokemonId) {
        let at = |position| battle.state.at(position).expect("on the field");
        (at(Position::P1A), at(Position::P2A))
    }

    fn name(battle: &Battle<'_>, moment: &str) -> RollId {
        format!("t{}:{moment}:event-place", battle.state.turn())
            .parse()
            .unwrap()
    }

    #[test]
    fn a_check_tied_with_another_holders_takes_a_named_place() {
        let state = sample_battle::holding("whiteherb");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        battle.moment = Moment::After(Position::P1A);
        let (a, b) = holders(&battle);
        battle.queue_herb_check(a).unwrap();
        assert!(battle.dice.records().is_empty());
        battle.queue_herb_check(b).unwrap();
        // As after Dancer: p1a's again, tied with its own and p2a's, so three places.
        battle.queue_herb_check(a).unwrap();
        let records = battle.dice.records();
        assert_eq!(records.len(), 2);
        let places = |record: &RollRecord| {
            record
                .options
                .iter()
                .map(|option| (option.value.clone(), option.odds.denominator))
                .collect::<Vec<_>>()
        };
        // Each place counts the moment, tied or not.
        assert_eq!(records[0].id, name(&battle, "after-p1a#2"));
        assert_eq!(
            places(&records[0]),
            vec![(RollValue::Number(0), 2), (RollValue::Number(1), 2)]
        );
        assert_eq!(records[1].id, name(&battle, "after-p1a#3"));
        assert_eq!(places(&records[1]).len(), 3);
        assert_eq!(records[1].default, RollValue::Number(0));
        // By default each goes ahead of those tied with it.
        assert_eq!(battle.queued_herb_checks(), vec![a, b, a]);
    }

    #[test]
    fn a_chosen_place_puts_a_check_behind_those_tied_with_it() {
        let state = sample_battle::holding("whiteherb");
        let mut chosen = BTreeMap::new();
        let id = format!("t{}:after-p1a#2:event-place", state.turn())
            .parse()
            .unwrap();
        chosen.insert(id, RollValue::Number(1));
        let rolls = Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        };
        let mut battle = Battle::new(&state, rolls, false);
        battle.moment = Moment::After(Position::P1A);
        let (a, b) = holders(&battle);
        battle.queue_herb_check(a).unwrap();
        battle.queue_herb_check(b).unwrap();
        assert_eq!(battle.queued_herb_checks(), vec![a, b]);
        assert!(battle.dice.records()[0].chosen);
    }

    #[test]
    fn ties_among_one_holders_own_checks_roll_nothing() {
        let state = sample_battle::holding("whiteherb");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        battle.moment = Moment::After(Position::P1A);
        let (a, _) = holders(&battle);
        battle.queue_herb_check(a).unwrap();
        battle.queue_herb_check(a).unwrap();
        assert!(battle.dice.records().is_empty());
        assert_eq!(battle.queued_herb_checks(), vec![a, a]);
    }
}
