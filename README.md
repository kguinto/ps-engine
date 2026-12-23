# ps-engine

A battle engine for Pokémon Champions, written in Rust. It aims to give the same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown).

Early days. It plays singles and doubles battles from team preview to the end:

- Turns, in Showdown's order: switches, Mega Evolutions, then moves by priority and Speed, with speed ties, then the end of the turn.
- Attacks, with damage, critical hits, type effectiveness and accuracy, against one Pokémon or several, and hitting once or many times.
- Switching: chosen, forced by a move such as U-turn or Roar, and replacing a Pokémon that fainted, until one side has none left.
- Status conditions and confusion, and passing them on with Baton Pass.

Only part of Showdown's moves, abilities and items are ported. When a battle comes to one that isn't, it stops with an error naming it. [parity/status.md](parity/status.md) has the exact counts of what matches so far, and [ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev) shows each test battle step by step.

The crate's documentation covers the interface: `cargo doc -p ps-engine --open`.

## License

MIT. The battle behavior is derived from Pokémon Showdown, also MIT: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
