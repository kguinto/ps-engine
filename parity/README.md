# Parity with Showdown

The engine has to give exactly the same results as
[Pokémon Showdown](https://github.com/smogon/pokemon-showdown). This folder holds
everything for checking that it does, against Showdown itself rather than against
what we remember of the games.

The idea is to play a battle on Showdown, write down everything that happened,
then give the engine the same battle and compare. Showdown's random numbers are
written down too, and the engine is given them, so luck can't explain a
difference. Both halves exist, but the engine can only play part of a battle so far: it
plays team preview, sends out the leads, and plays turns of status moves, of attacks,
and of switches, with knockouts, replacements and the end of the battle. It stops at
the first thing it doesn't support, naming it. The
[status page](https://ps-engine-parity.pages.dev/status.html) shows how far it's got, and
[ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev) shows every scenario step
by step.

## What's here

| Path | What it's for |
|---|---|
| `versions.toml` | The Showdown commit each game patch is checked against, and the newest regulation played in it |
| `harness/` | TypeScript that runs inside a build of Showdown and writes down what it does |
| `checker/` | The `parity` crate: plays each recording on the engine and finds the first difference |
| `files/` | The `parity-files` crate: where all of this is kept, and how to read `versions.toml` and `coverage-excluded.toml`. `cargo xtask` and the checker share it |
| `scenarios/` | Battles to play on both Showdown and the engine |
| `recordings/` | What Showdown did in each scenario. Written by the harness: don't edit them by hand |
| `coverage-excluded.toml` | Code left out of `exercised.json`, because no Champions battle can reach it, or the maintainer left it out for now |
| `showdown-code.txt` | Each function of Showdown's that a Champions battle can reach, with a hash of its source and the commit it was last checked against. Written by `cargo xtask parity showdown-changes --write`: don't edit it by hand |

The files that say how parity stands are made from these, so they aren't committed. They go
in `.cache/parity/status/`, which Git ignores:

| File | What it's for |
|---|---|
| `exercised.json` | Which code of effects and of the battle engine the scenarios run on Showdown, and which ways their rolls went. Written by `cargo xtask parity coverage` |
| `verified.json` | The same, from only the scenarios the engine matches: what's verified. Written by `cargo xtask parity coverage`, from `status.json` |
| `status.md`, `status.json` | How much matches. Written by `cargo xtask parity check --write` |

CI makes all four for every commit (see [In CI](#in-ci)).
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
Showdown's source. Building needs git and Node 26 or newer.

To check a new patch, add its commit and regulation to `versions.toml` and fetch
it. Then read the new build's `config/formats.ts`: when a new regulation arrives,
Showdown can move the one before it onto a mod of its own (such as
`championsregmb`), which the engine refuses. Update `OWN_MODS` in
`crates/ps-engine/src/regulation_mod.rs` to match the build, and set its
`CHECKED_THROUGH` to the new patch. A test fails while ps-data has a patch newer
than `CHECKED_THROUGH`, so moving the ps-data pin can't skip this. Last, run
`cargo xtask parity showdown-changes`, check the port of each function it names, and run it
again with `--write` (see [When Showdown changes](#when-showdown-changes)).

### When Showdown changes

The engine is ported from one version of Showdown's code. When Showdown changes a function
that a battle can reach, the port has to be checked again, so `showdown-code.txt` lists each
one with a hash of its source and the commit it was last checked against:

```sh
cargo xtask parity showdown-changes              # against the newest patch's build
cargo xtask parity showdown-changes <folder>     # against another build, such as Showdown's latest
cargo xtask parity showdown-changes --write      # accept every change, once the port is checked
cargo xtask parity showdown-changes --write ability:intimidate engine:battle  # or only these
cargo xtask parity showdown-changes --older      # how each older patch's build differs from the newest's
```

The functions are those coverage measures (see [What the scenarios test](#what-the-scenarios-test)):
every function of every effect, and every method of the battle engine and handler of the
regulation's rules, using the newest patch's regulation even for a build in another folder.
`harness/src/function-sources.ts` lists them with coverage's own code.
Whatever `coverage-excluded.toml` leaves out as a whole, an effect or a function, isn't listed,
unless it's `left-out`, which a battle can reach. A function's hash is of its source in the
build, with every run of whitespace made one space. That's the source as the build's
JavaScript has it, which keeps some of Showdown's comments, so a change to only such a comment
is a false alarm. Runs of whitespace inside a string are made one space too, so a change to
only the spacing in a string goes unseen, which is harmless for telling when code changed: a
string that reaches the log is still checked against the recordings.

The check fails if any function's hash differs, or one is new or gone, and names each. When
the build of the commit a changed function was checked against is still in `.cache/showdown/`,
it writes both versions of each into `.cache/parity/showdown-changes/`, for
`git diff --no-index`, and it links to GitHub's diff between the two commits. A line's commit
only changes when `--write` accepts a new hash, so it says which version the port was last
checked against. A change to how Showdown builds its JavaScript also changes hashes: check the
port again and write the file.

`.github/workflows/showdown-changes.yml` runs the check on Showdown's latest commit every day.
`--write` only accepts the newest patch's code, so a later change stays listed until the next
patch. The run therefore fails only the first time it sees a set of changes, and after that
just lists them in its summary.

`--older` compares the same functions between each older patch's build and the newest's, by
hash, each listed with its own patch's regulation, so the maintainer can say of each difference
whether the game changed or Showdown was fixed. For each patch it gives how many functions are
the same, names those that differ and those only one side has, links to GitHub's diff between
the commits, and writes each of those functions into
`.cache/parity/older-patch-changes/<patch>/`, the older build's under `before` and the newest's
under `after`, for `git diff --no-index`. The effects listed are the pinned ps-data's, which
has every patch's, so an older build lacks some, such as an ability added since: they're
skipped and named, and their functions are counted and listed apart from the newest's other
functions that the older build doesn't have. It's a report: it fails only if a build can't be
listed, and it leaves `showdown-code.txt` alone. Builds that aren't there are named;
`cargo xtask showdown fetch all` builds them.

Three changes in this repo change what's listed, so the check fails after them until
`cargo xtask parity showdown-changes --write` is run, once the port of each function it names
is checked:

- **Adding a patch to `versions.toml`:** the newest patch's build and regulation are what's
  compared, so each function of the new build whose source differs is changed, and each one
  that it or its regulation's rules add or drop is new or gone. `--write` gives those the new
  patch's commit. A function whose hash is the same keeps its line and its old commit, so if
  none differs, the file stays as it is.
- **Moving the ps-data pin:** the effects listed are ps-data's, so an ability, item or move
  that the pin adds or drops makes its functions new or gone. A dropped move's
  condition stays listed, since another move can start it.
- **Excluding a whole effect or a whole function in `coverage-excluded.toml`, or no longer
  excluding one:** its functions drop out as gone, or come back as new. An exclusion of kind
  `left-out`, or of only some blocks of a function, changes nothing, since those functions
  stay listed.

Two rarer changes do the same:

- **Changing how functions are found or hashed:** the harness's finders (`effects.ts`,
  `engine-code.ts` and `function-sources.ts`) decide what's listed, and `code_hashes::hash` in
  `xtask` makes every hash, so a change to either can make functions new, gone or changed.
- **Changing the newest patch's commit or regulation in `versions.toml` without adding a
  patch:** another commit is another build to compare, and another regulation has other rules,
  whose handlers are new or gone.

The check compares only the newest patch's build: older patches' commits are pinned, so their
code can't change. Recording everything runs the check too, so CI fails if the newest build's
code isn't as the file says. To see how an older patch's build differs from the newest's, use
`--older`, above.

### Random numbers

Showdown never uses a random number directly: it draws a 32-bit number and turns
it into a result, such as a damage roll from 16 options. The engine has to do the
same with the same number, or the two battles part ways.

The engine's `crates/ps-engine/src/arithmetic.rs` does that conversion. Its tests
compare it with `checker/tests/arithmetic.json`, which `harness/src/arithmetic-reference.ts`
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
`crates/ps-engine/src/roll_name.rs`.

To check the harness itself, record random battles with legal teams on every
Showdown that's built, play each one again from its recorded numbers, and expect
exactly the same recording. `harness/src/playback.ts` plays a recording again, and
checking, coverage and the viewer all use it:

```sh
cargo xtask harness check         # 100 battles for each version, or give a number
```

It fails if a battle doesn't play back the same, or if it uses a name twice. Recording
a scenario fails for the same reasons.

### Scenarios

A scenario is a battle written out in full: the regulation and patch, both teams,
each choice in Showdown's syntax, and a seed for Showdown's random numbers. Its
`expect` lists text the log has to have, so that it's known to show what it's
for. Where that depends on luck, such as a critical hit, `find-seed` tries seeds
until one gives it:

```sh
cargo xtask parity record attack/crit-ignores-defense-boost      # after adding or changing one
cargo xtask parity find-seed attack/crit-ignores-defense-boost
```

A scenario is a doubles battle unless its `game_type` is `singles`, which plays it in
Showdown's BSS format for the regulation, and on the engine as singles. Random battles are all
doubles.

A step's choices can list some that Showdown refuses, tried in order before the real ones, each
with one side's choice: `"refused": [{ "p1": "move 1, switch 3" }]`. Recording fails if
Showdown accepts one. For each, the recording keeps whether Showdown called it invalid (it
could never work) or unavailable (it can't right now), its message, and the request afterwards,
which for the last active Pokémon on a side can show something it was only told by trying, such
as being trapped. Showdown calls a refusal unavailable exactly when it changes the request,
which it then sends again marked `update`. The checker tries each on the engine first: it has to
refuse it as the same kind, and the side's request afterwards has to be the same. The message
isn't compared. An unavailable refusal gives back the engine's state with what it showed, and
the next refusal and the step are played from there.

Once the battle is over, one last step can have refused choices and nothing else.

Refused choices are only tried before both sides choose. The engine takes both sides' choices
for a turn at once, so how they're collected is up to the harness or app around it: taking
them one player at a time, and taking one back or choosing again after it, including
Showdown's "Can't undo" refusal (#200), and `testfight`, which Showdown refuses with no
error, only a new request, while a Pokémon may be locked into a move (#249). Recording fails on
a refusal with no error. Showdown's code for these is left out of coverage.

If a scenario is written to test particular effects, its `subjects` name them, such as
`["item:leftovers"]`. Other effects can run in it too: Immunity runs in most scenarios, only
because Snorlax is in them. A scenario about a rule, such as turn order, has no subjects.
`cargo xtask parity coverage` fails if a subject doesn't run in its scenario on the newest
Showdown, so a scenario for an older patch can't have any.

Scenarios are grouped by the part of a battle they test, in the order the engine is
built: `start/`, then `turn/` for turns without attacks, then `attack/`. One written to
test a single effect goes in the folder for its kind: `item/`, `ability/`, `move/` or
`condition/`. A large group of effects that work the same way has its own folder, such
as `mega-stone/`. Each is named for what happens, subject first, so that the name says
what it shows without opening the file: `turn/leftovers-fastest-first`, not
`turn/leftovers`. One about a single effect starts with that effect's name. A scenario's
recording has the same path under `recordings/`, so renaming one means moving both;
recording again isn't needed, since a recording notes what the scenario says, not where
it is.

A new scenario's teams have to be legal in its regulation and patch, as Showdown's own team
validator judges them: six Pokémon on each side with abilities and moves they can have, no
species or item twice on a side, and legal Stat Points. Showdown plays teams that aren't, since
the harness doesn't ask the validator, so nothing fails yet if one isn't. Many older scenarios
aren't legal, and `make-legal` rewrites them:

```sh
cargo xtask parity make-legal --dry-run             # what it can and can't rewrite, and why
cargo xtask parity make-legal turn/order-by-speed   # rewrite and record one, or a folder
cargo xtask parity make-legal --hints .cache/parity/legal-hints move  # with rewrites written by hand
```

It keeps each Pokémon if it can, with a legal ability and a filler move in place of what it can't
have (or, for Ditto, which learns no filler, its own Transform). Otherwise it finds another species
that has everything the scenario needs, as close as possible, with the same Speed
(`harness/src/legal-variants.ts`). A Pokémon with more than the 66 Stat Points a set may have keeps
its Speed and loses the rest from its other stats, a point at a time from whichever has most, and
the report notes it, since a hit may then do other damage. It tries these together until the
battle goes the same way (`legal-search.ts`), and then looks for fillers and abilities that change
nothing the battle uses (below). For each try, it fills each side to six with quiet Pokémon picked
at random, always the same ones for the same `--seed`, plays the battle and compares it
(`team-trial.ts`). `make-legal.ts` is the program that runs this, and `kept-code.ts` the one that
then checks which code ran. A scenario is only rewritten if all of this holds:

- **It goes the same way:** the log has the same moves, misses, critical hits, blocks and
  effects, in the same order, for the Pokémon in the same places, and the same conditions after
  each step. How much damage a hit did isn't compared. A scenario about a tie also has to have the
  same ties, settled the same way.
- **Its `expect` still holds.** Only what follows from another Pokémon is written again: its
  name, its full HP, the filler it uses, and an ability it has in place of another where a line
  such as Skill Swap's shows the ability it had (only ever Honey Gather's replacement, since any
  other ability that `expect` names is kept). Any other number has to be the same.
- **It runs the same code** of Showdown's, measured as coverage does: every block and every roll's
  answer, for its subjects and everything else. The exceptions are what was replaced, the battle
  engine's code that only ran while a replaced filler was used (`filler-stretches.ts`), passing over
  an empty bench, bringing a single Pokémon, sorting ties it isn't about, and leaving a fainted
  Pokémon in its place where the full team now replaces it.
- **Its `about` still says who it means:** a name in it can change, but not if it could then mean
  two Pokémon. No other Pokémon, on the bench or off it, becomes one that it names either.
- **The engine matches it:** the checker's `verdicts` command plays every rewrite on the engine before
  any is copied into the repo.

A new filler or ability can still hide what a scenario shows, such as a boost to a move, by raising
the Defense that the move's damage is measured against. So `battle-uses.ts` watches what the battle
uses: the stat stages in its hits, the abilities that change a hit, stat changes that are reset or
passed on, healing, and the Speed stage and priority that decide who moves first. Where the first
choice changes one of those, every other filler, ability and species that could take its place is
tried (`quieter-rewrites.ts`). If none is better, the scenario is still rewritten, with a note in
the report. The same goes for a stand-in of a species that the other side has too, which is legal
but hard to read: it's kept only where nothing as quiet avoids it. One thing isn't left to a note:
whether the target's types would have blocked a hit, as Ghost blocks Fighting. A hit only gets past
that if something set the immunity aside, such as Scrappy, and the log looks the same whatever the
target is, so a rewrite that changes it doesn't count as going the same way. A change to Speed
with no stage isn't watched, such as from a new ability or item (Choice Scarf, Quick Feet) or a
stand-in's base Speed, so the move order has to be read for those.

It may give a scenario another seed, and add a step where a Pokémon that had nobody to replace it
now has. The rest are left as they are, and `.cache/parity/legal-teams/report.md` says why: often
nobody legal has what the scenario needs, or it ends when a side has no one left. Read each new
recording and its `about`, as for any other. The report has notes on those to read most
carefully: a name in the `about` changed, a filler or ability changes something the battle uses,
the `about` seems to compare amounts, such as damage, between Pokémon that are now different, or it
has another seed and its `expect` pins HP, which may now come from another roll.

Some scenarios can't keep their turns once both teams are legal. Revival Blessing needs a side
with nobody left to send in, and a battle that ended when a side ran out goes on with six. Those
can be written again by hand, with other turns, as long as each still tests the same thing. Write
the whole new scenario, with six Pokémon a side and a seed, in a hint file at the scenario's name
in a folder of hints, such as `.cache/parity/legal-hints/move/revival-blessing-brings-back-ally.json`:

```json
{ "why": "one line saying why the turns had to change", "scenario": { "about": "...", ... } }
```

Then run `make-legal --hints <folder>` with the scenarios. A scenario with a hint gets it in place
of a search (`harness/src/hand-rewrite.ts`). Hints aren't committed: once a rewrite lands, its
scenario is legal, and its `why` belongs in the PR. A hint that can't be used stops the command:
one for a scenario not being rewritten or already legal, a team that isn't legal, or a file that
isn't a hint. Its turns aren't compared with the scenario's, since they're meant to differ, and
nothing fills its teams or tries other seeds. Everything else holds, and more strictly:

- **Its subjects are the same, and it runs all of their code** that the scenario did, every block
  and roll answer, with no exception.
- **It runs all the other code the scenario did,** except for a move, ability or item that no
  Pokémon in it has any more, wherever it was (`harness/src/replaced-effects.ts`): a move that's
  moved to another Pokémon still has to run. The battle engine's exceptions are the same as above,
  with passing over a fainted Pokémon always allowed. A rewrite that loses any other block of the
  battle engine is refused.
- **Its `expect` holds as written,** and its `about` names no species that two of its Pokémon
  are.
- **The engine matches it.**

The report lists the ones kept under "rewritten by hand", with the `why`, how much of the subjects'
code they still run, the lines of `about` and `expect` that changed, the number of turns before
and after, and the command to read the new recording.

If a scenario's recording doesn't play back the same, the command stops, since the recording is
stale and `cargo xtask parity check` fails on it too. Record it again first.

A recording notes the scenario it was made from and the Showdown it was made on.
If either has changed since, the check fails until it's recorded again. Read a new
recording afterwards to make sure it shows what the scenario is for.

### Checking the engine

```sh
cargo xtask parity record                 # every scenario, and 1,000 random battles
cargo xtask parity check                  # compare the engine with the recordings
cargo xtask parity check --write          # and update status.md and status.json
```

To have every file in `.cache/parity/status/` up to date, run `check --write`, then
`cargo xtask parity coverage`, which reads the status to tell what's verified, then
`check --write` again, since the page shows what's verified. Nothing needs them to be: CI
makes its own.

The checker plays each recording on the engine with Showdown's random results, and
compares each step in order: the rolls and ties, then the log, the requests and the
state. The state includes the number Showdown gave each effect's state as it started (its
`effectOrder`), which breaks some ties; those are compared last, once the rest of the state
matches. It also includes who Illusion disguises each Pokémon as, on the field or off it,
which the log doesn't always show. It reports the first difference, with what came just
before. The engine's log, requests and state are typed, and know nothing of Showdown's
text formats; `checker/src/showdown/` writes them in Showdown's form to be compared. The log is
compared with both halves of each `|split|`, so HP is checked both as its own player
sees it and as everyone else does. Speed ties are given to the engine by name, and each
name it used has to fit the step: Showdown has a tie under it that orders every Pokémon
the engine tied, and the engine uses it only once. Otherwise a wrong name would show
only as a different log, or as numbers running out. Its other rolls so far are chances,
such as a move's accuracy, which take the recording's numbers in order and are compared
with Showdown's: how many results were possible, and the number drawn. A step that makes
any other kind of roll is unported until those can be compared. When a roll differs,
`cargo xtask parity view <scenario> --step <n>` shows which of Showdown's code made it.

The random battles aren't committed: they're made again from their numbers, into
`.cache/`, split across processes. The check fails if a scenario that matched stops
matching, or if fewer random battles match, compared with the last status written in
`.cache/parity/status/` (in CI, with the base's), or if a recording's scenario is gone, as
happens when one is renamed or deleted. If `verified.json` was made from other scenarios
than those that match now, it says so ([What's verified](#whats-verified)); only CI's
comparison fails for that.

The status page and CI's comment count scenarios overall, then for the battle engine (the
folders `start`, `turn`, `attack` and `choice`) and for effects (`ability`, `item`,
`move`, `condition` and `mega-stone`), folder by folder. A folder has to be listed in
`parity/checker/src/scenario_kinds.rs`, or the check fails.

Both also count the effects that Showdown has code for (`crates/ps-engine/effects-with-code.txt`)
by kind. Those that Champions has are counted as the engine has them: ported, quiet (nothing
to do yet in the battles it can play) or unported. The rest, those that
`parity/coverage-excluded.toml` excludes as a whole for any reason but `left-out`, are
counted apart as not in Champions, even one the engine has. A `left-out` effect is in
Champions, since a battle can reach it, so it's a gap until it's ported. `status.json` keeps
those counts. Then they rank the `unported: …` reasons by how
many scenarios stop at each, which shows what one port would let the most scenarios go
further. The page has every reason. The comment has the top 10 now and the top 10 before, so
a reason that a change clears shows going to 0.

### In CI

CI's parity job records everything again, and then makes the four status files for the
commit: `check --write`, `coverage`, and `check --compare`, which writes the status again
with what's verified. It keeps them, with the comparison, as the artifact
`parity-status-<commit>`: for 90 days for a commit on `main`, if the check passed, and for 7
days for a pull request's head, whatever happened.

The numbers it compares with are the base's: a pull request's base, or for a push to
`main`, the commit before. `.github/scripts/find-parity-baseline.sh` looks for the base's
artifact from CI's run for a push to `main` (a pull request's run keeps one too, but it's
never compared with), then for the files in the base's own tree, as commits had before the
files left the repo. If it finds neither, because the artifact expired or that run failed,
the job checks out the base and makes them there with the base's own code. Its log says
which it did.

On a pull request, CI comments with these numbers before and after the change,
and which scenarios started or stopped matching, and updates the comment on each
push. The same table is in the parity job's summary, followed by what differs from
Showdown, if anything does: up to 20 differences, in the checker's words. CI gets these
from `check --compare`, which takes a folder with the `status.json`, `exercised.json` and
`verified.json` to compare with, and a folder for the reports: `comparison.md` for the comment,
`mismatches.md` for the rest of the summary, and `random.txt`, which names the random
battles to publish views of. It fails if a scenario that matched on the base no longer
does, or if something verified there no longer is.

To read any commit's numbers, such as a pull request's head:

```sh
sha=<commit>; run=$(gh run list -w ci.yml -c "$sha" --json databaseId -q '.[0].databaseId')
gh run download "$run" -n "parity-status-$sha" -D "/tmp/parity-$sha"
cat "/tmp/parity-$sha/comparison.md"
```

The site shows `main`'s `status.md` as its
[status page](https://ps-engine-parity.pages.dev/status.html), from the same CI run's
artifact.

### New random battles

The check plays the same 1,000 random battles every time. New ones find problems nobody
thought to test:

```sh
cargo xtask parity explore 500                          # battles 1001 to 1500
cargo xtask parity explore 100000 --from 50001 --minutes 30
cargo xtask parity keep 50123 attack/fling-effect-order  # save one as a scenario
```

`explore` records random battles the same way `parity record` does, numbered from
`--from` (1001 by default, past the fixed ones), into `.cache/parity/explore/battles/`,
which each run empties. A battle is made from its number alone, so the same numbers always
give the same battles. They're recorded in rounds; with `--minutes`, no round starts after
the time is up, and the report says how far the run got. Then it checks them on the engine,
and writes `report.md` and `report.json` in `.cache/parity/explore/`.

The report groups the battles that don't match by their first difference, so one bug
doesn't make a hundred entries: a log line without who it's about or its numbers, a path
into the state or a request without its numbers, how many results a roll could have, a tie's
kind without its turn or Pokémon, or an unported reason. Differences from Showdown come
first, then unported reasons, each most battles first. Each group has its count and its
smallest example: the battle that goes wrong soonest, then the shortest. Numbers the harness
failed on, such as a battle that doesn't play back the same, are listed apart, with the
error in its output. So are battles that were recorded but couldn't be checked, such as one
whose file can't be read or whose check panics, by number and reason (`not_checked` in
`report.json`). Every other battle is still checked and grouped, and the command fails once
the report is written.

`keep` copies one of the battles into `scenarios/` with the same teams, seed and choices,
so it records as the same battle, and says in its `about` where it first goes wrong. It
expects nothing yet: cut it down by hand, give it an `expect`, then record and view it.

`.github/workflows/nightly-random-battles.yml` runs `explore` for 30 minutes every night, on
numbers no other night plays. The report is in the run's summary and its artifact, and the run
fails if a battle differs from Showdown or couldn't be recorded or checked.

Such a night also tells GitHub, with `cargo xtask parity nightly-issue`, which reads the report
and the open issues labeled `nightly-battles`. It opens an issue with that label, titled like
"Nightly random battles, 31 Dec: 17 of 16,000 differ", listing each group with its count, its
smallest example, where that first differs, and the command that plays it again, then the
battles not recorded or not checked, and links to the run and the commit. Battles not checked
are grouped by their reason without its digits, and those not recorded are one group. A group
whose key is in an open nightly issue already says so and links to it; if every group is, the
night is a comment on the newest open nightly issue instead. Groups are listed in full either
way, since two bugs can share a key. The key is looked for anywhere in an open nightly issue's
body, so quoting one there as inline code, or editing it in, makes it a repeat too. A night
where everything matches, or only stops at something unported, tells nothing. Battle and error
text only goes in code, so it can't mention anyone or link an issue. A body too long for GitHub
is cut, with a note, but keeps each group's heading and key, so that the group is still a repeat
the next night. The job that writes to GitHub runs none of the repo's code: it only passes on
what the command wrote.

### The same result everywhere

```sh
cargo xtask parity fingerprint <file>                    # fingerprint every battle
cargo xtask parity fingerprint <file> --same-as <file>   # and compare with another run
cargo xtask parity check --wasm                          # the check, as WebAssembly
```

The engine has to give the same output for the same input in every process and on
every machine, but the check only compares what Showdown has too, on the machine it runs
on. `fingerprint` plays every scenario and recorded random battle as the check does, and
hashes everything the engine gives back: each step's log, rolls and whole state, each
refused choice's result, and the check's outcome. A file of these from another run is
compared battle by battle. Hashing in Rust is seeded afresh in each process, so a result
that depends on the order of a `HashMap` shows up as a difference between two runs.

`--wasm`, on `check` or `fingerprint`, builds the checker for `wasm32-wasip1` and runs it
with [Wasmtime](https://wasmtime.dev). That's the engine's own code, as a browser runs it,
with a 32-bit `usize`; WASI only gives the checker its files. It needs
`rustup target add wasm32-wasip1` and Wasmtime installed.

CI's parity job fingerprints every battle twice, in separate processes, then runs the
check and the fingerprints as WebAssembly and compares them with Linux's. CI only runs
on Linux; the commands work the same on macOS.

The engine also has to take a turn's choice exactly when its request offers it. The
checker's test `offered_choices` plays every scenario and recorded random battle as the
check does, and at each decision tries every choice the request offers, which has to be
taken, and a sample of others, which have to be refused. It runs with the other tests, over
the scenarios alone when the random battles aren't recorded, and CI's parity job runs it
again after recording them.

### Mutation testing

[cargo-mutants](https://mutants.rs) plants bugs in the engine, one at a time, and reports
those that no test notices. It can only run `cargo test` or `cargo nextest`, so the
checker has a test that does what the check does: `still_matching` plays every scenario,
and the random battles if they're recorded, and fails, naming them, if any that should
match doesn't. Every scenario should match, unless `.cache/parity/status/status.json` says
it didn't when it was written, and as many random battles as it says matched, or all of them
without one. Without the random battles, it plays the scenarios alone and says so. It's
ignored by default, so the workspace's tests and CI skip it:

```sh
cargo test -p parity --profile parity --locked --test still_matching -- --include-ignored --nocapture
```

To find the bugs in one file that no scenario notices, run that first, to see that it passes
as things are, then:

```sh
cargo mutants -p ps-engine --file crates/ps-engine/src/dice/repeated_order.rs \
  --test-package parity --profile parity --baseline skip --timeout 300 -j 1 \
  -o <folder> -- --test still_matching -- --include-ignored
```

`--baseline skip` is needed because cargo-mutants tests the unmutated tree with the mutated
package's tests, not `--test-package`'s, and `ps-engine` has no `still_matching`; so
`--timeout` has to be given too. cargo-mutants builds in a copy of the repo, which takes
`.cache/` with it, status and random battles included. Each mutant rebuilds `ps-engine`
and the checker with the `parity` profile, 30 to 75 seconds on a 10-core Mac, then plays
everything in a few seconds. The results are in `<folder>/mutants.out/`: `missed.txt` has
the bugs no scenario noticed. Some of those change nothing (equivalent code), and some are
in what the check doesn't compare, such as a roll's odds, which needs a unit test. Keep
`<folder>` outside the repo, or delete it: it's not to be committed.

### What the scenarios test

If no scenario reaches some of Showdown's code, matching every one says nothing about it.
`exercised.json` says which code the scenarios run: for each ability, item and move in ps-data,
for each condition that has functions of its own in Showdown, and for Showdown's battle engine:

```sh
cargo xtask parity coverage      # after adding or changing a scenario
```

Recording everything does it too. For each effect the file has:

- `subject_of`: the scenarios written to test it, from their `subjects`;
- `scenarios`: every scenario its code ran in;
- `not_run`: its functions that no scenario runs;
- `missed`: for its other functions, the code of each block that no scenario runs, numbered
  if the same code is in the function before it, whether that ran or not (see below);
- `random`: how many random battles it also ran in, counted up to 20;
- `outcomes`: for an effect that rolls, which ways each roll went in a scenario (below).

A block is named by its code, with whitespace collapsed and cut short after 120 characters,
so that a change elsewhere in Showdown doesn't rename it. If that code is also in the
function's source before the block, the name has a number: `return false; (3)` has
`return false;` twice before it, counting places that ran, places inside longer blocks, and
comments. So running one block can't rename another, which would break an exclusion or a
link that names it. Only running part of the block itself, or a change to Showdown's code,
can.

**Only scenarios count.** A scenario is written to test something. A random battle runs an
effect by chance, among many others, so it's for finding problems nobody thought to test.
`random` changes no total: it only says whether there's a battle to take an example from.

It says what Showdown ran, not what the engine gets right. Everything counts, except code
for older generations and what's in `coverage-excluded.toml`. Each exclusion is the
maintainer's decision, with a reason, for code that no Champions battle can reach, singles
included, or, as for the turn limit, that one can but the maintainer left out for now. Each
also has a kind, such as `cant-happen` for a guard that can't fail, which the site groups them
by; the file's opening comment lists them. The command fails if any battle, even a random
one, runs it. Where the reason is that Champions doesn't have something, such as an item, a
test fails if ps-data gets it. The command also fails if Showdown doesn't know the name of
what's missing, as when it's misspelt.

The battle engine is under `engine`, by class, such as `pokemon`, with the same `not_run` and
`missed`. Where Champions replaces a method, only the replacement counts. It has its own total,
so that effects and the battle engine can't hide each other's gaps. Code that only
runs once a check has found one effect counts towards that effect instead, under the method
it's in, such as `engine:pokemon isGrounded`.

Rolls are counted too. An effect's `outcomes` has, for each question its rolls answer, such as
Focus Band's `focusband` or sleep's `turns`, the answers a scenario gave (`seen`) and those
possible but never given (`missing`). What's possible comes from how Showdown drew the number,
so a roll a scenario forces, such as a move that can't miss, misses nothing. A question with
more than 8 possible answers, such as which move Sleep Talk calls, has `"rule": "two"`: two
different answers are enough. The battle engine's own rolls, such as accuracy, crits, the
number of hits and side effects' chances, are counted once for the whole engine, under the
top-level `outcomes`. The damage roll is the one roll that counts random battles too, and the
command fails unless all 16 values come up. An effect with an outcome missing is only partly
tested, as it is with code missed. An answer that no battle can give can be excluded, with a
reason, in `coverage-excluded.toml`. Speed ties and random targets aren't counted:
they're given to the engine by name. `parity/harness/src/outcomes.ts` says how each roll is
attributed.

A move that isn't in ps-data is listed for its condition alone, because something else can
start that, as Psychic Noise does with Heal Block's.

A move with no function of its own, such as Thunderbolt, does only what its data says: its
side effects, number of hits, drain, recoil and the like. The battle engine's code does that,
and is counted there, but the move is listed too. It counts as run in a battle when Showdown
uses it, including when another move, such as Copycat, calls it. The rolls its data makes
count towards its own `outcomes` as well as the engine's: its accuracy, crits, number of hits,
each of its side effects' chances, and who Roar drags in. Not the damage roll, which is the
same for every move, nor a side effect or a switch that something else adds, such as King's
Rock's flinch or Red Card's switch. So such a move is tested in full only once each of those
has gone every way it can. A move with functions, such as Knock Off, gets the same outcomes
from its data, as well as its code. `status.md`, the pull request's comment and the site count
moves without functions apart, as well as among all effects.
A move that no Pokémon in ps-data learns is left out only by an entry in
`coverage-excluded.toml`, as for anything else.

Some abilities and items have no function of their own, such as Levitate, Light Clay and
Battle Armor. They're listed too, and count as run in a battle when Showdown asks whether a
Pokémon has one and it does, or uses its fixed value. Which code that leads to is counted
where the code is.

`harness/src/coverage.ts` plays each recording again with Node's own coverage turned on, which
changes nothing in Showdown. It can't see an `if` without an `else` that was always true,
or different values taking the same path. V8's optimizing compilers are turned off while it
measures, because code they compile doesn't count its own calls: a function called often
would show as not run in some battles, depending on which battles ran before it in the same
thread.

The same command writes the engine's list of effects that have code,
`crates/ps-engine/effects-with-code.txt`, which the engine builds in to tell an effect it
hasn't ported from one with nothing to port. That's every effect with a function of its own,
and every ability and item without one that Showdown's code names in quotes, such as Levitate
and Light Clay, or that has a fixed value for an event, such as Battle Armor. The rest, such
as Honey Gather, do nothing in battle. Exclusions don't apply to the list: a team can bring
an ability that no Pokémon in ps-data has, such as Dancer.

CI records everything again, so it fails if the list is out of date. A pull request's
comment has the totals before and after, and names the effects that are newly in a scenario
or no longer in one. Effects that the base didn't count at all, as for every move without
functions before they were listed, are only counted, not named.

The [pages for viewing battles](#viewing-a-battle) show all of this, with a page for each
effect.

### What's verified

What the scenarios run says nothing about whether the engine gets it right. What's verified
does: it's the same, from only the scenarios the engine matches from start to end.

- An **effect** is verified when a scenario written to test it matches, every block of its
  code runs in a matching scenario, and its rolls go every way they can in matching scenarios.
- A **method** of the battle engine is verified when every block of it runs in a matching
  scenario, and an **answer** to one of its own rolls when a matching scenario gives it.

What's excluded doesn't count against any of them. Random battles never count, not even for
the damage roll, which still needs all 16 values.

`cargo xtask parity coverage` writes `verified.json` beside `exercised.json`, in the same
form, from the scenarios that match in `status.json`. It has the scenarios it was made from,
and only the effects a matching scenario runs. Blocks are named as in `exercised.json`, but
only while they're missed, so a block that matching scenarios don't run can be longer than
one no scenario runs. So the battle engine's classes also have `spans`: where each missed
block is, as `start-end` in characters from the start of its method.

`status.md` sets what's verified beside what the scenarios run, for the battle engine and
for effects, and the pull request's comment has it before and after, naming the effects that
are newly verified or no longer are. If `verified.json` was made from other scenarios than
those that match now, the check says so: run `check --write`, then `coverage`, then
`check --write` again. In CI, where that would make the comparison wrong, it fails, and `check --compare` also fails if something verified on the base
branch no longer is: an effect, a method, an answer, or a block of a method that was partly
verified. A block is lost unless it's inside a block missed before, by its span, since a
block's name changes as it grows or splits. Nothing is compared across versions of Showdown,
whose code differs. If the base's `verified.json` can't be read, the check fails; if there
isn't one, there's nothing to compare.

### Effects asked about one event together

Testing every pair of effects isn't possible, so interactions are chosen by kind. To help
choose, this counts which pairs Showdown asks about the same event at the same moment, in every
scenario and random battle, and how often:

```sh
cargo xtask parity pairs     # writes .cache/parity/pairs.json, most battles first
```

It's a guide, not a measure of what interacts: Limber and Lum Berry are both asked about a
status, and neither changes what the other does. Scenarios and random battles are counted
apart, so a pair that only random battles have is one no scenario tests.

### Viewing a battle

To see why a battle goes the way it does, lay it out step by step. Every scenario on
`main` is already laid out at [ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev)
(see [Views online](#views-online)). To do it yourself:

```sh
cargo xtask parity view attack/life-orb            # in the terminal
cargo xtask parity view attack/life-orb --step 2   # one step
cargo xtask parity view attack/life-orb --changes all  # with the engine's changes Showdown keeps to itself
cargo xtask parity view attack/life-orb --html     # as a page in .cache/parity/views/
cargo xtask parity view random/0279 --html         # a random battle
cargo xtask parity views                           # the whole site, with every scenario
cargo xtask parity views attack random/0279        # a folder of scenarios, and a random battle
```

In the terminal, Showdown's log lines are shown as they are, and everything else is
`[kind|field|field…]`: the engine's own trace as `[roll|…]`, `[handler|…]`, `[order|…]`,
`[damage|…]` and `[change:<level>|<who>|…]`, and Showdown's as `[showdown roll|…]` and so on.
Only a change has a level, which is who Showdown lets see it: `log` (everyone), `player` (only
its Pokémon's player) or `internal` (nobody: notes it keeps for later checks).
`--changes log|player|all` picks how many to show, and `player`, the default, shows the log's
and the player's. The Pokémon is a field of its own, so `grep '|p2a|'` finds what happened to
it.

`views` traces every battle in one run of the harness and makes every page in one
run of the `parity` program, so it's much quicker than viewing them one at a time.
It prints where the first page is. `view --html` updates the pages around the battle too.

The pages are in four sections:

- **Overview**: the battles that differ from Showdown, how far the effects and the battle
  engine have got, what stops the most battles, and how much of the effects and the battle
  engine no scenario tests. A pull request's shows what it changes instead, including how
  many blocks of the battle engine no scenario runs, if that changes.
- **Effects**: how many are listed, have a scenario, are ported and are verified, and how far
  each has got. An effect that needs nothing yet in the battles the engine can play (quiet)
  counts as ported, and so does one Showdown has no code for, such as a move that only its data
  describes. Each effect has a page, with the scenarios
  written to test it, the others that run it, and the code none of them runs. The list ends
  with what of the effects isn't counted.
- **Battle engine**: the same for Showdown's battle engine, counted in methods: a row for each
  class, with how many of its methods are verified, the code no scenario runs, every answer to its own rolls, seen or missing, and what of
  it isn't counted. An entry in `coverage-excluded.toml` with code of both is on both pages,
  each with its own part.
- **Battles**: a page for each scenario, and for any random battles asked for.

The box at the top finds either by name. A list's filters are in its address, so it can be
linked to as it's shown.

A battle's page goes turn by turn, and shows each turn in one of three ways. **Summary**
says what each move did. It leaves out blank lines, `|split|` lines and the public copy of
each HP line, and is never compared with anything. **Details** has everything described
below. **Raw diff** has only the lines, exactly as they were written. The last two have
Showdown's log on one side and the engine's on the other. R switches between the first and
last. Every line has an address, such as `#s2-l18`: step 2, line 18.

In the details, each log line comes with what happened just before it: the rolls, with the
number drawn for each; ties and random targets, under the names the engine is given them
by; effects that did something, such as Life Orb changing the damage; the order moves were
put in, with their priority and speed; and how damage, accuracy and speed were worked out,
step by step. A speed is shown only when it changes. If the engine first differs from Showdown
at a roll, that roll has Showdown's stack trace, in its TypeScript, such as
`at BattleActions.hitStepAccuracy (sim/battle-actions.ts:804)`, so it says which of Showdown's
code made the roll, where the check only says which roll it was. The page
also has each step's requests and state. The engine's verdict is at
the top, followed by each Pokémon as the battle begins, Showdown's beside the
engine's: the stats, HP, PP, items and abilities the engine works out when it sets a
battle up, with any difference marked.

`harness/src/trace.ts` gets these by playing the recording again on the Showdown it
was made with, from its numbers, and checking it comes out exactly the same. So it
works for any scenario, whatever its verdict, and recordings don't have to hold any
of it. Damage, speed and accuracy are traced in `harness/src/damage.ts`,
`speed.ts` and `accuracy.ts`, effects, by the names
coverage uses, in `harness/src/effect-calls.ts`, and each roll's stack trace, keeping only
Showdown's `sim/` and `data/`, in `harness/src/call-stack.ts`. The `parity` crate
then lays it all out (`checker/src/view.rs`).

Each step says what the engine did with it: played it, stopped there, or never reached it.
If the engine went wrong before the battle, it reached none, and the reason is at the top.
The engine's side is empty for a step it never tried, or stopped at before doing anything,
such as at a choice it doesn't support. For the step where it first differs, the two logs are
lined up, with what differs marked. A step it stopped partway through, at something it doesn't
support yet or another error, has its log as far as it got, so the rest of Showdown's shows as
missing on its side.

For a step it tried, the engine's side also has its own trace, which every step gives back,
even one that stops with an error, as far as it got:
which of its effects' handlers ran and at which moment, such as
`ability:intimidate (p1a) onStart at switch-in`, what changed through its operations, such as
`p2a atk 0 → -1`, each roll, with its name and whether its result was drawn, given by name or
the likeliest, each order it put moves, switches or handlers in, with priority and Speed as
Showdown's `order` rows have them, each tie it met, under the roll's name, including those it
didn't roll for because the order couldn't change anything, and each damage calculation step by step,
with its steps named as the harness names Showdown's. Where a calculation differs from
Showdown's of the same hit, the first step that differs is named, with both sides' values.
Each comes just above the line of the
engine's log that followed it, beside Showdown's trace for the same line, so where the two do
different things the first can be found, not only the line that came out wrong. It's only
shown, never compared: the two record different things at different places. A page hides the
engine's orders with Showdown's move order, and its ties with Showdown's ties and targets. A
tie of Showdown's with no tie of the engine's near it is one the engine doesn't know of, such
as the checks for waiting effects during a move, which it doesn't make. In a step the engine
stopped partway through, what it did after its last line comes right after that line, where it
stopped, which is often the place most worth looking at. The checker puts it in the viewer's
terms in `checker/src/engine_events.rs`.
A step runs from one decision to the next, so a turn can take several, when someone has to
choose a Pokémon partway through.

### Views online

CI publishes the same pages with Cloudflare Pages:

- [ps-engine-parity.pages.dev](https://ps-engine-parity.pages.dev) has every scenario on
  `main`.
- Each pull request gets a preview, at `pr-<number>.ps-engine-parity.pages.dev`. It has
  only the battles whose views differ from `main`'s, and links to `main`'s site for the rest.
  Every effect has a page. Once it's up, a link to it is added to the comment with the parity
  numbers, even if no view differs.

Both also have up to five of the random battles that differ from Showdown, one for each
kind of difference. They're public. Pull requests from forks and Dependabot don't get a
preview.

It takes two workflows, because a pull request's code mustn't be able to reach the token
for uploading, or decide what goes on the site:

1. The parity job in `ci.yml` writes each view's data as JSON, and what the scenarios
   test as `coverage.json` beside them. It does so whether or not the check passed, and
   keeps them as an artifact, `parity-view-data`.
2. `parity-site.yml` starts when CI finishes. It always runs `main`'s code, which draws
   the pages from that data without trusting it (`checker/src/site.rs`), uploads them, and
   adds to the comment.

So a preview shows what a pull request changes in the views' data, drawn as `main` draws
it. A change to how pages look doesn't show until it's merged. If a pull request changes
what a view holds, `main`'s code can't read it, and the comment says so; use
`cargo xtask parity views` on the branch instead.

To make the sites locally:

```sh
cargo xtask parity views --data /tmp/data           # every scenario's data, not drawn
cargo xtask parity site main /tmp/data /tmp/site    # the site for main; the folder has to be empty
```

The pages' scripts, for search, filters and the battle page, are tested in headless Chrome.
CI's parity job does it with that run's data. To do it yourself, with Chrome installed (set
`CHROME` to its path if it isn't found):

```sh
VIEWS=/tmp/data npm --prefix parity/harness run test:browser
```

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
