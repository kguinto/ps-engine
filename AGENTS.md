# AGENTS.md

A battle engine for Pokémon Champions, written in Rust. It must give exactly the
same results as [Pokémon Showdown](https://github.com/smogon/pokemon-showdown),
with every random result decided by the caller. It is at an early stage: the
crates are still empty.

## Layout

| Path | What it's for |
|---|---|
| `crates/ps-engine` | The engine. Knows nothing about Showdown's text formats |
| `crates/parity` | Compares the engine with recordings of Showdown. Holds everything about Showdown's text formats and random number generators |
| `xtask` | Development commands, run as `cargo xtask <command>` |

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
```

CI runs all of these. `rust-toolchain.toml` sets the Rust version. `cargo nextest`,
`cargo deny` and `actionlint` are separate installs.

## Rules

- **Match Showdown, even where it looks wrong.** Rounding, ordering, priority
  numbers and the number of random rolls all matter. Read Showdown's source
  rather than relying on memory of the games.
- **Same behaviour, our own structure.** Don't translate Showdown's code line by
  line.
- **Randomness is an input.** The engine never makes a random choice of its own,
  and never reads the clock, files or environment.
- **Roll names are permanent.** Saved data refers to them, so don't rename or
  remove one unless asked.
- **Effects answer or use shared operations.** A move, ability or item either
  answers a question without changing anything, or changes the battle through a
  shared operation. It never edits state directly.
- **Same input, same output.** Don't iterate over a `HashMap` or `HashSet` where
  the order can reach a result. Use whole numbers, not floats.
- **Say what isn't supported.** Return an error naming it rather than guessing.
- **No `unsafe`.** The workspace forbids it.
- **Champions only.** Don't add mechanics that Champions doesn't use.
- **Only the battle engine.** App features, such as importing teams, showing logs
  or loading replays, belong in the apps that use it.

## Code style

- `rustfmt` defaults, and Clippy's pedantic lints. If a lint is wrong for a case,
  allow it there with a reason.
- Every public item has a doc comment, and each module starts with a short one
  saying what it covers.
- Comments explain why, not what. Only refer to things in this repo or public
  links.

## Commits and PRs

### Branches

Never commit to `main`. Work on a branch named
`<github-username>/<short-kebab-case>`, such as `kguinto/stub-engine`. One topic
per branch.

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

- `## Summary`: one bullet per distinct change, leading with the part it touches.
- `## Test plan`: a checklist of what was actually run, with results. Leave an
  item unchecked, with a note, if it couldn't be run.
- If an agent helped, end with a line saying so.

### Workflows

Pin every action to a full commit hash, with its version in a comment. A tag can
be moved to different code.
