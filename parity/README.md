# Parity with Showdown

The engine has to give exactly the same results as
[Pokémon Showdown](https://github.com/smogon/pokemon-showdown). This folder holds
everything for checking that it does, against Showdown itself rather than against
what we remember of the games.

The idea is to play a battle on Showdown, write down everything that happened,
then give the engine the same battle and compare. Showdown's random numbers are
written down too, and the engine is given them, so luck can't explain a
difference. The harness can record battles; the checker can't compare them with
the engine yet. What exists so far is below.

## What's here

| Path | What it's for |
|---|---|
| `versions.toml` | The Showdown commit each game patch is checked against, and the newest regulation played in it |
| `harness/` | TypeScript that runs inside a build of Showdown and writes down what it does |
| `checker/` | The `parity` crate: the Rust side, which reads what the harness writes |

### Showdown's versions

Each game patch is checked against one Showdown commit, listed in
`versions.toml`. Showdown is downloaded and built on demand, never copied into
this repo:

```sh
cargo xtask showdown fetch        # the newest patch's version, or name a patch
cargo xtask showdown fetch all    # every patch's version
cargo xtask showdown path         # where the newest patch's build is, or name a patch
```

Builds go in `.cache/showdown/<commit>/`, which is also the easiest place to read
Showdown's source. Building needs git and Node 22.18 or newer.

### Random numbers

Showdown never uses a random number directly: it draws a 32-bit number and turns
it into a result, such as a damage roll from 16 options. The engine has to do the
same with the same number, or the two battles part ways.

`checker/src/arithmetic.rs` does that conversion. Its tests compare it with
`checker/tests/arithmetic.json`, which `harness/src/arithmetic-reference.ts`
writes by asking Showdown. That file is Showdown's output: don't edit it by hand.
To write it again:

```sh
node parity/harness/src/arithmetic-reference.ts "$(cargo xtask showdown path)" \
  > parity/checker/tests/arithmetic.json
```

### Recording a battle

`harness/src/recorder.ts` plays a battle on Showdown one decision at a time. For
each one it writes down the choices, every number Showdown drew, the log, what
each side is asked next, and the parts of the battle's state that are compared.

Showdown often breaks ties where the order can't matter, and the engine won't
roll for those, so the two can't share one list of numbers for them. Instead,
`harness/src/names.ts` records each tie's order, and each random target, under
the engine's name for that roll, such as `t3:after-p2a:move-order`. The engine is
given those by name. The names are described in the engine, in
`crates/ps-engine/src/rolls.rs`.

To check the harness itself, record random battles with legal teams on every
Showdown that's built, play each one again from its recorded numbers, and expect
exactly the same recording:

```sh
cargo xtask harness check         # 100 battles for each version, or give a number
```

It fails if a battle doesn't play back the same, or if it uses a name twice.

## Working on the harness

The harness is its own Node package. Install its tools once, without running any
install scripts, then check it the same way CI does:

```sh
npm --prefix parity/harness ci --ignore-scripts
npm --prefix parity/harness run format
npm --prefix parity/harness run lint
npm --prefix parity/harness run typecheck
npm --prefix parity/harness test        # needs `cargo xtask showdown fetch` first
```

`AGENTS.md` at the top of the repo has the rules that apply to both the Rust and
the TypeScript.
