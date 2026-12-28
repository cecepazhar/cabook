<script lang="ts">
  import { onMount } from 'svelte';
  import { beforeNavigate, goto } from '$app/navigation';
  import { t } from '$lib/i18n/index.svelte';
  import type { PageQuery, PageView, Value, Cell } from './types';
  import { periodLabel, tx } from './text';
  import { write, type WriteRequest } from './api';
  import { errorText } from './autosave';
  import { guardWindowClose, queue, saveState } from './saving.svelte';
  import BlockList from '$lib/blocks/BlockList.svelte';
  import { cellKey, type BlockContext } from '$lib/blocks/context';

  interface Props {
    /** Book id, empty for a preview. */
    book: string;
    query: PageQuery;
    load: (query: PageQuery) => Promise<PageView>;
    /** Navigates to another period or person of the same page. */
    go: (change: Partial<PageQuery>) => void;
  }
  let { book, query, load, go }: Props = $props();

  let view = $state<PageView | null>(null);
  let failure = $state('');
  let message = $state('');
  let showHidden = $state(false);
  // Bumped on every queue change so pending values are read again.
  let version = $state(0);
  let requested = 0;
  let reloadTimer: ReturnType<typeof setTimeout> | undefined;

  async function refresh() {
    const ticket = ++requested;
    try {
      const next = await load({ ...query, show_hidden: showHidden });
      // A slower, older answer never replaces a newer one.
      if (ticket === requested) {
        view = next;
        failure = '';
      }
    } catch (e) {
      if (ticket === requested) failure = errorText(e);
    }
  }

  $effect(() => {
    void [book, query.page, query.period, query.person, query.date, showHidden];
    void refresh();
  });

  // Hana wrote something: show it.
  $effect(() => {
    const changed = () => void refresh();
    window.addEventListener('cabook:changed', changed);
    return () => window.removeEventListener('cabook:changed', changed);
  });

  const saving = saveState();

  onMount(() => {
    let before = queue.size;
    const stop = queue.subscribe(() => {
      version += 1;
      // Computed results change once a write is acknowledged.
      if (queue.size < before) {
        clearTimeout(reloadTimer);
        reloadTimer = setTimeout(() => void refresh(), 250);
      }
      before = queue.size;
    });
    void guardWindowClose(() => t('cabook.closeAnyway'));
    return () => {
      stop();
      clearTimeout(reloadTimer);
      void queue.flush();
    };
  });

  beforeNavigate(() => {
    void queue.flush();
  });

  const context: BlockContext = {
    view: () => view!,
    book: () => book,
    valueOf(cell: Cell): Value {
      void version;
      const draft = queue.draft(`${book}|${cellKey(cell)}`);
      return draft ? (draft.value as Value) : cell.value;
    },
    saveCell(cell, value, now) {
      if (view?.demo) return;
      const at = cell.at;
      queue.set(`${book}|${cellKey(cell)}`, value, (v) => write({ op: 'set_entry', book, at, value: v }), now);
    },
    queue(key, value, send) {
      queue.set(`${book}|${key}`, value, send);
    },
    async change(request: WriteRequest) {
      message = '';
      if (!(await queue.flush())) return false;
      try {
        await write(request);
        await refresh();
        return true;
      } catch (e) {
        message = errorText(e);
        return false;
      }
    }
  };

  async function move(change: Partial<PageQuery>) {
    await queue.flush();
    go(change);
  }

  function shortcut(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.closest('input, textarea, select');
    if (!view) return;
    if (e.altKey && e.key === 'ArrowLeft' && view.previous) {
      e.preventDefault();
      void move({ period: view.previous });
    } else if (e.altKey && e.key === 'ArrowRight' && view.next) {
      e.preventDefault();
      void move({ period: view.next });
    } else if (!typing && !e.ctrlKey && !e.metaKey && e.key.toLowerCase() === 't' && view.today) {
      void move({ period: view.today });
    }
  }

  function print() {
    if (!view) return;
    const params = new URLSearchParams({ page: view.page, period: view.period.key });
    if (book) params.set('book', book);
    else params.set('demo', new URLSearchParams(location.search).get('demo') ?? '');
    if (view.person) params.set('person', view.person);
    void queue.flush().then(() => goto(`/cetak?${params}`));
  }

  const button = 'rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-3 py-1 text-sm disabled:opacity-40';
</script>

<svelte:window onkeydown={shortcut} />

{#if failure}
  <p class="rounded-md border border-[var(--ca-danger)] p-3 text-sm" role="alert">{failure} <button class={button} onclick={refresh}>{t('cabook.retry')}</button></p>
{/if}

{#if view}
  <header class="mb-3 flex flex-wrap items-center gap-2">
    <div class="mr-auto">
      <p class="m-0 text-xs text-[var(--ca-text-muted)]">{view.bookTitle}</p>
      <h1 class="m-0 text-xl font-semibold">{tx(view.title)}</h1>
    </div>
    {#if view.kind !== 'book'}
      <nav class="flex items-center gap-1" aria-label={t('cabook.period')}>
        <button class={button} disabled={!view.previous} aria-label={t('cabook.previous')} aria-keyshortcuts="Alt+ArrowLeft" onclick={() => move({ period: view!.previous })}>◄</button>
        <span class="min-w-40 text-center text-sm font-medium" aria-live="polite" data-period={view.period.key}>{periodLabel(view.period)}</span>
        <button class={button} disabled={!view.next} aria-label={t('cabook.next')} aria-keyshortcuts="Alt+ArrowRight" onclick={() => move({ period: view!.next })}>►</button>
        <button class={button} disabled={!view.today} aria-keyshortcuts="T" onclick={() => move({ period: view!.today })}>{t('cabook.today')}</button>
        <input type="date" class={button} aria-label={t('cabook.jumpTo')} onchange={(e) => e.currentTarget.value && move({ period: null, date: e.currentTarget.value })} />
      </nav>
    {/if}
    {#if view.people.length > 1 || (view.people.length === 1 && view.blocks.some((b) => b.perPerson))}
      <select class={button} aria-label={t('cabook.person')} value={view.person} onchange={(e) => move({ person: e.currentTarget.value })}>
        {#each view.people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    {/if}
    <button class={button} onclick={print}>{t('cabook.print')}</button>
  </header>

  {#if view.demo}
    <p class="mb-3 rounded-md border border-[var(--ca-warning)] p-2 text-sm">{t('cabook.demoNotice')} <a class="underline" href="/rak">{t('cabook.buyOrKey')}</a></p>
  {:else if !view.writable}
    <p class="mb-3 rounded-md border border-[var(--ca-warning)] p-2 text-sm">{t('cabook.readOnlyNotice')} <a class="underline" href="/rak">{t('cabook.renew')}</a></p>
  {/if}
  {#if saving.failures.length}
    <p class="sticky top-0 z-30 mb-3 rounded-md border border-[var(--ca-danger)] bg-[var(--ca-surface)] p-2 text-sm" role="alert">
      {t('cabook.notSaved')} <span class="text-[var(--ca-text-muted)]">{saving.failures[0]}</span>
      <button class={button} onclick={() => queue.retry()}>{t('cabook.retry')}</button>
    </p>
  {/if}
  {#if message}<p class="mb-3 rounded-md border border-[var(--ca-danger)] p-2 text-sm" role="alert">{message}</p>{/if}

  <div class="flex flex-col gap-3">
    <BlockList blocks={view.blocks} ctx={context} />
  </div>

  <label class="mt-3 flex items-center gap-2 text-sm text-[var(--ca-text-muted)] print:hidden">
    <input type="checkbox" bind:checked={showHidden} /> {t('cabook.showHidden')}
  </label>
  <p class="sr-only" aria-live="polite">{saving.waiting ? t('cabook.saving') : t('cabook.saved')}</p>
{:else if !failure}
  <div class="flex flex-col gap-3" aria-busy="true" aria-label={t('cabook.loading')}>
    {#each [1, 2, 3] as n (n)}<div class="h-24 animate-pulse rounded-lg bg-[var(--ca-border)]"></div>{/each}
  </div>
{/if}
