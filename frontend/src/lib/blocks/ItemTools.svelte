<script lang="ts">
  import type { Head } from '$lib/cabook/types';
  import { tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';
  import type { BlockContext } from './context';

  interface Props {
    ctx: BlockContext;
    list: string;
    head: Head;
    heads: Head[];
  }
  let { ctx, list, head, heads }: Props = $props();

  let open = $state(false);
  let name = $state('');

  const change = (key: Head, sort: number, hidden: boolean, label?: string) =>
    ctx.change({
      op: 'change_item',
      book: ctx.book(),
      list,
      key: key.key,
      // A pack item keeps its own translated label unless the user renamed it.
      label: label ?? (key.custom ? tx(key.label) : null),
      sort,
      hidden
    });

  async function move(by: number) {
    const from = heads.findIndex((h) => h.key === head.key);
    const to = from + by;
    if (to < 0 || to >= heads.length) return;
    const order = [...heads];
    order.splice(to, 0, ...order.splice(from, 1));
    for (const [i, h] of order.entries()) {
      if (!(await change(h, i * 10, h.hidden ?? false))) break;
    }
    open = false;
  }

  async function rename(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    const index = heads.findIndex((h) => h.key === head.key);
    if (await change(head, index * 10, head.hidden ?? false, name)) open = false;
  }

  async function toggleHidden() {
    const index = heads.findIndex((h) => h.key === head.key);
    if (await change(head, index * 10, !head.hidden)) open = false;
  }
</script>

<span class="relative inline-block print:hidden">
  <button
    type="button"
    class="rounded px-1 text-[var(--ca-text-muted)] hover:bg-[var(--ca-border)]"
    aria-expanded={open}
    aria-label="{t('cabook.itemMenu')}: {tx(head.label)}"
    onclick={() => {
      open = !open;
      name = tx(head.label);
    }}>⋯</button>
  {#if open}
    <div class="absolute left-0 top-6 z-20 flex w-60 flex-col gap-1 rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] p-2 text-sm shadow-lg">
      <form class="flex gap-1" onsubmit={rename}>
        <input class="min-w-0 flex-1 rounded border border-[var(--ca-border)] bg-transparent px-2 py-1" bind:value={name} maxlength="80" aria-label={t('cabook.rename')} />
        <button type="submit" class="rounded border border-[var(--ca-border)] px-2">{t('cabook.rename')}</button>
      </form>
      <button type="button" class="rounded px-2 py-1 text-left hover:bg-[var(--ca-border)]" onclick={() => move(-1)}>{t('cabook.moveUp')}</button>
      <button type="button" class="rounded px-2 py-1 text-left hover:bg-[var(--ca-border)]" onclick={() => move(1)}>{t('cabook.moveDown')}</button>
      <button type="button" class="rounded px-2 py-1 text-left hover:bg-[var(--ca-border)]" onclick={toggleHidden}>{head.hidden ? t('cabook.unhide') : t('cabook.hide')}</button>
    </div>
  {/if}
</span>
