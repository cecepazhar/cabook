import type { Cell, PageView, Value } from '$lib/cabook/types';
import type { WriteRequest } from '$lib/cabook/api';

/** What every block gets besides its own definition. It never knows the edition. */
export interface BlockContext {
  view: () => PageView;
  /** Queues one cell write. */
  saveCell: (cell: Cell, value: Value, now: boolean) => void;
  /** The value still waiting to be saved, else the stored one. */
  valueOf: (cell: Cell) => Value;
  /** Queues a write under its own key (table rows). */
  queue: (key: string, value: unknown, send: (value: unknown) => Promise<unknown>) => void;
  /** An immediate change that reloads the page: rows, items, people. */
  change: (request: WriteRequest) => Promise<boolean>;
  book: () => string;
}

export const cellKey = (c: Cell): string =>
  [c.at.block, c.at.period, c.at.person, c.at.item, c.at.field].join('|');
