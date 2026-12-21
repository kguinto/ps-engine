# ps-engine

A battle engine for Pokémon Champions, written in Rust. It aims to give the same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown).

Early days: no battle can be played yet. A battle can be set up, which checks that everything in it exists in the game patch and works out stats and PP, but the first step returns an error.

[parity/status.md](parity/status.md) shows how much of Showdown's behaviour it matches so far, and [ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev) shows each test battle step by step.

The crate's documentation covers the interface: `cargo doc -p ps-engine --open`.

## Licence

MIT. The battle behaviour is derived from Pokémon Showdown, also MIT: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
