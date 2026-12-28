<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { readMonths, readShelf, write } from './api';
  import { errorText } from './autosave';
  import { formatDate, hijriMonth } from './text';

  type Months = Awaited<ReturnType<typeof readMonths>>['months'];

  const thisYear = Number(
    new Intl.DateTimeFormat('en-u-ca-islamic-umalqura', { year: 'numeric' })
      .formatToParts(new Date())
      .find((p) => p.type === 'year')?.value ?? 1448
  );

  let year = $state(thisYear);
  let months = $state<Months>([]);
  // Months are shared by every edition; the write gate still needs an owned one.
  let edition = $state('');
  let failure = $state('');
  let ticket = 0;

  async function load(wanted: number) {
    const mine = ++ticket;
    try {
      const [shelf, data] = await Promise.all([readShelf(), readMonths(wanted)]);
      if (mine !== ticket) return;
      edition = shelf.editions.find((e) => e.status === 'licensed')?.key ?? '';
      months = data.months;
      failure = '';
    } catch (e) {
      if (mine === ticket) failure = errorText(e);
    }
  }
  $effect(() => void load(year));

  async function set(month: number, start: string) {
    if (!start) return;
    failure = '';
    try {
      await write({ op: 'set_month_start', edition, year, month, start });
    } catch (e) {
      failure = errorText(e);
    }
    const kept = failure;
    await load(year);
    failure ||= kept;
  }

  const cell = 'border-b border-[var(--ca-border)] px-2 py-1 text-left';
  const control = 'rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 text-sm';
</script>

<section class="flex flex-col gap-3">
  <h2 class="m-0 text-lg font-semibold">{t('cabook.hijriTitle')}</h2>
  <p class="m-0 text-sm text-[var(--ca-text-muted)]">{t('cabook.hijriHelp')}</p>
  <div class="flex items-center gap-2">
    <button type="button" class={control} aria-label={t('cabook.previous')} onclick={() => year--}>◄</button>
    <span class="min-w-24 text-center font-medium" aria-live="polite">{year} H</span>
    <button type="button" class={control} aria-label={t('cabook.next')} onclick={() => year++}>►</button>
  </div>
  {#if failure}<p role="alert" class="m-0 rounded-md border border-[var(--ca-danger)] p-2 text-sm">{failure}</p>{/if}
  {#if !edition}<p class="m-0 text-sm">{t('cabook.readOnlyNotice')}</p>{/if}
  <table class="w-full border-collapse text-sm">
    <thead>
      <tr>
        <th class={cell}>{t('cabook.hijriMonth')}</th>
        <th class={cell}>{t('cabook.hijriStart')}</th>
        <th class={cell}>{t('cabook.hijriLength')}</th>
        <th class={cell}>{t('cabook.hijriState')}</th>
      </tr>
    </thead>
    <tbody>
      {#each months as m (m.month)}
        <tr>
          <th scope="row" class={cell}>{hijriMonth(m.month)}</th>
          <td class={cell}>
            <input type="date" class={control} value={m.start} disabled={!edition} aria-label="{t('cabook.hijriStart')} {hijriMonth(m.month)}" onchange={(e) => set(m.month, e.currentTarget.value)} />
          </td>
          <td class={cell}>{m.length}</td>
          <td class={cell}>
            {#if m.confirmed}
              {t('cabook.hijriConfirmed')}
            {:else}
              {t('cabook.hijriEstimate', { date: formatDate(m.estimated, { dateStyle: 'medium' }) })}
              {#if m.borderline}· {t('cabook.hijriBorderline')}{/if}
              <button type="button" class={control} disabled={!edition} onclick={() => set(m.month, m.start)}>{t('cabook.hijriConfirm')}</button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>
