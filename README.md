# ps-engine

A battle engine for Pokémon Champions, written in Rust. It aims to give the same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown).

Early days. It plays singles and doubles battles from team preview to the end:

- Turns, in Showdown's order, with speed ties.
- Attacks, with damage, critical hits, type effectiveness and accuracy.
- Switching, including switches forced by moves such as U-turn and Roar or by items such as Eject Button and Red Card, and replacing Pokémon that faint.
- Mega Evolution, and other changes of forme, for the rest of the battle or until the Pokémon switches out.
- Transforming into a copy of another Pokémon, with its species, types, stats, moves, stat stages and ability, as Transform and Imposter do, until the Pokémon switches out.
- Pokémon disguised as another of their side's in the log, as Illusion does, until a hit or a change of ability breaks the disguise.
- Abilities given, swapped or suppressed mid-battle, by moves such as Skill Swap and Gastro Acid and by other abilities.
- Types changed or added mid-battle, by moves such as Soak and Forest's Curse and by abilities such as Protean, until the Pokémon switches out.
- Moves drawn away from the Pokémon they were aimed at, by moves such as Follow Me and abilities such as Lightning Rod, and partners swapping places, as with Ally Switch.
- A Pokémon going inside its partner, as Tatsugiri does with Commander, where moves can't reach it and it makes no choice until it comes back out.
- Stats shared or swapped mid-battle, by moves such as Power Split and Speed Swap, until the Pokémon switches out or changes forme.
- Held items taken, given, thrown or eaten mid-battle, by moves such as Trick, Knock Off and Fling and by abilities, and items ignored, as with Klutz.
- Entry hazards, which hurt, poison or slow Pokémon that switch in, and moves that clear them.
- Status conditions, such as paralysis and freezing, and partial support for confusion.
- Partial support for weather, terrains and other conditions on a position, a side or the whole field, such as an attack set to land there later.

Only part of Showdown's moves, abilities and items are ported. When a battle comes to one that isn't, it stops with an error naming it. [The status page](https://ps-engine-parity.pages.dev/status.html) has the exact counts of what matches so far, and [ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev) shows each test battle step by step.

The crate's documentation covers the interface: `cargo doc -p ps-engine --open`.

## License

MIT. The battle behavior is derived from Pokémon Showdown, also MIT: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
