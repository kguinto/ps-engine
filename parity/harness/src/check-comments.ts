// Checks that every TypeScript file in the harness starts with a comment, as
// AGENTS.md asks, since Oxlint has no rule for it. A script, which reads its
// arguments from process.argv, must also give its usage lines there.
//
// It can only check that the comment is there. Whether it says enough is left to
// review.
//
// usage: node parity/harness/src/check-comments.ts (`npm run lint` runs it)

import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const harness = join(import.meta.dirname, '..');

/** The lines of a file's opening `//` comment, without the slashes. */
const openingComment = (text: string): string[] => {
  const lines: string[] = [];
  for (const line of text.split('\n')) {
    if (!line.startsWith('//')) break;
    lines.push(line.slice(2).trim());
  }
  return lines;
};

const problems: string[] = [];
for (const folder of ['src', 'test']) {
  const dir = join(harness, folder);
  for (const name of readdirSync(dir, { recursive: true, encoding: 'utf8' })) {
    if (!name.endsWith('.ts')) continue;
    const path = join(dir, name);
    const text = readFileSync(path, 'utf8');
    const comment = openingComment(text);
    const where = relative(harness, path);
    if (comment.length === 0) problems.push(`${where}: no opening // comment`);
    else if (text.includes('process.argv') && !comment.some(line => line.startsWith('usage:'))) {
      problems.push(`${where}: a script, but its opening comment has no usage line`);
    }
  }
}

for (const problem of problems) console.log(problem);
if (problems.length > 0) process.exitCode = 1;
