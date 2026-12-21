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
