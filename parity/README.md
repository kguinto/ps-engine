# Parity with Showdown

The engine has to give exactly the same results as
[Pokémon Showdown](https://github.com/smogon/pokemon-showdown). This folder holds
everything for checking that it does, against Showdown itself rather than against
what we remember of the games.

The idea is to play a battle on Showdown, write down everything that happened,
then give the engine the same battle and compare. Showdown's random numbers are
written down too, and the engine is given them, so luck can't explain a
difference. Recording battles and comparing them aren't built yet. What exists so
far is below.

## What's here

| Path | What it's for |
|---|---|
| `versions.toml` | The Showdown commit each game patch is checked against |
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

## Working on the harness

The harness is its own Node package. Install its tools once, without running any
install scripts, then check it the same way CI does:

```sh
npm --prefix parity/harness ci --ignore-scripts
npm --prefix parity/harness run format
npm --prefix parity/harness run lint
npm --prefix parity/harness run typecheck
```

`AGENTS.md` at the top of the repo has the rules that apply to both the Rust and
the TypeScript.
