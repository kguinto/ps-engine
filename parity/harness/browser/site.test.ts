// Tests the parity site's scripts, in parity/checker/src/scripts/, by using its pages in
// headless Chrome. The Rust tests can only check the text of a page.
//
// It builds the whole site from the views' data, as parity-site.yml does, and serves it on
// this computer. Nothing differs from Showdown until the engine can play a step, so one
// battle's data is changed first to have a line that differs, far from the start of its step.
//
// It must never run in parity-site.yml, which has a token: it runs a pull request's code.
//
// usage: VIEWS=<folder> npm run test:browser
//
// <folder> is what `cargo xtask parity views --data <folder>` wrote. It isn't changed.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  globSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join, normalize, relative } from 'node:path';
import { after, afterEach, before, test } from 'node:test';

import { Chrome } from './chrome.ts';

interface View {
  verdict: unknown;
  steps: { engine: unknown; rows: { kind: string; text?: string }[] }[];
}

/** The battle that's made to differ, which has a long step. */
const DIFFERS = 'attack/life-orb';

const views = process.env['VIEWS'];

if (!views) {
  throw new Error('usage: VIEWS=<folder> npm run test:browser');
}

const folder = mkdtempSync(join(tmpdir(), 'parity-site-'));
const site = join(folder, 'site');
const root = join(import.meta.dirname, '../../..');
const server = createServer((request, response) => {
  const { pathname } = new URL(request.url ?? '/', 'http://localhost');
  const file = join(site, normalize(decodeURIComponent(pathname)));

  if (existsSync(file) && /\.(html|js)$/.test(file)) {
    const type = file.endsWith('.js') ? 'text/javascript' : 'text/html';
    response.writeHead(200, { 'content-type': `${type}; charset=utf-8` });
    response.end(readFileSync(file));
  } else {
    response.writeHead(404).end();
  }
});
let chrome: Chrome;
let address: string;
/** The line that differs, as its id on the page. */
let line: string;

/** Changes the engine's side of one battle: it plays the last step but gets a line wrong. */
function makeOneDiffer(data: string) {
  const file = join(data, `${DIFFERS}.json`);
  const view = JSON.parse(readFileSync(file, 'utf8')) as View;
  const index = view.steps.length - 1;
  const step = view.steps[index] as View['steps'][number];
  const log = step.rows.flatMap(row => (row.kind === 'line' ? [row.text ?? ''] : []));
  assert.ok(log.length > 3, `the last step of ${DIFFERS} is too short to test with`);
  const at = log.length - 1;
  const wrong = '|a line only the engine has';

  for (const other of view.steps.slice(0, index)) {
    other.engine = { kind: 'played' };
  }

  step.engine = { kind: 'stopped', log: [...log.slice(0, at), wrong] };
  view.verdict = {
    mismatch: {
      difference: {
        place: { step: { index, part: { line: at + 1 } } },
        showdown: { text: log[at] },
        engine: { text: wrong },
        before: log.slice(at - 3, at),
      },
    },
  };
  writeFileSync(file, JSON.stringify(view));
  line = `s${index}-l${at + 1}`;
}

before(async () => {
  const data = join(folder, 'data');
  cpSync(views, data, { recursive: true });
  makeOneDiffer(data);
  execFileSync('cargo', ['xtask', 'parity', 'site', 'main', data, site], { cwd: root });
  server.listen(0, '127.0.0.1');
  chrome = await Chrome.start();
  address = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});

after(async () => {
  await chrome?.stop();
  server.close();
  rmSync(folder, { recursive: true });
});

afterEach(() => {
  assert.deepEqual(chrome.errors, []);
});

/** Whether something is on the page and can be seen in the window. */
const inSight = (selector: string) =>
  chrome.run(`(() => {
    const box = document.querySelector(${JSON.stringify(selector)})?.getBoundingClientRect();
    return Boolean(box?.height) && box.bottom > 0 && box.top < innerHeight;
  })()`);

/** Which way the battle's log is shown. */
const way = () => chrome.run(`document.querySelector('[name=way]:checked').id`);

test('the link to the first difference shows that line', async () => {
  await chrome.open(`${address}/${DIFFERS}.html`);
  assert.equal(await inSight(`#${line}`), false);
  // The page's own listener was added first, so it has shown the line once this one runs.
  await chrome.run(`new Promise(done => {
    addEventListener('hashchange', () => done(), { once: true });
    [...document.links].find(a => a.textContent === 'Go to the first difference').click();
  })`);
  assert.equal(await inSight(`#${line}`), true);
  // A link from elsewhere does the same.
  await chrome.open(`${address}/${DIFFERS}.html#${line}`);
  assert.equal(await inSight(`#${line}`), true);
});

test('R switches between the summary and the raw diff, and the choice is kept', async () => {
  await chrome.open(`${address}/${DIFFERS}.html`);
  await chrome.run(`document.querySelectorAll('[name=way]')[0].click()`);
  const summary = await way();
  await chrome.press('r');
  const raw = await way();
  assert.notEqual(raw, summary);
  await chrome.open(`${address}/${DIFFERS}.html`);
  assert.equal(await way(), raw);
  await chrome.press('r');
  assert.equal(await way(), summary);
  // Typing an R in the search box doesn't.
  await chrome.run(`document.getElementById('find').focus()`);
  await chrome.press('r');
  assert.equal(await way(), summary);
});

test('each checkbox hides its kind of row', async () => {
  await chrome.open(`${address}/${DIFFERS}.html`);
  // Details, which has every kind.
  await chrome.run(`document.querySelectorAll('[name=way]')[1].click()`);
  const kinds = (await chrome.run(
    `[...document.querySelectorAll('.kinds input')].map(box => box.dataset.kind)`,
  )) as string[];
  const shown = (kind: string) =>
    chrome.run(`[...document.querySelectorAll('.rows .kind-${kind}')]
      .filter(row => row.offsetHeight).length`);
  let hidden = 0;

  for (const kind of kinds) {
    // Each has to be put back before the next.
    /* oxlint-disable no-await-in-loop */
    const count = (await shown(kind)) as number;
    const click = `document.querySelector('.kinds [data-kind=${kind}]').click()`;
    await chrome.run(click);
    assert.equal(await shown(kind), 0, kind);
    await chrome.run(click);
    assert.equal(await shown(kind), count, kind);
    hidden += count;
    /* oxlint-enable no-await-in-loop */
  }

  assert.ok(hidden > 0);
});

test('lines folded in the raw diff are shown by their button, or by a link to one', async () => {
  const folded = `[...document.querySelectorAll('.far')].filter(row => !row.offsetHeight).length`;
  await chrome.open(`${address}/${DIFFERS}.html`);
  await chrome.run(`document.querySelectorAll('[name=way]')[2].click()`);
  assert.ok(((await chrome.run(folded)) as number) > 0);
  const id = (await chrome.run(`document.querySelector('.far[id], .far [id]').id`)) as string;
  await chrome.run(`document.querySelector('.fold button').click()`);
  assert.equal(await chrome.run(folded), 0);
  // Still the raw diff, since the choice is kept.
  await chrome.open(`${address}/${DIFFERS}.html#${id}`);
  assert.equal(await inSight(`#${id}`), true);
});

test('the filters show the right rows, and stay in the address', async () => {
  await chrome.open(`${address}/effects.html`);
  const kinds = () =>
    chrome.run(`[...new Set([...document.querySelectorAll('[data-row]')]
      .filter(row => row.offsetHeight).map(row => row.dataset.kind))]`);
  assert.ok(((await kinds()) as string[]).length > 1);
  await chrome.run(`document.querySelector('[data-by=kind][data-is=item]').click()`);
  assert.deepEqual(await kinds(), ['item']);
  await chrome.run(`document.getElementById('filter').focus()`);
  await chrome.type('leftovers');
  const rows = `[...document.querySelectorAll('[data-row]')].filter(row => row.offsetHeight).length`;
  assert.equal(await chrome.run(rows), 1);
  const search = await chrome.run('location.search');
  assert.equal(search, '?kind=item&q=leftovers');
  await chrome.open(`${address}/effects.html${search as string}`);
  assert.equal(await chrome.run(rows), 1);
  assert.equal(await chrome.run(`document.getElementById('filter').value`), 'leftovers');
});

test('search finds an effect and a battle, from any folder', async () => {
  for (const [page, name, file] of [
    ['index.html', 'Drizzle', 'effects/ability-drizzle.html'],
    [`${DIFFERS}.html`, 'turn/leftovers-fastest-first', 'turn/leftovers-fastest-first.html'],
  ] as const) {
    /* oxlint-disable no-await-in-loop */
    await chrome.open(`${address}/${page}`);
    await chrome.run(`document.getElementById('find').focus()`);
    await chrome.type(name);
    // The list it looks in is loaded only now.
    const found = await chrome.run(`new Promise(done => {
      const look = () => {
        const first = document.querySelector('#hits a');
        first ? done(first.href) : setTimeout(look, 10);
      };
      look();
      setTimeout(() => done('nothing'), 5000);
    })`);
    assert.equal(found, `${address}/${file}`);
    /* oxlint-enable no-await-in-loop */
  }
});

test('no link between pages is broken', () => {
  const pages = new Map(
    globSync('**/*.html', { cwd: site }).map(file => {
      const text = readFileSync(join(site, file), 'utf8');
      return [file, { text, ids: new Set([...text.matchAll(/\bid="([^"]+)"/g)].map(m => m[1])) }];
    }),
  );
  const broken: string[] = [];

  for (const [file, { text }] of pages) {
    for (const [, link = ''] of text.matchAll(/\bhref="([^"]*)"/g)) {
      if (!/^[a-z]+:/.test(link)) {
        const [path = '', id] = link.split('#');
        const target = path.replace(/\?.*$/, '');
        const page = target ? relative('.', join(dirname(file), target)) : file;
        const to = pages.get(page);

        if (!to || (id && !to.ids.has(id))) {
          broken.push(`${file}: ${link}`);
        }
      }
    }
  }

  // Every battle has a page, and so do the effects.
  const battles = globSync('*/**/*.json', { cwd: views });
  assert.ok(battles.length > 0);
  assert.ok(pages.size > battles.length);
  assert.deepEqual(broken.slice(0, 20), []);
});
