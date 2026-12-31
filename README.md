# ps-engine

A battle engine for Pokémon Champions, written in Rust. It aims to match [Pokémon Showdown](https://github.com/smogon/pokemon-showdown) exactly, and is tested against recordings of it.

It plays singles and doubles from team preview to the end of the battle. Nearly every move, ability and item in Champions is ported. If a battle reaches something that isn't, the engine returns an error naming it. It doesn't check that teams are legal.

## Usage

```toml
[dependencies]
ps-engine = { git = "https://github.com/kguinto/ps-engine" }
```

### Start a battle

`BattleState::new` sets up a battle from two teams. `step` takes a state and both players' choices, and returns the state at the next decision.

```rust
use ps_engine::*;

fn pokemon(species: &str, ability: &str, moves: &[&str]) -> PokemonSet {
    PokemonSet {
        nickname: None,
        species: SpeciesId::new(species).unwrap(),
        gender: Some(Gender::F),
        shiny: false,
        ability: AbilityId::new(ability).unwrap(),
        item: None,
        nature: NatureId::new("adamant").unwrap(),
        stat_points: StatsTable { hp: 32, atk: 32, def: 0, spa: 0, spd: 0, spe: 2 },
        moves: moves.iter().map(|id| MoveId::new(id).unwrap()).collect(),
    }
}

let garchomp = pokemon("garchomp", "roughskin", &["earthquake", "rockslide"]);
let snorlax = pokemon("snorlax", "thickfat", &["bodyslam", "rest"]);

let battle = BattleState::new(&BattleSpec {
    regulation: RegulationId::new("M-D").unwrap(),
    patch: None, // the newest one
    game_type: GameType::Singles,
    players: [
        PlayerSpec { name: "Red".into(), team: vec![garchomp] },
        PlayerSpec { name: "Blue".into(), team: vec![snorlax] },
    ],
})?;

// The first step opens team preview. The next takes the Pokémon each player brings,
// by their place in the team.
let preview = step(&battle, &Choices::none(), Rolls::likeliest())?.state;
let team = SideChoice::Team(vec![0]);
let teams = Choices { p1: Some(team.clone()), p2: Some(team) };
let turn_1 = step(&preview, &teams, Rolls::likeliest())?.state;
```

### Play a turn

`phase` says what each player has to choose, and `check_choice` tests a choice without playing it. Moves are chosen by their place in the list.

```rust
if let Phase::Awaiting(requests) = turn_1.phase() {
    if let Request::Move { active, .. } = &requests.p1 {
        for option in &active[0].moves {
            println!("{}", option.id); // earthquake, rockslide
        }
    }
}

let first_move = SlotChoice::Move { index: 0, target: None, mega: false };
let choice = SideChoice::Slots(vec![first_move]);
check_choice(&turn_1, SideId::P1, &choice)?;

let choices = Choices { p1: Some(choice.clone()), p2: Some(choice) };
let played = step(&turn_1, &choices, Rolls::likeliest())?;

let snorlax = PokemonId { side: SideId::P2, index: 0 };
println!("{}", turn_1.pokemon(snorlax).hp()); // 267
println!("{}", played.state.pokemon(snorlax).hp()); // 89
```

`step` also returns the battle log (`played.log`) and a trace of what the engine did, including each damage calculation (`played.trace`).

### Set a random result

The engine doesn't generate random numbers. `Rolls::likeliest()` uses the most likely result of every roll, and `Rolls::list` takes random numbers from you. Either way, `played.rolls` lists the rolls that were made, with every possible result and its odds:

```rust
for roll in &played.rolls {
    println!("{} = {:?}", roll.id, roll.value);
}
```

```text
t1:p1a:earthquake:p2a:accuracy = Happens(true)
t1:p1a:earthquake:p2a:crit = Happens(false)
t1:p1a:earthquake:p2a:damage = Damage(93)
t1:p2a:bodyslam:p1a:accuracy = Happens(true)
t1:p2a:bodyslam:p1a:crit = Happens(false)
t1:p2a:bodyslam:p1a:damage = Damage(93)
t1:p2a:bodyslam:p1a:par = Happens(false)
```

To see what a different result would do, set it by name and play the turn again. `step` doesn't change the state it's given, so `turn_1` can be reused:

```rust
use std::collections::BTreeMap;

let crit: RollId = "t1:p1a:earthquake:p2a:crit".parse()?;
let chosen = BTreeMap::from([(crit, RollValue::Happens(true))]);
let rolls = Rolls { chosen: &chosen, rest: Rest::Likeliest };

let with_crit = step(&turn_1, &choices, rolls)?;
println!("{}", with_crit.state.pokemon(snorlax).hp()); // 15
```

For the rest of the API, run `cargo doc -p ps-engine --open`.

## Checking against Showdown

Every change is checked against recordings of Showdown: battles written to test one mechanic each, and random battles. A nightly job plays new random battles.

- [Status page](https://ps-engine-parity.pages.dev/status.html): what matches Showdown so far.
- [Battle viewer](https://ps-engine-parity.pages.dev): each test battle, step by step.
- [parity/README.md](parity/README.md): how the checks work.

## Contributing

[AGENTS.md](AGENTS.md) has the repo's layout, commands and rules.

## License

MIT. The battle behavior is derived from Pokémon Showdown, also MIT: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
