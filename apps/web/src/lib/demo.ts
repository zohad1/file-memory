import type { Backend, State, Version } from './backend.ts';
import engine from './demo.wasm?url';

const FOLDER = 'C:\\Users\\Amna\\Documents';
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const LETTER = `${FOLDER}\\Letter to the school.txt`;
const COSTS = `${FOLDER}\\Costs.csv`;
const STORY = `${FOLDER}\\Story.txt`;

type Texts = Record<string, string>;

/** What was on this computer in the last days: how long ago, and what was written. */
function past(): [number, Texts][] {
  const weeks: Texts = {};
  for (let i = 1; i <= 44; i++) {
    const week = String(i).padStart(2, '0');
    weeks[`${FOLDER}\\Lectures\\Week ${week}.txt`] =
      `Notes of week ${i}\nRead chapter ${i} before the next lecture.\n`;
  }
  return [
    [
      9 * DAY,
      { ...weeks, [STORY]: 'The fisherman went out before the sun.\nThe sea was quiet.\n' },
    ],
    [
      8 * DAY + 3 * HOUR,
      {
        [STORY]:
          'The fisherman went out before the sun.\nThe sea was quiet, too quiet.\nHe had one net and no luck.\n',
        [COSTS]: 'Item,Rs\nRent,32000\nSchool,8500\nPower,6100\n',
      },
    ],
    [
      2 * DAY + HOUR,
      {
        [LETTER]:
          'Dear Ms Khan,\nmy daughter was ill on Monday and Tuesday.\nShe will come back on Thursday.\nAmna\n',
        [COSTS]: 'Item,Rs\nRent,32000\nSchool,9100\nPower,6100\nDoctor,2500\n',
      },
    ],
    [
      3 * HOUR,
      {
        [LETTER]:
          'Dear Ms Khan,\nmy daughter was ill on Monday and Tuesday.\nShe will come back on Friday.\nThank you for your patience.\nAmna\n',
      },
    ],
    // Somebody deleted almost the whole story and saved it.
    [40 * MINUTE, { [STORY]: 'The fisherman\n' }],
  ];
}

interface Exports {
  memory: WebAssembly.Memory;
  room(length: number): number;
  give_back(at: number, length: number): void;
  answer(at: number, length: number): number;
}

export interface PowerCut {
  /** How many steps of saving were done. */
  step: number;
  before: number;
  after: number;
  read: number;
}

/** So long nobody may type before the file is saved. The program waits a little longer. */
const QUIET = 900;

/** A computer that is only pretended, with the real engine of the program in it. */
export class DemoComputer implements Backend {
  readonly real = false;
  readonly letter = LETTER;
  files: ReadonlyMap<string, string> = new Map();
  #engine: Exports;
  #state: Pick<State, 'saved' | 'saving'> = { saved: null, saving: null };
  #waiting = new Set<string>();
  #timer = 0;
  #listeners = new Set<() => void>();

  private constructor(engine: Exports) {
    this.#engine = engine;
    this.#call('begin', {});
    const now = Date.now();
    for (const [ago, texts] of past()) this.#save(Object.entries(texts), [], now - ago);
  }

  static async start(): Promise<DemoComputer> {
    const bytes = await (await fetch(engine)).arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes);
    return new DemoComputer(instance.exports as unknown as Exports);
  }

  subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #bytes(name: string, ask: object): Uint8Array<ArrayBuffer> {
    const question = new TextEncoder().encode(JSON.stringify({ name, ask }));
    const { memory, room, answer, give_back } = this.#engine;
    const at = room(question.length);
    new Uint8Array(memory.buffer, at, question.length).set(question);
    const found = answer(at, question.length);
    const length = new DataView(memory.buffer).getUint32(found, true);
    const kind = new Uint8Array(memory.buffer)[found + 4];
    const bytes = new Uint8Array(memory.buffer).slice(found + 5, found + 5 + length);
    give_back(found, length + 5);
    if (kind === 1) throw new Error(new TextDecoder().decode(bytes));
    return bytes;
  }

  #call<T>(name: string, ask: object): T {
    return JSON.parse(new TextDecoder().decode(this.#bytes(name, ask))) as T;
  }

  #save(texts: [string, string][], gone: string[], now = Date.now()) {
    const files = new Map(this.files);
    for (const path of gone) files.delete(path);
    for (const [path, text] of texts) files.set(path, text);
    this.#call('save', { now, gone, files: texts.map(([path, text]) => ({ path, text })) });
    this.#state.saved = now;
    this.#show(files);
  }

  #show(files: ReadonlyMap<string, string>) {
    this.files = files;
    for (const listener of this.#listeners) listener();
  }

  /** Saves what was typed and not saved yet. */
  #flush() {
    clearTimeout(this.#timer);
    const texts = [...this.#waiting].map((path): [string, string] => [
      path,
      this.files.get(path) ?? '',
    ]);
    this.#waiting.clear();
    this.#state.saving = null;
    if (texts.length > 0) this.#save(texts, []);
  }

  write(path: string, text: string) {
    this.#show(new Map(this.files).set(path, text));
    this.#waiting.add(path);
    this.#state.saving = path;
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => this.#flush(), QUIET);
  }

  delete(path: string) {
    this.#flush();
    this.#save([], [path]);
  }

  /** Saves the file, and in the middle of that the power goes off. */
  pullThePlug(path: string): PowerCut {
    clearTimeout(this.#timer);
    const text = this.files.get(path) ?? '';
    const now = Date.now();
    // Something has to be different, or there would be nothing to save.
    const files = [{ path, text: this.#waiting.has(path) ? text : `${text} ` }];
    const cut = this.#call<PowerCut>('cut', { now, files });
    // After the start it finds the file that is different, as the program does.
    if (this.#waiting.has(path)) this.#timer = window.setTimeout(() => this.#flush(), 1500);
    return cut;
  }

  /** What ransomware does: it makes every file unreadable and gives it another name. */
  harm() {
    this.#flush();
    const texts = [...this.files.keys()].map((path, i): [string, string] => [
      `${path}.locked`,
      Array.from({ length: 24 }, (_, j) => ((i * 131 + j * 7919) % 65_536).toString(16)).join(' '),
    ]);
    this.#save(texts, [...this.files.keys()]);
  }

  async bytes(path: string, id: number) {
    return this.#bytes('copy', { path, id });
  }

  #text(path: string, id: number): string {
    return new TextDecoder().decode(this.#bytes('copy', { path, id }));
  }

  async ask<T>(name: string, ask: Record<string, unknown> = {}): Promise<T> {
    return this.#answer(name, ask) as T;
  }

  #answer(name: string, ask: Record<string, unknown>): unknown {
    switch (name) {
      case 'state':
        return {
          ...this.#call<object>('state', {}),
          ...this.#state,
          folders: [FOLDER],
          place: 'D:\\File Memory',
          second: null,
          trouble: null,
          left: 0,
          looked: this.#state.saved,
          checked: null,
          problems: [],
        };
      case 'restore': {
        this.#flush();
        const { path, id, to, beside } = ask as Record<string, string> & { id: number };
        const place = beside
          ? `${to}`.replace(/(\.[^.\\]*)?$/, (end) => ` (${beside.replaceAll(':', '-')})${end}`)
          : `${to ?? path}`;
        this.#save([[place, this.#text(`${path}`, id)]], []);
        return place;
      }
      case 'restore-folder': {
        this.#flush();
        const texts = this.#within(`${ask.start}`, Number(ask.time))
          .map(({ path, id }): [string, string] => [path, this.#text(path, id)])
          .filter(([path, text]) => this.files.get(path) !== text);
        if (texts.length > 0) this.#save(texts, []);
        return { done: texts.length, failed: [] };
      }
      default:
        return this.#call(name, { ...ask, now: Date.now() });
    }
  }

  /** All files below a folder, as they were at a time. */
  #within(start: string, time: number): Version[] {
    interface Found {
      name: string;
      version: Version | null;
    }
    const list = this.#call<Found[]>('folder', { start, time });
    return list.flatMap(({ name, version }) => version ?? this.#within(`${start}${name}\\`, time));
  }
}
