// Opens pages in headless Chrome, for the parity site's tests (site.test.ts).
//
// It talks to Chrome over its debugging protocol with Node's own WebSocket, so nothing has to
// be installed but Chrome. `CHROME` says where that is, if it isn't in a usual place. Each
// browser has a new profile in a temporary folder, so nothing is left over from another run.
//
// Nothing here waits for ever: a test fails if Chrome stops, or takes too long over one thing.

import { spawn } from 'node:child_process';
import type { ChildProcess, ChildProcessByStdio } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import type { Readable } from 'node:stream';

const USUAL_PLACES = [
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
];

/** The longest that Chrome can take over one thing, in milliseconds. It's far longer than it
 * needs, so that a slow computer doesn't fail a test. */
const LIMIT = 30_000;

interface Message {
  id?: number;
  sessionId?: string;
  method?: string;
  result?: unknown;
  error?: { message: string };
  params?: {
    exceptionDetails?: { exception?: { description?: string }; text: string };
    loaderId?: string;
    name?: string;
  };
}

/** Waits for something, but fails if it takes longer than the limit. */
async function within<T>(promise: Promise<T>, what: string): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<never>((_resolve, reject) => {
    timer = setTimeout(() => {
      reject(new Error(`${what} took over ${LIMIT / 1000} seconds`));
    }, LIMIT);
  });

  try {
    return await Promise.race([promise, late]);
  } finally {
    clearTimeout(timer);
  }
}

/** Waits until Chrome is ready, and connects to it. */
async function connect(running: ChildProcessByStdio<null, null, Readable>): Promise<WebSocket> {
  // Stopping it ends what it writes, and so the loop below.
  const timer = setTimeout(() => running.kill(), LIMIT);
  let address: string | undefined;

  // Chrome picks a free port, and says which.
  for await (const line of createInterface({ input: running.stderr })) {
    address = /^DevTools listening on (.*)$/.exec(line)?.[1];

    if (address) {
      break;
    }
  }

  clearTimeout(timer);

  if (!address) {
    throw new Error('Chrome stopped, or was too slow, before it was ready');
  }

  // Read on, or Chrome would stop once nobody took what it writes.
  running.stderr.resume();
  const socket = new WebSocket(address);
  await within(once(socket, 'open'), 'connecting to Chrome');
  return socket;
}

/** Stops Chrome if it's still running, and removes its profile. */
async function quit(running: ChildProcess, profile: string) {
  // It has no pid if it never started.
  if (running.pid !== undefined && running.exitCode === null && running.signalCode === null) {
    const stopped = once(running, 'exit');
    running.kill();
    await stopped;
  }

  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}

/** A running Chrome with one page open. */
export class Chrome {
  /** Errors that the pages' scripts didn't catch. */
  readonly errors: string[] = [];

  readonly #process: ChildProcess;

  readonly #profile: string;

  readonly #socket: WebSocket;

  readonly #waiting = new Map<number, (message: Message) => void>();

  /** Rejects when the connection to Chrome closes, as it does if Chrome crashes. */
  readonly #closed: Promise<never>;

  /** The pages that have loaded, by the id each load has. */
  readonly #loaded = new Set<string>();

  #onLoad: (() => void) | undefined;

  #session: string | undefined;

  #sent = 0;

  private constructor(process: ChildProcess, profile: string, socket: WebSocket) {
    this.#process = process;
    this.#profile = profile;
    this.#socket = socket;
    socket.addEventListener('message', ({ data }) => {
      this.#receive(JSON.parse(String(data)) as Message);
    });
    this.#closed = new Promise<never>((_resolve, reject) => {
      socket.addEventListener('close', () => {
        reject(new Error('Chrome closed the connection'));
      });
    });
    // It also closes when the tests are done, with nothing waiting.
    this.#closed.catch(() => {});
  }

  /** Starts Chrome, with a blank page open. */
  static async start(): Promise<Chrome> {
    const program = process.env['CHROME'] ?? USUAL_PLACES.find(place => existsSync(place));

    if (!program) {
      throw new Error('Chrome is not in a usual place: set CHROME to its path');
    }

    const profile = mkdtempSync(join(tmpdir(), 'parity-chrome-'));
    const running = spawn(
      program,
      [
        '--headless=new',
        '--remote-debugging-port=0',
        `--user-data-dir=${profile}`,
        '--no-first-run',
        '--disable-background-networking',
        '--window-size=1200,900',
        'about:blank',
      ],
      { stdio: ['ignore', 'ignore', 'pipe'] },
    );

    try {
      const chrome = new Chrome(running, profile, await connect(running));
      await chrome.#attach();
      return chrome;
    } catch (error) {
      await quit(running, profile);
      throw error;
    }
  }

  /** Attaches to the page that Chrome opened with. */
  async #attach() {
    const { targetInfos } = (await this.#send('Target.getTargets')) as {
      targetInfos: { type: string; targetId: string }[];
    };
    const { sessionId } = (await this.#send('Target.attachToTarget', {
      targetId: targetInfos.find(target => target.type === 'page')?.targetId,
      flatten: true,
    })) as { sessionId: string };
    this.#session = sessionId;
    await this.#send('Page.enable');
    await this.#send('Page.setLifecycleEventsEnabled', { enabled: true });
    await this.#send('Runtime.enable');
  }

  #receive({ id, method, params, ...message }: Message) {
    if (id !== undefined) {
      this.#waiting.get(id)?.(message);
      this.#waiting.delete(id);
    } else if (method === 'Runtime.exceptionThrown') {
      const details = params?.exceptionDetails;
      this.errors.push(details?.exception?.description ?? details?.text ?? 'unknown');
    } else if (method === 'Page.lifecycleEvent' && params?.name === 'load' && params.loaderId) {
      this.#loaded.add(params.loaderId);
      this.#onLoad?.();
    }
  }

  async #send(method: string, params: object = {}): Promise<unknown> {
    this.#sent += 1;
    const id = this.#sent;
    const reply = new Promise<Message>(resolve => {
      this.#waiting.set(id, resolve);
    });
    this.#socket.send(JSON.stringify({ id, method, params, sessionId: this.#session }));
    const { result, error } = await this.#wait(reply, method);

    if (error) {
      throw new Error(`${method}: ${error.message}`);
    }

    return result;
  }

  /** Waits for something from Chrome, but not once it has stopped or for too long. */
  #wait<T>(promise: Promise<T>, what: string): Promise<T> {
    return within(Promise.race([promise, this.#closed]), what);
  }

  /** Opens a page, and waits until it has loaded. */
  async open(address: string) {
    // From a blank page, so that an address that differs only after the # loads again.
    for (const url of ['about:blank', address]) {
      // One after the other.
      /* oxlint-disable no-await-in-loop */
      const { loaderId, errorText } = (await this.#send('Page.navigate', { url })) as {
        loaderId: string;
        errorText?: string;
      };

      if (errorText) {
        throw new Error(`can't open ${url}: ${errorText}`);
      }

      // By its id, since the page before could still be saying that it has loaded.
      const loaded = new Promise<void>(resolve => {
        this.#onLoad = () => {
          if (this.#loaded.has(loaderId)) {
            resolve();
          }
        };

        this.#onLoad();
      });
      await this.#wait(loaded, `loading ${url}`);
      /* oxlint-enable no-await-in-loop */
    }
  }

  /** Runs some JavaScript in the page, and gives back its value, which JSON has to be able to
   * hold. A promise is waited for. */
  async run(expression: string): Promise<unknown> {
    const { result, exceptionDetails } = (await this.#send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
      userGesture: true,
    })) as {
      result: { value?: unknown };
      exceptionDetails?: { exception?: { description?: string } };
    };

    if (exceptionDetails) {
      throw new Error(exceptionDetails.exception?.description ?? `can't run ${expression}`);
    }

    return result.value;
  }

  /** Presses and lets go of a letter's key, wherever the page has its focus. */
  async press(letter: string) {
    const key = { key: letter, code: `Key${letter.toUpperCase()}` };
    await this.#send('Input.dispatchKeyEvent', { type: 'keyDown', text: letter, ...key });
    await this.#send('Input.dispatchKeyEvent', { type: 'keyUp', ...key });
  }

  /** Types into whatever has the focus. */
  async type(text: string) {
    await this.#send('Input.insertText', { text });
  }

  /** Stops Chrome, and removes its profile. */
  async stop() {
    this.#socket.close();
    await quit(this.#process, this.#profile);
  }
}
