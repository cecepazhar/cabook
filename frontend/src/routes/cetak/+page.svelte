<script lang="ts">
  import { page } from '$app/state';
  import { tick } from 'svelte';
  import { t } from '$lib/i18n/index.svelte';
  import { readDemo, readPage, readShelf } from '$lib/cabook/api';
  import { errorText } from '$lib/cabook/autosave';
  import { tx } from '$lib/cabook/text';
  import PrintPage from '$lib/cabook/PrintPage.svelte';
  import type { PageQuery, PageView, Shelf } from '$lib/cabook/types';
  import { invoke_cabookExport, invoke_cabookPrintPdf } from '$lib/api/generated_bindings';
  import { save } from '@tauri-apps/plugin-dialog';

  const params = $derived(page.url.searchParams);
  const book = $derived(params.get('book') ?? '');
  const demo = $derived(params.get('demo') ?? '');

  let paper = $state('A4');
  let landscape = $state<boolean | null>(null);
  let blank = $state(false);
  let scope = $state<'page' | 'section' | 'periods'>('page');
  let count = $state(30);
  let views = $state<PageView[]>([]);
  let shelf = $state<Shelf | null>(null);
  let ready = $state(false);
  let status = $state('');
  let ticket = 0;

  readShelf().then((s) => (shelf = s), (e) => (status = errorText(e)));

  const edition = $derived(
    shelf?.editions.find((e) => (demo ? e.key === demo : e.books.some((b) => b.id === book))) ?? null
  );
  const orientation = $derived(landscape ?? views[0]?.print.orientation === 'landscape');
  const read = (query: PageQuery) => (demo ? readDemo(demo, query) : readPage(book, query));

  async function load() {
    const mine = ++ticket;
    ready = false;
    status = '';
    const base: PageQuery = {
      page: params.get('page') ?? '',
      period: params.get('period'),
      person: params.get('person')
    };
    try {
      const first = await read(base);
      let next = [first];
      if (scope === 'section' && edition) {
        const section = edition.sections.find((s) => s.pages.some((p) => p.key === base.page));
        next = [];
        for (const p of section?.pages ?? []) {
          // Each page has its own period kind: take the one that holds this date.
          const date = first.period.from;
          next.push(await read({ page: p.key, date, person: base.person, period: p.key === base.page ? base.period : null }));
        }
      } else if (scope === 'periods') {
        let last = first;
        while (last.next && next.length < count) {
          last = await read({ ...base, period: last.next });
          next.push(last);
        }
      }
      if (mine !== ticket) return;
      views = next;
      await tick();
      await document.fonts.ready;
      ready = true;
    } catch (e) {
      if (mine === ticket) status = errorText(e);
    }
  }

  $effect(() => {
    void [book, demo, scope, count, edition];
    void load();
  });

  // The paper choice only exists in CSS. A constructed sheet, because the app's CSP refuses
  // style elements added at run time.
  $effect(() => {
    const sheet = new CSSStyleSheet();
    const size = { A4: '210mm 297mm', A5: '148mm 210mm', B5: '176mm 250mm' }[paper] ?? 'A4';
    const [w, h] = size.split(' ');
    const esc = (s: string) => s.replace(/["\\]/g, ' ');
    sheet.replaceSync(`@page { size: ${orientation ? `${h} ${w}` : size}; margin: 12mm 10mm 14mm; background: #fff;
      @top-left { content: "${esc(edition ? tx(edition.title) : '')}"; font-size: 8pt; }
      @bottom-center { content: counter(page) " / " counter(pages); font-size: 8pt; } }`);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    return () => {
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== sheet);
    };
  });

  async function toPdf() {
    status = '';
    try {
      const path = await save({ defaultPath: `${views[0]?.page ?? 'cabook'}.pdf`, filters: [{ name: 'PDF', extensions: ['pdf'] }] });
      if (!path) return;
      await invoke_cabookPrintPdf(path, paper, orientation);
      status = t('cabook.pdfSaved', { path });
    } catch (e) {
      status = errorText(e);
    }
  }

  // Export reads the stored table, so it is offered for real books only.
  const tables = $derived(book ? (views[0]?.blocks.filter((b) => b.type === 'table') ?? []) : []);

  async function toFile(block: string, title: string, format: 'csv' | 'xlsx') {
    status = '';
    try {
      const path = await save({ defaultPath: `${title || block}.${format}`, filters: [{ name: format.toUpperCase(), extensions: [format] }] });
      if (!path) return;
      const query = { page: params.get('page') ?? '', period: params.get('period'), person: params.get('person') };
      await invoke_cabookExport({ book, query, block, path, format, lang: document.documentElement.lang || 'id' });
      status = t('cabook.exported', { path });
    } catch (e) {
      status = errorText(e);
    }
  }

  const control = 'rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 text-sm';
</script>

<div class="toolbar flex flex-wrap items-center gap-2 p-3">
  <button type="button" class={control} onclick={() => history.back()}>← {t('cabook.back')}</button>
  <select class={control} bind:value={paper} aria-label={t('cabook.paper')}>
    <option>A4</option><option>A5</option><option>B5</option>
  </select>
  <select class={control} value={orientation ? 'l' : 'p'} onchange={(e) => (landscape = e.currentTarget.value === 'l')} aria-label={t('cabook.orientation')}>
    <option value="p">{t('cabook.portrait')}</option><option value="l">{t('cabook.landscape')}</option>
  </select>
  <select class={control} bind:value={scope} aria-label={t('cabook.scope')}>
    <option value="page">{t('cabook.scopePage')}</option>
    <option value="section">{t('cabook.scopeSection')}</option>
    {#if views[0] && views[0].kind !== 'book'}<option value="periods">{t('cabook.scopePeriods')}</option>{/if}
  </select>
  {#if scope === 'periods'}
    <input type="number" class="{control} w-20" min="1" max="62" bind:value={count} aria-label={t('cabook.howMany')} />
  {/if}
  <label class="flex items-center gap-1 text-sm"><input type="checkbox" bind:checked={blank} /> {t('cabook.blank')}</label>
  <button type="button" class={control} disabled={!ready} onclick={toPdf}>{t('cabook.savePdf')}</button>
  <button type="button" class={control} disabled={!ready} onclick={() => window.print()}>{t('cabook.print')}</button>
  {#each tables as block (block.ref)}
    {#each ['csv', 'xlsx'] as const as format (format)}
      <button type="button" class={control} disabled={!ready} onclick={() => toFile(block.ref, tx(block.title), format)}>
        {format.toUpperCase()}{block.title ? ` · ${tx(block.title)}` : ''}
      </button>
    {/each}
  {/each}
  <span class="text-sm" role="status">{status}</span>
</div>

<div class="sheet" data-ready={ready}>
  {#if demo || views[0]?.demo}<div class="watermark" aria-hidden="true">{t('cabook.watermark')}</div>{/if}
  {#each views as view, i (i)}
    <div class="sheet-page"><PrintPage {view} {blank} /></div>
  {/each}
</div>

<style>
  .sheet { background: #fff; color: #000; margin: 0 auto; max-width: 280mm; padding: 8mm; font-size: 10pt; position: relative; }
  .sheet-page + .sheet-page { break-before: page; margin-top: 8mm; }
  .watermark { position: fixed; inset: 40% 0 auto; text-align: center; font-size: 72pt; color: rgb(0 0 0 / 10%); transform: rotate(-30deg); pointer-events: none; z-index: 10; }
  @media print {
    /* The dark theme would paint the page margins dark and hide the header and page numbers. */
    :global(html) { color-scheme: light !important; }
    /* Print the sheet alone: drop the app shell around it and let it flow over any number of pages. */
    :global(body *:not(:has(.sheet), .sheet, .sheet *)) { display: none !important; }
    :global(html), :global(body), :global(body *:has(.sheet)) {
      display: block !important; position: static !important; inset: auto !important;
      width: auto !important; height: auto !important; min-height: 0 !important; max-width: none !important;
      margin: 0 !important; padding: 0 !important; border: 0 !important; overflow: visible !important;
      transform: none !important; contain: none !important; background: #fff !important; box-shadow: none !important;
    }
    .toolbar { display: none !important; }
    .sheet { max-width: none; padding: 0; }
    .sheet-page + .sheet-page { margin-top: 0; }
  }
</style>
