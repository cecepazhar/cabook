import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SaveQueue } from './autosave';

describe('SaveQueue', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('waits for the pause and sends only the newest value', async () => {
    const send = vi.fn().mockResolvedValue(undefined);
    const queue = new SaveQueue(500);
    queue.set('a', 'r', send);
    await vi.advanceTimersByTimeAsync(499);
    queue.set('a', 'ru', send);
    await vi.advanceTimersByTimeAsync(499);
    expect(send).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenCalledWith('ru');
    expect(queue.size).toBe(0);
  });

  it('keeps a failed value and saves it on retry', async () => {
    const send = vi.fn().mockRejectedValueOnce(new Error('disk full')).mockResolvedValue(undefined);
    const queue = new SaveQueue(500);
    queue.set('a', 'catatan', send);
    expect(await queue.flush()).toBe(false);
    expect(queue.draft('a')?.value).toBe('catatan');
    expect(queue.failures).toEqual(['disk full']);
    expect(await queue.retry()).toBe(true);
    expect(send).toHaveBeenLastCalledWith('catatan');
    expect(queue.draft('a')).toBeUndefined();
  });

  it('never lets an older write finish after a newer one', async () => {
    const order: string[] = [];
    let release = () => {};
    const slow = (value: unknown) =>
      new Promise<void>((done) => {
        release = () => {
          order.push(String(value));
          done();
        };
      });
    const fast = async (value: unknown) => void order.push(String(value));
    const queue = new SaveQueue(0);
    queue.set('a', 'lama', slow);
    await vi.advanceTimersByTimeAsync(1);
    queue.set('a', 'baru', fast);
    await vi.advanceTimersByTimeAsync(1);
    expect(order).toEqual([]);
    release();
    expect(await queue.flush()).toBe(true);
    expect(order).toEqual(['lama', 'baru']);
  });
});
