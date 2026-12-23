# ps-engine

A battle engine for Pokémon Champions, written in Rust. It aims to give the same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown).

Early days: a battle can be started, and turns played in which every Pokémon uses a status move, such as Swords Dance, an attack, such as Rock Slide, or switches out, until one side has no Pokémon left. Setting a battle up checks that everything in it exists in the game patch and works out stats and PP. The first step writes the log's header and team preview, and the second takes both teams, sends out the leads and asks for the first moves. Each step after that plays a turn: the switches, then Mega Evolutions, then the moves in order of priority and Speed, with speed ties, then the end of the turn. Pokémon that faint are replaced once the turn is over. Attacks hit with Showdown's damage, critical hits, type effectiveness and accuracy. U-turn, Volt Switch and Flip Turn switch their user out partway through the turn, and moves such as Roar and Dragon Tail drag in a Pokémon at random. The status conditions are burn, paralysis, toxic poison and sleep, from moves such as Will-O-Wisp, Thunder Wave, Poison Fang, Spore and Rest, and abilities such as Flame Body, and attacks such as Dynamic Punch can confuse. Baton Pass passes stat stages and conditions to the Pokémon coming in. Entry hazards hurt or poison the Pokémon that come onto their side, in order with the abilities and items that act then. Poison and freeze aren't supported yet, and only a few abilities, items and moves are ported. A battle stops with an error naming what it needed when it comes to one. Each step also gives back a trace of what the engine did, unless the caller turns it off: which effects' handlers ran, what changed, each roll, each order actions and handlers were put in with every tie met, and each damage calculation step by step.

[parity/status.md](parity/status.md) shows how much of Showdown's behaviour it matches so far, and [ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev) shows each test battle step by step.

The crate's documentation covers the interface: `cargo doc -p ps-engine --open`.

## Licence

MIT. The battle behaviour is derived from Pokémon Showdown, also MIT: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
