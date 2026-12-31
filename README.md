# ps-engine

A battle engine for Pokémon Champions, written in Rust. It's built to give the same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown), down to the order of events and the odds of every random roll.

It plays singles and doubles battles from team preview to the end.

## How it works

- **A battle is a value.** You give the engine a battle's state and both players' choices, and it returns the state at the next decision, with a log of what happened. The state you passed in doesn't change, so you can keep it and try something else from the same point.
- **You decide the luck.** The engine never makes a random choice of its own. Each critical hit, damage roll, random target and speed tie has a name, and comes back with its possible results and their odds. You can replay a turn and set any of them by name.
- **The same input always gives the same result.**
- **You can see why.** Each step can include a trace of the effects that ran, the rolls, and each damage calculation step by step.

## What it covers

- **Turns:** Showdown's order of play, with priority, Speed and ties.
- **Attacks:** damage, accuracy, critical hits, type effectiveness and side effects.
- **Switching:** by choice, forced by a move or an item, and to replace Pokémon that faint.
- **Conditions:** statuses such as paralysis, conditions such as confusion, weather, terrains, entry hazards, and others on a position, a side or the whole field.
- **Changes during a battle:** to stats, types, abilities, held items and formes, including Mega Evolution, Transform and Illusion.
- **Doubles:** spread moves, moves drawn to another target, and partners that swap places or act together.

Nearly every move, ability and item in Champions is ported. When a battle reaches a rare case that isn't, the engine stops with an error naming it instead of guessing. It doesn't check that teams are legal.

## How it's checked

Every change is tested against recordings of Showdown: battles written to test each mechanic, and random ones. New random battles are played every night to find differences that those miss.

- [Status page](https://ps-engine-parity.pages.dev/status.html): what matches Showdown so far.
- [Battle viewer](https://ps-engine-parity.pages.dev): each test battle, step by step.
- [parity/README.md](parity/README.md): how the checks work.

## Documentation

To read how to use the engine from Rust, with an example battle:

```sh
cargo doc -p ps-engine --open
```

[AGENTS.md](AGENTS.md) has the repo's layout, commands and rules for contributing.

## License

MIT. The battle behavior is derived from Pokémon Showdown, also MIT: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
