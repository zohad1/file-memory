export interface Version {
  id: number;
  time: number;
  path: string;
  /** `null` if the file was deleted or moved away. */
  size: number | null;
  from: string | null;
  to: string | null;
}

export interface Line {
  is: 'same' | 'old' | 'new' | 'skip';
  parts: { text: string; hit: boolean }[];
}

export interface Cell {
  sheet: string;
  at: string;
  old: string | null;
  new: string | null;
}

interface Counts {
  changed: number;
  added: number;
  removed: number;
}

export type Change =
  | { kind: 'same' }
  | { kind: 'picture' }
  | { kind: 'other' }
  | ({ kind: 'text'; unit: 'line' | 'paragraph'; lines?: Line[] } & Counts)
  | ({ kind: 'cells'; cells?: Cell[] } & Counts);

export interface Changed {
  old: Version | null;
  new: Version;
  /** `null` if there is nothing before it, or nothing after it. */
  change: Change | null;
}

export interface Entry {
  name: string;
  files: number;
  bytes: number;
  version: Version | null;
}

export interface Alarm {
  id: number;
  since: number;
  files: number;
}

export interface State {
  folders: string[];
  place: string | null;
  second: { place: string; there: boolean; time: number | null; trouble: string | null } | null;
  trouble: string | null;
  saving: string | null;
  left: number;
  files: number;
  versions: number;
  bytes: number;
  saved: number | null;
  looked: number | null;
  checked: number | null;
  damaged: string[];
  problems: { path: string; why: string }[];
  alarms: Alarm[];
}

export interface Settings {
  folders: string[];
  place: string | null;
  second: string | null;
  skip: string[];
  largest: number;
  rule: { all: number; hourly: number; gone: number };
}

export interface About {
  version: string;
  folders: string[];
  place: string;
  drives: { path: string; free: number; loose: boolean }[];
  starts: boolean;
}

/** Answers the pages: the program on a real computer, or the pretended one on the website. */
export interface Backend {
  /** On the website there are no real folders, so some things are left out. */
  real: boolean;
  ask<T>(name: string, ask?: Record<string, unknown>): Promise<T>;
  bytes(path: string, id: number): Promise<Uint8Array<ArrayBuffer>>;
}

async function post(name: string, ask: Record<string, unknown>): Promise<Response> {
  const response = await fetch(`/api/${name}`, { method: 'POST', body: JSON.stringify(ask) });
  if (!response.ok) {
    const { error } = (await response.json()) as { error: string };
    throw new Error(error);
  }
  return response;
}

export const program: Backend = {
  real: true,
  async ask<T>(name: string, ask = {}) {
    return (await (await post(name, ask)).json()) as T;
  },
  async bytes(path, id) {
    return new Uint8Array(await (await post('copy', { path, id })).arrayBuffer());
  },
};
