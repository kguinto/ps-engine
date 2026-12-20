// The error a recording throws when a scenario's choices don't fit the battle
// Showdown played.
//
// A side can be given a choice when it isn't asked for one, or the other way round,
// or the battle can end before the choices do. With the scenario's own seed that's
// a mistake in the scenario. With another seed it's expected, because the battle goes
// differently: `cargo xtask parity find-seed` skips those seeds, and fails on any
// other error.

/** A scenario's choices don't fit the battle Showdown played. */
export class UnplayableChoices extends Error {}
