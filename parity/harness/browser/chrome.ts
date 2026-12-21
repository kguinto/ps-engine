// Opens pages in headless Chrome, for the parity site's tests (site.test.ts).
//
// It talks to Chrome over its debugging protocol with Node's own WebSocket, so nothing has to
// be installed but Chrome. `CHROME` says where that is, if it isn't in a usual place. Each
// browser has a new profile in a temporary folder, so nothing is left over from another run.

import { spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';

const USUAL_PLACES = [
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
];

interface Message {
  id?: number;
  sessionId?: string;
  method?: string;
  result?: unknown;
  error?: { message: string };
  params?: { exceptionDetails?: { exception?: { description?: string }; text: string } };
}

/** A running Chrome with one page open. */
export class Chrome {
  /** Errors that the pages' scripts didn't catch. */
  readonly errors: string[] = [];

  readonly #process: ChildProcess;

  readonly #profile: string;

  readonly #socket: WebSocket;

  readonly #waiting = new Map<number, (message: Message) => void>();

  readonly #events = new Map<string, () => void>();

  #session: string | undefined;

  #sent = 0;

  private constructor(process: ChildProcess, profile: string, socket: WebSocket) {
    this.#process = process;
    this.#profile = profile;
    this.#socket = socket;
    socket.addEventListener('message', ({ data }) => {
      this.#receive(JSON.parse(String(data)) as Message);
    });
  }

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
    let address: string | undefined;

    // Chrome picks a free port, and says which.
    for await (const line of createInterface({ input: running.stderr })) {
      address = /^DevTools listening on (.*)$/.exec(line)?.[1];

      if (address) {
        break;
      }
    }

    if (!address) {
      throw new Error('Chrome stopped before it was ready');
    }

    // Read on, or Chrome would stop once nobody took what it writes.
    running.stderr.resume();
    const socket = new WebSocket(address);
    await once(socket, 'open');
    const chrome = new Chrome(running, profile, socket);
    const { targetInfos } = (await chrome.#send('Target.getTargets')) as {
      targetInfos: { type: string; targetId: string }[];
    };
    const { sessionId } = (await chrome.#send('Target.attachToTarget', {
      targetId: targetInfos.find(target => target.type === 'page')?.targetId,
      flatten: true,
    })) as { sessionId: string };
    chrome.#session = sessionId;
    await chrome.#send('Page.enable');
    await chrome.#send('Runtime.enable');
    return chrome;
  }

  #receive({ id, method, params, ...message }: Message) {
    if (id !== undefined) {
      this.#waiting.get(id)?.(message);
      this.#waiting.delete(id);
    } else if (method === 'Runtime.exceptionThrown') {
      const details = params?.exceptionDetails;
      this.errors.push(details?.exception?.description ?? details?.text ?? 'unknown');
    } else if (method) {
      this.#events.get(method)?.();
      this.#events.delete(method);
    }
  }

  async #send(method: string, params: object = {}): Promise<unknown> {
    this.#sent += 1;
    const id = this.#sent;
    const reply = new Promise<Message>(resolve => {
      this.#waiting.set(id, resolve);
    });
    this.#socket.send(JSON.stringify({ id, method, params, sessionId: this.#session }));
    const { result, error } = await reply;

    if (error) {
      throw new Error(`${method}: ${error.message}`);
    }

    return result;
  }

  /** Opens a page, and waits until it has loaded. */
  async open(address: string) {
    // From a blank page, so that an address that differs only after the # loads again.
    for (const url of ['about:blank', address]) {
      const loaded = new Promise<void>(resolve => {
        this.#events.set('Page.loadEventFired', resolve);
      });
      // One after the other.
      // oxlint-disable-next-line no-await-in-loop
      await this.#send('Page.navigate', { url });
      // oxlint-disable-next-line no-await-in-loop
      await loaded;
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

  async stop() {
    const stopped = once(this.#process, 'exit');
    this.#socket.close();
    this.#process.kill();
    await stopped;
    rmSync(this.#profile, { recursive: true, force: true, maxRetries: 5 });
  }
}
