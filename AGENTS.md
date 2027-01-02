# AGENTS.md

A battle engine for Pokémon Champions, written in Rust. It must give exactly the
same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown),
with every random result decided by the caller. Battles can be played from team
preview to the end, and nearly every move, ability and item in Champions is
ported. A battle that reaches something that isn't stops with an error naming it.

## Layout

| Path | What it's for |
|---|---|
| `GLOSSARY.md` | What the project's own terms mean, such as *mismatch* and *unported*. Use them in code and docs, and add a term when it's settled |
| `crates/ps-engine` | The engine. Knows nothing about Showdown's text formats |
| `crates/ps-engine/effects-with-code.txt` | The effects Showdown has code for, so the engine can tell one it hasn't ported from one with nothing to port. Written by `cargo xtask parity coverage`; never edit it by hand |
| `parity` | Everything for checking the engine against Showdown. Its README explains how |
| `parity/checker` | The `parity` crate. Compares the engine with recordings of Showdown. Holds everything about Showdown's text formats, and a copy of how Showdown turns a random number into a result, which its tests check against Showdown (the engine does that itself) |
| `parity/checker/tests/arithmetic.json` | Showdown's output, for tests. Written by `parity/harness`; never edit it by hand |
| `parity/checker/tests/example` | A scenario, its recording and the recording's trace, for the checker's tests. The recording and trace are written by `parity/harness`; never edit them by hand |
| `parity/files` | The `parity-files` crate. Where parity's files are, and how to read the two written by hand. `xtask` and `parity` share it, so it can't depend on `ps-engine` |
| `parity/harness` | TypeScript that runs inside Showdown and writes down what it does. `make-legal.ts` also rewrites scenarios so that their teams are legal |
| `parity/scenarios` | Battles to play on both Showdown and the engine |
| `parity/recordings` | What Showdown did in each scenario. Written by `parity/harness`; never edit them by hand |
| `parity/coverage-excluded.toml` | Showdown's code that no Champions battle can reach, or that the maintainer left out for now, so it isn't counted. Everything else is: ask before adding to it |
| `parity/versions.toml` | Which version of Showdown each game patch is checked against |
| `parity/showdown-code.txt` | Each function of Showdown's that a Champions battle can reach, with a hash of its source and the commit it was last checked against, so a change in Showdown shows. Written by `cargo xtask parity showdown-changes --write`; never edit it by hand. Adding a patch, moving the ps-data pin, and excluding a whole effect or function (or no longer excluding one) each need `--write` too: `parity/README.md` says why |
| `xtask` | Development commands, run as `cargo xtask <command>` |
| `.cache/parity/status` | How parity stands, made from the rest, so never committed: `status.md` and `status.json` (how much matches), written by `cargo xtask parity check --write`; `exercised.json` (which code of effects, and of Showdown's battle engine, the scenarios run, which ways their rolls went, and what they miss; random battles don't count, except for the damage roll) and `verified.json` (the same from only the scenarios the engine matches), written by `cargo xtask parity coverage`. CI makes them for every commit and keeps them as the `parity-status-<commit>` artifact; the site shows `main`'s as its [status page](https://ps-engine-parity.pages.dev/status.html) |
| `.github/scripts` | Scripts that CI's workflows run |

Game data comes from [ps-data](https://github.com/kguinto/ps-data), pinned to a
commit in `Cargo.toml`. Don't copy its data into this repo, and don't move the
pin as part of another change: new data can change battle results.

## Commands

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo nextest run --workspace --locked   # or cargo test
cargo test --workspace --doc --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo check -p ps-engine --target wasm32-unknown-unknown --locked
cargo deny check
actionlint                               # after changing a workflow
npm --prefix parity/harness run format   # these three need `npm ci --ignore-scripts` in parity/harness/
npm --prefix parity/harness run lint
npm --prefix parity/harness run typecheck
npm --prefix parity/harness test         # after `cargo xtask showdown fetch`
VIEWS=<folder> npm --prefix parity/harness run test:browser  # after changing the site's pages; see parity/README.md
```

Run the checks before you call a change done; CI runs all of them too.
`rust-toolchain.toml` sets the Rust version. `cargo nextest`,
`cargo deny` and `actionlint` are separate installs.

To get the versions of Showdown the engine is checked against (needs git, and
Node 26 or newer):

```sh
cargo xtask showdown fetch        # the newest patch's version, or name a patch
cargo xtask showdown fetch all    # every patch's version
cargo xtask showdown path         # where the newest patch's build is, or name a patch
```

After changing the harness, also run `cargo xtask harness check`, which records random
battles and checks that they play back the same.

Showdown is built in `.cache/showdown/<commit>/`, which is also the easiest place to read
Showdown's source.

### Parity

```sh
cargo xtask parity record turn/leftovers-fastest-first  # after adding or changing one
cargo xtask parity record                               # every scenario, and 1,000 random battles
cargo xtask parity coverage                             # update exercised.json, verified.json and the engine's effect list
cargo xtask parity make-legal --dry-run turn            # which scenarios can get legal teams; without --dry-run, rewrite them
cargo xtask parity make-legal --hints <folder> move     # the same, with rewrites written by hand, one per scenario
cargo xtask parity check                                # compare the engine with the recordings
cargo xtask parity check --write                        # and update status.md and status.json
cargo xtask parity check --compare <before> <folder>  # and write reports, as CI does
cargo xtask parity check --wasm                         # the same, as WebAssembly, with Wasmtime
cargo xtask parity fingerprint <file> [--same-as <file>]  # hash all the engine gives back, to compare runs
cargo xtask parity showdown-changes [<folder>]          # whether Showdown's code changed since it was checked
cargo xtask parity showdown-changes --write [<effect>...]  # accept it, once the port is checked again
cargo xtask parity showdown-changes --older              # how each older patch's build differs from the newest's
cargo xtask parity explore <count> [--from <n>] [--minutes <m>]  # new random battles, grouped by first difference
cargo xtask parity keep <number> <scenario>             # save one of them as a scenario, to cut down
cargo xtask parity nightly-issue <report.json> ...       # what the nightly run tells GitHub, as its workflow runs it
cargo xtask parity view attack/life-orb [--html]        # a battle step by step, to see why it differs
cargo xtask parity views                                # pages for every scenario and effect
cargo xtask parity views --data <folder>                # only their data, as CI does
cargo xtask parity site main <data> <folder> [<status.md>]  # the website of views, from that data
cargo xtask parity site preview <data> <folder> ...     # a PR's website, with only what differs from main
```

`.github/workflows/parity-site.yml` publishes the website,
[ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev), and a preview for each PR. It
runs with a Cloudflare token, so it must never check out or run a PR's code.

Two workflows run on a schedule, and can be started by hand: `nightly-random-battles.yml` plays
new random battles (`explore`) and opens an issue labeled `nightly-battles` when any differ, and
`showdown-changes.yml` checks Showdown's latest commit every day for changes to code the engine
was ported from. `parity/README.md` explains both.

A new scenario's teams have to be legal, as Showdown's validator judges them: six Pokémon on each
side, each with an ability and moves it can have, and no species or item twice on a side.
`make-legal` rewrites older ones, and parity/README.md says how it decides that one still tests
the same thing.

A scenario's `expect` lists text its log has to have. If that depends on luck, such as a
critical hit, `cargo xtask parity find-seed <scenario>` finds a seed that gives it. Read the
recording afterwards, with `cargo xtask parity view`, to make sure it shows what the scenario
is for.

The files that say how parity stands (`status.md`, `status.json`, `exercised.json` and
`verified.json`) aren't committed, so a PR never regenerates them, even after merging `main`.
CI makes them for each commit, compares them with the base's, and puts the comparison in a
comment on the PR and in the parity job's summary. To see them locally, they go in
`.cache/parity/status/`: record everything once, then run `cargo xtask parity check --write`,
`cargo xtask parity coverage` (which reads the status, to tell what's verified), and
`cargo xtask parity check --write` again (the status page shows what's verified). A plain
`cargo xtask parity check` compares with the last status written there.

To read a commit's numbers from CI, such as a PR's head (any commit with a finished parity
job):

```sh
sha=<commit>; run=$(gh run list -w ci.yml -c "$sha" --json databaseId -q '.[0].databaseId')
gh run download "$run" -n "parity-status-$sha" -D "/tmp/parity-$sha"
cat "/tmp/parity-$sha/comparison.md"   # the PR comment's counts; status.md has everything
```

The random battles are kept in `.cache/`, because their numbers are enough to make them
again. A scenario that has matched must keep matching: CI fails if one that matched on the
base no longer does, or if something verified there no longer is.

## Rules

- **Match Showdown, even where it looks wrong.** Rounding, ordering, priority
  numbers and the number of random rolls all matter. Read Showdown's source
  rather than relying on memory of the games.
- **Same behavior, our own structure.** Don't translate Showdown's code line by
  line.
- **Randomness is an input.** The engine never makes a random choice of its own,
  and never reads the clock, files or environment.
- **The engine never stops for a random pick.** Wherever Showdown picks at
  random, such as a target or a tie, the engine names the roll, lists every
  option with Showdown's odds, and takes a predictable default unless the
  caller sets it, so a caller can replay the turn with the result it chooses.
  Parity checks still set Showdown's own pick by name, so the harness has to
  give it the same name. A random pick isn't something unsupported: code that
  still stops at one is to be fixed, not copied. The one exception is a tie
  whose order can't change any battle. It runs in a fixed order with no roll,
  if Showdown's code shows that at most one of the tied effects can ever act.
  Allow each pair by name, say why in the module's doc comment, and add a test
  for any part that depends on ps-data. Any other tie without a roll name is
  still an error.
- **Roll names are unstable until the first release.** Saved data refers to
  them, so rename or remove one only on purpose, and say why in a
  `## Roll names changed` section of the PR body (CI fails without it). CI reads
  the body from the event, so adding the section later doesn't re-run the check,
  and neither does "Re-run jobs": push a commit, or close and reopen the PR. To be
  revisited after the first release. `crates/ps-engine/src/roll_name.rs` describes
  them, and `crates/ps-engine/roll-names.txt` lists them: add a line for a new
  one.
- **Same input, same output.** Don't iterate over a `HashMap` or `HashSet` where
  the order can reach a result. Use whole numbers, not floats.
- **Say what isn't supported.** Return an error naming it rather than guessing.
- **No `unsafe`.** The workspace forbids it.
- **Champions only.** Don't add mechanics that Champions doesn't use.
- **Only the battle engine.** App features, such as importing teams, showing logs
  or loading replays, belong in the apps that use it.
- **Keep the docs current.** When a change affects something the README, this
  file or a doc comment describes, update it in the same change. The README
  describes the engine at the level of mechanics and never lists which moves,
  abilities or items are ported (the [status page](https://ps-engine-parity.pages.dev/status.html) has the counts); a move named
  as an example of a mechanic is fine. A PR changes it only when it adds a new
  kind of mechanic, or makes a claim in it untrue. The crate-level doc in
  `crates/ps-engine/src/lib.rs` and every other module doc follow the same rule:
  describe the mechanism, and point to the folder and to the status page for
  what's ported, without listing the moves, abilities or items handled.

## Code style

- `rustfmt` defaults, and Clippy's pedantic lints. If a lint is wrong for a case,
  allow it there with a reason.
- In `parity/harness`, Prettier formats and Oxlint lints. Oxlint's rules are
  mostly ESLint's, under the same names. It's used instead of ESLint because
  `typescript-eslint` doesn't support TypeScript 7. Airbnb's rules are on, plus
  typescript-eslint's rules that use types, braces on every block, and a blank
  line around every block that spans several lines. A rule is left out, or
  allowed on a single line, only for a reason beyond taste, written next to it.
  `npm run lint -- --fix` adds missing braces and blank lines; run
  `npm run format` after it.
- Every source file starts with a comment that lets someone decide whether they
  need to read the rest. Say what the file is for, how it works in outline, and
  anything that isn't obvious from the code: why it's done this way, what it
  can't do, and what it relies on. Name what it reads and writes, and what runs
  it, when that's not clear. Scripts end it with their usage lines. A few lines
  is enough for a small file; a file that does something subtle needs a few
  paragraphs.
- One job per file. When a file starts doing a second job, or is about to grow
  by another of the same kind (another calculation, another command), split it
  in the change that adds it, not later. Over about 400 lines of code, not
  counting tests, check whether a file has more than one job. That's a prompt
  to check, not a limit.
- Name a file, module, command or type for what it holds. It shouldn't differ
  from a neighbor only by a suffix or a letter (`trace.ts` and `tracing.ts`,
  `view` and `views`). Don't use generic names such as `utils`, `helpers` or
  `common`.
- Look at the neighbors first. Before adding a file, read the names already in
  its folder; before adding a command, read the usage list.
- Use US spelling (license, behavior, color, -ize) in docs, comments and names.
- Every public item has a doc comment.
- Other comments explain why, not what. Only refer to things in this repo or
  public links.
- In the harness:
  - The opening comment uses `//`.
  - Every exported function, class, interface and constant has a `/** */` doc
    comment.
  - Doc comments follow [TSDoc](https://tsdoc.org): no types in them, since
    TypeScript has those. Use tags such as `@param` only when they add something.

Tools check some of this. In Rust, `missing_docs` requires doc comments on public
items. In the harness, `npm run lint` checks the tags in doc comments. Nothing
checks that a file's opening comment says enough, that a file does one job, or
that names can be told apart, or finds a TypeScript export without a doc
comment, so check those yourself.

## Commits and PRs

### Branches

Never commit to `main`. Work on a branch named
`<github-username>/<short-kebab-case>`, such as `kguinto/stub-engine` (get the
username with `gh api user -q .login`). One topic per branch: don't add unrelated
changes to an open PR.

### Commits

- Add files by name rather than `git add -A`, and never stage secrets.
- Subject: imperative, under 70 characters, naming the change rather than the
  files.
- Body, wrapped at 72 columns: why the change was needed, what it does, and its
  effect on battle results, if any.
- If an agent co-wrote the commit, end with a trailer naming it, e.g.
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

PRs are squash-merged, so the PR title becomes the commit subject and should read
as one.

### Pull requests

Push with `git push -u origin <branch>`, then open with `gh pr create`, passing
the body through a heredoc so its formatting survives. Finish by giving the PR
URL.

- `## Summary`: one bullet per distinct change, leading with the part it touches.
- `## Test plan`: a checklist of what was actually run, with results, not
  intentions. Leave an item unchecked, with a note, if it couldn't be run.
- If an agent helped, end with a line saying so and what it did.

For example:

```markdown
## Summary

- **Dependencies (`deny.toml`)**: allow the BSD-3-Clause license, which a new
  dependency uses.

## Test plan

- [x] `cargo deny check` passes, and fails without the change
- [x] `cargo nextest run --workspace --locked` (12 pass)
- [ ] `actionlint`: not run, no workflow changed

🤖 Co-written with [Claude Code](https://claude.com/claude-code): the license
change, checks and PR description
```

### Workflows

Pin every action to a full commit hash, with its version in a comment. A tag can
be moved to different code.
