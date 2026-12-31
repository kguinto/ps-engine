//! The writes: the only code that changes a Pokémon or a side, each recording what it
//! changed in the step's trace as a [`Change`](crate::Change), and only when the value
//! differs. They're children of `state.rs`, which keeps the ways to reach a Pokémon or a
//! side mutably private, so the compiler holds everything else to them.
//!
//! They're the bottom layer: they write no log line and ask no effect. The operations
//! that effects call, such as damage (`hp_loss.rs`), healing (`changes.rs`), stat
//! changes (`stat_changes.rs`), items (`held_items.rs`, `item_transfer.rs`), numbering
//! (`numbering.rs`) and switching (`send_out.rs`), do those and come here to change the
//! state. Conditions are the one exception: `conditions/lifecycle.rs` changes a holder's
//! list of them, which only it can, and records its own changes.
//!
//! [`BattleState::apply`](crate::BattleState::apply) (`apply.rs`) makes a recorded change
//! again, for checking that the trace holds every write.

mod apply;
mod moves;
mod pokemon;
mod side;
mod status;
mod transform;
