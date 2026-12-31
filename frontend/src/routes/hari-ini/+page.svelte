<script lang="ts">
  import { EmptyState, PageContainer, PageHeader } from '@cecepazhar/caui';
  import { getLocale, setLocale, t } from '$lib/i18n/index.svelte';
  import SummaryBlock from '$lib/blocks/SummaryBlock.svelte';
  import CalmButtons from '$lib/cabook/CalmButtons.svelte';
  import { readMonths, readShelf, readToday, write } from '$lib/cabook/api';
  import { errorText } from '$lib/cabook/autosave';
  import { invoke_cabookBackup } from '$lib/api/generated_bindings';
  import { formatDate, tx } from '$lib/cabook/text';
  import type { TodayCard } from '$lib/cabook/types';

  let data = $state<{ date: string; cards: TodayCard[] } | null>(null);
  let failure = $state('');
  let edition = $state('');

  // From three days before a fasting month until its start is confirmed, ask when it begins.
  let askStart = $state<{ year: number; month: number; estimated: string } | null>(null);
  let startFailure = $state('');
  let savingStart = $state(false);

  async function checkStart(cards: TodayCard[]) {
    const soon = cards.find((c) => c.period.startsWith('H:') && c.daysUntil > 0 && c.daysUntil <= 3);
    if (!soon) {
      askStart = null;
      return;
    }
    const [year, month] = soon.period.slice(2).split('-').map(Number);
    const [{ months }, shelf] = await Promise.all([readMonths(year), readShelf()]);
    const found = months.find((m) => m.month === month && !m.confirmed);
    edition = shelf.editions.find((e) => e.status === 'licensed')?.key ?? '';
    askStart = found ? { year, month, estimated: found.estimated } : null;
  }

  function load() {
    failure = '';
    askStart = null;
    readToday().then((d) => {
      data = d;
      return checkStart(d.cards);
    }).catch((e) => (failure = errorText(e)));
  }
  load();

  const shiftDate = (iso: string, days: number) => {
    const date = new Date(`${iso}T00:00:00Z`);
    date.setUTCDate(date.getUTCDate() + days);
    return date.toISOString().slice(0, 10);
  };

  async function chooseStart(start: string) {
    if (!askStart || !edition) return;
    startFailure = '';
    savingStart = true;
    try {
      await write({ op: 'set_month_start', edition, year: askStart.year, month: askStart.month, start });
      load();
    } catch (e) {
      startFailure = errorText(e);
    }
    savingStart = false;
  }

  let remind = $state(false);
  invoke_cabookBackup({ op: 'status' }).then((s) => (remind = s.remind), () => {});

  const link = (card: TodayCard, period: string) =>
    `/buku?${new URLSearchParams({ book: card.book, page: card.page, period })}`;
</script>

<PageContainer surface="none">
  <PageHeader title={t('nav.hari-ini')} />
  {#if data}<p class="mt-0 text-[var(--ca-text-muted)]">{formatDate(data.date, { dateStyle: 'full' })}</p>{/if}
  {#if askStart}
    <div class="mb-2 rounded-lg border border-[var(--ca-border)] bg-[var(--ca-surface)] p-3 text-sm" role="status">
      <p class="m-0">{t('cabook.askStart')}</p>
      <div class="mt-2 flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 disabled:opacity-40"
          disabled={!edition || savingStart}
          onclick={() => chooseStart(shiftDate(askStart!.estimated, -1))}
        >{t('cabook.askEarlier', { date: formatDate(shiftDate(askStart!.estimated, -1), { dateStyle: 'medium' }) })}</button>
        <button
          type="button"
          class="rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 disabled:opacity-40"
          disabled={!edition || savingStart}
          onclick={() => chooseStart(askStart!.estimated)}
        >{t('cabook.askMatch', { date: formatDate(askStart!.estimated, { dateStyle: 'medium' }) })}</button>
        <button
          type="button"
          class="rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 disabled:opacity-40"
          disabled={!edition || savingStart}
          onclick={() => chooseStart(shiftDate(askStart!.estimated, 1))}
        >{t('cabook.askLater', { date: formatDate(shiftDate(askStart!.estimated, 1), { dateStyle: 'medium' }) })}</button>
        <a class="underline" href="/settings?tab=hijri">{t('cabook.askStartOpen')}</a>
      </div>
      {#if startFailure}<p class="mb-0 mt-1 text-sm text-[var(--ca-danger)]" role="alert">{startFailure}</p>{/if}
    </div>
  {/if}
  {#if remind}
    <p class="text-sm" role="status">{t('cabook.backupReminder')} <a class="underline" href="/settings">{t('cabook.backupOpen')}</a></p>
  {/if}
  {#if failure}
    <p role="alert">{failure} <button class="underline" onclick={load}>{t('cabook.retry')}</button></p>
  {:else if data && data.cards.length === 0}
    <EmptyState title={t('cabook.welcome')} description={t('cabook.welcomeText')} />
    <div class="flex flex-wrap items-center justify-center gap-3 text-sm">
      <select class="rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1" value={getLocale()} aria-label={t('cabook.language')} onchange={(e) => setLocale(e.currentTarget.value === 'en' ? 'en' : 'id')}>
        <option value="id">Bahasa Indonesia</option>
        <option value="en">English</option>
      </select>
      <a class="underline" href="/buku?demo=contoh">{t('cabook.viewSample')}</a>
      <a class="underline" href="/rak">{t('cabook.openShelf')}</a>
    </div>
  {:else if data}
    <ul class="m-0 grid list-none gap-3 p-0 md:grid-cols-2">
      {#each data.cards as card (`${card.book}|${card.page}`)}
        <li class="rounded-lg border border-[var(--ca-border)] bg-[var(--ca-surface)] p-4">
          <p class="m-0 text-xs text-[var(--ca-text-muted)]">{card.bookTitle}</p>
          <h2 class="mb-2 mt-0 text-lg font-semibold">{tx(card.title)}</h2>
          {#if card.daysUntil > 0}
            <p class="m-0 text-sm">{t('cabook.startsIn', { days: card.daysUntil, date: formatDate(card.date, { dateStyle: 'long' }) })}</p>
          {:else if card.daysUntil === 0 && card.total !== undefined}
            <p class="m-0 text-sm tabular-nums">{t('cabook.filled', { done: card.done ?? 0, total: card.total })}</p>
          {/if}
          {#each card.offSeason ?? [] as block (block.ref)}
            <h3 class="mb-2 mt-3 text-sm font-semibold">{tx(block.title)}</h3>
            <SummaryBlock {block} />
          {/each}
          <p class="mb-0 mt-3 flex gap-3 text-sm">
            <a class="font-medium underline" href={link(card, card.period)}>{t('cabook.open')}</a>
            {#if card.yesterday}<a class="underline" href={link(card, card.yesterday)}>{t('cabook.fillYesterday')}</a>{/if}
          </p>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="h-24 animate-pulse rounded-lg bg-[var(--ca-border)]" aria-busy="true"></div>
  {/if}
  <div class="mt-4"><CalmButtons /></div>
</PageContainer>
