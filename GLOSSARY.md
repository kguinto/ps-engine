# ps-engine

A battle engine for Pokémon Champions, and the tools that check it against Pokémon Showdown.

## Checking against Showdown

**Verdict**:
What the checker says about one battle played on both Showdown and the engine: a **match**, a **mismatch** or **unported**.
_Avoid_: result

**Match**:
The **verdict** when everything the checker compares is the same from start to end.

**Mismatch**:
The **verdict** when the engine and the recording disagree, or the engine fails. It's usually a bug in the engine, and is either a **difference** or a **failure**. The site says "Differs".

**Unported**:
The **verdict** when the engine stopped at something it doesn't support yet, and named it. It isn't a bug. The site says "Not ported".
_Avoid_: unsupported, skipped

**Quiet**:
An ability or item with code in Showdown that can't do anything yet in the battles the engine can play, so the engine needs nothing for it and doesn't stop at it. It counts as ported. Each one has to be ported or checked again as the engine plays more.

**Difference**:
The first thing that isn't the same on both sides, with where it is and what each side has.

**Failure**:
A **mismatch** with nothing to compare, such as the engine refusing a choice that Showdown accepted.
_Avoid_: error, crash

**Showdown's trace**:
What the harness writes down when it plays a recording again on Showdown, for the viewer: where each number was drawn, which effects did something, and calculations step by step. Never compared with anything.

**Engine trace**:
What the engine did during a step, which every step gives back unless the caller turns it off, as far as it got if the step stopped with an error: each effect's **handler** that ran, each change made through the engine's operations, each **roll**, and each damage calculation step by step, placed in the step's log. Shown beside **Showdown's trace**, never compared with it.

**Handler**:
One of an effect's functions for a moment, such as Intimidate's `onStart`.

## What the scenarios test

**Roll**:
One random result in a battle, with a name that says when it happens, whose it is and the **question** it answers, such as `t3:p1a:rockslide:p2b:crit`.

**Question**:
What a **roll** decides, as its name writes it: `crit`, `turns`, `focusband`.

**Outcome**:
One answer to one of an effect's **questions**, such as Focus Band's `focusband` being `false`. An effect isn't verified until scenarios give every outcome its rolls can have, or two different ones when there are more than 8, unless an outcome is excluded with a reason. The battle engine's own rolls, such as crits, count once for the whole engine, and also for a move with no function of its own whose data makes them, such as Thunderbolt's chance to paralyze.
_Avoid_: result (that's a **verdict**), roll (that's the random result, not its answer)

**Verified**:
Run by scenarios whose **verdict** is a **match**, rather than only by scenarios on Showdown. An effect is verified when a scenario written to test it matches, every block of its code runs in a matching scenario, and its rolls give every **outcome** they need there. A method of the battle engine is verified when every block of it runs in a matching scenario. Random battles never count.
_Avoid_: checked, covered

**Battle engine scenarios**:
The scenarios in the folders `start`, `turn`, `attack` and `choice`, which test the battle engine itself rather than one effect. The status page counts them apart from **effects scenarios**. The list of folders is in `parity/checker/src/scenario_kinds.rs`.
_Avoid_: core scenarios

**Effects scenarios**:
The scenarios in the folders `ability`, `item`, `move`, `condition` and `mega-stone`, which test one effect or a group that works the same way.

## The battle engine

**Condition**:
An effect that stays on something for a while: on the whole field (weather, terrain, or others such as Trick Room), on a side (Tailwind), on a slot, whoever is in it (Revival Blessing's mark), or on a Pokémon (Helping Hand's, which Showdown calls a volatile). Each kind is an enum with a variant per condition, named by Showdown's id.
_Avoid_: effect (that's anything that can cause things, conditions included)

**Event runner**:
The one place that runs an event's handlers: it collects them from every effect involved, sorts them as Showdown does, settles ties with an effect-order roll, and runs each in turn. Turn steps name the event and leave the rest to it.

**Options** (of a Pokémon):
What a Pokémon on the field can choose this turn, as its request shows them: its moves and whether each is disabled, what it's locked into, whether it can Mega Evolve, and whether it's trapped, with what's hidden from the last Pokémon on its side's field. A choice is accepted only if it's among them. `options.rs` works them out, from the **lock** and what the start of the turn stored.
_Avoid_: legal moves, restrictions (that's only what the start of the turn stores)

**Lock**:
What a Pokémon is locked into, such as recharging or the strike of a two-turn move: Showdown's `getLockedMove`. A locked Pokémon's only option is that.

**Start order**:
The number Showdown gives an effect's state when it's made, from one count for the whole battle: its `effectOrder`. Conditions on a side or slot, and a Pokémon's ability, item, status and volatile conditions while it's on the field, are numbered; conditions on the whole field aren't. Showdown uses it to break some ties, such as between entry hazards.
_Avoid_: effect order (that's the **question** that settles ties between effects in a step)

**Write**:
A change to a Pokémon or a side. Only the writes in `state/writes/`, and `conditions/lifecycle.rs` for conditions, make one, and each is recorded in the step's trace as a change, which the trace-consistency test checks.
_Avoid_: setter

**Visibility** (of a change):
Who Showdown lets see it: everyone, in the log; only its Pokémon's player; or nobody.
