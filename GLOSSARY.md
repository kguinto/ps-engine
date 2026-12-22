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

**Difference**:
The first thing that isn't the same on both sides, with where it is and what each side has.

**Failure**:
A **mismatch** with nothing to compare, such as the engine refusing a choice that Showdown accepted.
_Avoid_: error, crash

**Showdown's trace**:
What the harness writes down when it plays a recording again on Showdown, for the viewer: where each number was drawn, which effects did something, and calculations step by step. Never compared with anything.

**Engine trace**:
What the engine did during a step, which every step gives back unless the caller turns it off: each effect's **handler** that ran, each change made through the engine's operations, each **roll**, and each damage calculation step by step, placed in the step's log. Shown beside **Showdown's trace**, never compared with it.

**Handler**:
One of an effect's functions for a moment, such as Intimidate's `onStart`.

## What the scenarios test

**Roll**:
One random result in a battle, with a name that says when it happens, whose it is and the **question** it answers, such as `t3:p1a:rockslide:p2b:crit`.

**Question**:
What a **roll** decides, as its name writes it: `crit`, `turns`, `focusband`.

**Outcome**:
One answer to one of an effect's **questions**, such as Focus Band's `focusband` being `false`. An effect isn't verified until scenarios give every outcome its rolls can have, or two different ones when there are more than 8, unless an outcome is excluded with a reason. The battle engine's own rolls, such as crits, count once for the whole engine.
_Avoid_: result (that's a **verdict**), roll (that's the random result, not its answer)

**Verified**:
Run by scenarios whose **verdict** is a **match**, rather than only by scenarios on Showdown. An effect is verified when a scenario written to test it matches, every block of its code runs in a matching scenario, and its rolls give every **outcome** they need there. A method of the battle engine is verified when every block of it runs in a matching scenario. Random battles never count.
_Avoid_: checked, covered
