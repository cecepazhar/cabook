// The one save queue of the window, with its state readable by the shell.
import { SaveQueue } from './autosave';

export const queue = new SaveQueue(500);

const state = $state({ waiting: 0, failures: [] as string[] });

queue.subscribe(() => {
  state.waiting = queue.size;
  state.failures = queue.failures;
});

export const saveState = () => state;

let guarded = false;

/** Window close waits for the queue, at most three seconds, then asks. */
export async function guardWindowClose(question: () => string): Promise<void> {
  if (guarded || typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
  guarded = true;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const current = getCurrentWindow();
  await current.onCloseRequested(async (event) => {
    if (queue.size === 0) return;
    event.preventDefault();
    const saved = await Promise.race([
      queue.flush(),
      new Promise<boolean>((done) => setTimeout(() => done(false), 3000))
    ]);
    if (saved || window.confirm(question())) await current.destroy();
  });
}
