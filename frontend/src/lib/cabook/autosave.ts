/**
 * Write queue for everything the user types. One entry per address: the newest value wins,
 * writes of one address never overlap, and a failed value stays queued and on screen.
 */
export type Send = (value: unknown) => Promise<unknown>;

interface Entry {
  value: unknown;
  send: Send;
  error: string | null;
}

export class SaveQueue {
  private pending = new Map<string, Entry>();
  private timers = new Map<string, ReturnType<typeof setTimeout>>();
  private running = new Map<string, Promise<void>>();
  private listeners = new Set<() => void>();

  constructor(private readonly delay = 500) {}

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private changed() {
    for (const listener of this.listeners) listener();
  }

  set(key: string, value: unknown, send: Send, now = false): void {
    this.pending.set(key, { value, send, error: null });
    clearTimeout(this.timers.get(key));
    this.timers.set(
      key,
      setTimeout(() => void this.run(key), now ? 0 : this.delay)
    );
    this.changed();
  }

  /** The value that is not yet acknowledged, so a reload cannot bring back older text. */
  draft(key: string): { value: unknown } | undefined {
    return this.pending.get(key);
  }

  private run(key: string): Promise<void> {
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
    const previous = this.running.get(key) ?? Promise.resolve();
    const next = previous.then(async () => {
      const entry = this.pending.get(key);
      if (!entry) return;
      try {
        await entry.send(entry.value);
        if (this.pending.get(key) === entry) this.pending.delete(key);
      } catch (e) {
        entry.error = errorText(e);
      }
      this.changed();
    });
    this.running.set(key, next);
    return next;
  }

  /** Sends everything now. `false` when something could not be saved. */
  async flush(): Promise<boolean> {
    await Promise.all([...this.pending.keys()].map((key) => this.run(key)));
    await Promise.all([...this.running.values()]);
    return this.pending.size === 0;
  }

  retry(): Promise<boolean> {
    return this.flush();
  }

  get size(): number {
    return this.pending.size;
  }

  get failures(): string[] {
    return [...this.pending.values()].flatMap((e) => (e.error ? [e.error] : []));
  }
}

export function errorText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  if (e && typeof e === 'object') {
    const o = e as Record<string, unknown>;
    for (const k of ['message', 'detail', 'error']) {
      if (typeof o[k] === 'string') return o[k] as string;
    }
    return JSON.stringify(e);
  }
  return String(e);
}
