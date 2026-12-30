import { createContext, useContext, useEffect, useState } from 'react';
import { type Backend, program, type State } from './backend.ts';

export const BackendContext = createContext<Backend>(program);

export function useBackend(): Backend {
  return useContext(BackendContext);
}

/** Asks again when the question or `fresh` changes. The old answer stays until then. */
export function useAsk<T>(name: string, ask: Record<string, unknown>, fresh?: unknown) {
  const backend = useBackend();
  const [answer, setAnswer] = useState<{ of: string; value?: T; error?: string }>();
  const question = JSON.stringify([name, ask]);
  useEffect(() => {
    let current = true;
    backend.ask<T>(name, ask).then(
      (value) => current && setAnswer({ of: question, value }),
      (error: Error) => current && setAnswer({ of: question, error: error.message }),
    );
    return () => {
      current = false;
    };
  }, [backend, question, fresh]);
  return answer?.of === question ? answer : undefined;
}

const EVERY = 700;

/** How it is at the moment. `null` if the program does not answer. */
export function useStatus(): State | null | undefined {
  const backend = useBackend();
  const [state, setState] = useState<State | null>();
  useEffect(() => {
    let timer = 0;
    let current = true;
    let last = '';
    async function look() {
      try {
        const state = await backend.ask<State>('state');
        const text = JSON.stringify(state);
        // Without a change, nothing has to be drawn.
        if (current && text !== last) setState(state);
        last = text;
      } catch {
        last = '';
        if (current) setState(null);
      }
      if (current) timer = window.setTimeout(look, EVERY);
    }
    look();
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [backend]);
  return state;
}
