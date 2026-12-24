//! Showdown's form of what the engine produces after a step: its raw log, its request
//! JSON and the parts of its state that are compared. The engine knows nothing of
//! Showdown's text formats, so they're all here, and use only its public types.

pub mod effect_orders;
pub mod log;
pub mod request;
pub mod snapshot;
pub mod text;
