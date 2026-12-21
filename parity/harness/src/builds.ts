// Chooses which build of Showdown to play a battle on, from those `cargo xtask` says there
// are. It passes them as JSON, oldest first.
//
// A scenario that doesn't name a patch goes on the newest build that has its regulation.
// Only a build that loads and doesn't have the regulation is passed over. One that can't be
// loaded is an error: going on to an older one would record what an older patch does, and
// nothing would say so.

import type { Recording, Scenario } from './scenario.ts';
import { findFormat, loadShowdown } from './showdown.ts';
import type { Showdown } from './showdown.ts';

/** A build of Showdown, as `cargo xtask` describes it. */
export interface Build {
  patch: string;
  commit: string;
  /** The newest regulation played in the patch. */
  regulation: string;
  dir: string;
}

/** The builds there are, oldest first, from a program's argument. */
export const readBuilds = (json: string | undefined) => JSON.parse(json ?? '[]') as Build[];

/** The newest build. */
export function newestBuild(builds: Build[]): Build {
  const build = builds.at(-1);

  if (!build) {
    throw new Error('no build of Showdown');
  }

  return build;
}

/**
 * The build for a scenario's patch, or the newest one that has its regulation.
 *
 * @param load - loads a build, for tests to replace
 */
export function buildFor(
  builds: Build[],
  { patch, regulation, game_type }: Pick<Scenario, 'patch' | 'regulation' | 'game_type'>,
  load: (dir: string) => Showdown = loadShowdown,
): Build {
  if (patch !== null) {
    const build = builds.find(b => b.patch === patch);

    if (!build) {
      throw new Error(`Showdown isn't built for patch ${patch}`);
    }

    return build;
  }

  const found = builds.findLast(({ patch: name, dir }) => {
    let showdown;

    try {
      showdown = load(dir);
    } catch (error) {
      throw new Error(`the build of Showdown for patch ${name} can't be loaded`, { cause: error });
    }

    return findFormat(showdown, regulation, game_type) !== undefined;
  });

  if (!found) {
    throw new Error(`no build of Showdown has regulation ${regulation}`);
  }

  return found;
}

/** The build a recording was made on. */
export function buildOf(builds: Build[], { showdown }: Pick<Recording, 'showdown'>): Build {
  const build = builds.find(b => b.commit === showdown);

  if (!build) {
    throw new Error(
      `it was recorded on Showdown ${showdown.slice(0, 7)}, which isn't built. ` +
        'Run `cargo xtask showdown fetch all`',
    );
  }

  return build;
}
