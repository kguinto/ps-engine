// The error a recording session throws when Showdown refuses a choice.
//
// random.ts catches it to try another choice. Any other error means something is
// wrong with the harness or the scenario, so it's a class of its own rather than a
// message to match.

/** A choice that Showdown refused. */
export class RefusedChoice extends Error {
  constructor(side: string, choice: string, reason: string) {
    super(`${side} can't choose "${choice}": ${reason}`);
  }
}
