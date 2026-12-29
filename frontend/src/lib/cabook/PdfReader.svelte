<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { invoke_cabookLibrary } from '$lib/api/generated_bindings';
  import { save } from '@tauri-apps/plugin-dialog';
  import type { PDFDocumentProxy, PageViewport, RenderTask } from 'pdfjs-dist';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from './autosave';
  import { guardWindowClose, queue } from './saving.svelte';
  import { openPdf, pdfjs } from './pdf';
  import CalmButtons from './CalmButtons.svelte';
  import type { LibraryDocument, ReaderNote } from './types';

  let { doc, onClose }: { doc: LibraryDocument; onClose: () => void } = $props();

  const COLORS = ['yellow', 'green', 'blue', 'pink', 'purple'] as const;
  const library = <T,>(request: Record<string, unknown>): Promise<T> => invoke_cabookLibrary(request);

  const start = untrack(() => doc);
  const saved = (start.view ?? {}) as { zoom?: number; rotation?: number; spread?: boolean };

  let pdf: PDFDocumentProxy | null = null;
  let pages = $state(0);
  let pageNo = $state(start.lastPage);
  let zoom = $state<number | null>(saved.zoom ?? null); // null: fit the width
  let rotation = $state(saved.rotation ?? 0);
  let spread = $state(saved.spread ?? false);
  let panel = $state<'' | 'outline' | 'notes' | 'search'>('');
  let notes = $state<ReaderNote[]>([]);
  let outline = $state<{ title: string; depth: number; page: number }[]>([]);
  let query = $state('');
  let hits = $state<{ page: number; snippet: string }[]>([]);
  let searching = $state(false);
  let scanned = $state(false);
  let searched = $state(false);
  let noteText = $state('');
  let status = $state('');
  let problem = $state('');
  let askPassword = $state<'' | 'need' | 'wrong'>('');
  let password = $state('');
  let givePassword: ((value: string) => void) | null = null;
  let shown = $state('');
  let host: HTMLDivElement;
  let scroller: HTMLDivElement;

  const boxes = new Map<HTMLElement, { page: number; viewport: PageViewport }>();
  let task: RenderTask | null = null;
  let ticket = 0;
  let searchTicket = 0;
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let loading: ReturnType<typeof openPdf> | null = null;
  const texts = new Map<number, string>();

  const fail = (e: unknown) => (problem = errorText(e));
  // Typed text goes first, so a reload cannot bring back the older one.
  const reload = async () => {
    await queue.flush();
    await library<ReaderNote[]>({ op: 'notes', id: start.id }).then((n) => (notes = n), fail);
  };

  onDestroy(() => void queue.flush());
  void guardWindowClose(() => t('cabook.closeAnyway'));

  onMount(async () => {
    void reload();
    try {
      loading = openPdf(start.id, start.size, fail);
      loading.onPassword = (update: (value: string) => void, reason: number) => {
        givePassword = update;
        askPassword = reason === pdfjs.PasswordResponses.INCORRECT_PASSWORD ? 'wrong' : 'need';
      };
      pdf = await loading.promise;
      askPassword = '';
      pages = pdf.numPages;
      pageNo = Math.min(Math.max(pageNo, 1), pages);
      await render();
      void readOutline();
    } catch (e) {
      // A destroyed loading task means the reader was closed, not that the file is bad.
      if (!loading?.destroyed) problem = `${t('cabook.reader.broken')} (${errorText(e)})`;
    }
  });

  onDestroy(() => {
    ticket += 1;
    searchTicket += 1;
    flush();
    task?.cancel();
    void loading?.destroy();
  });

  const visible = () => (spread ? [pageNo, pageNo + 1].filter((n) => n <= pages) : [pageNo]);

  async function render() {
    if (!pdf) return;
    const mine = ++ticket;
    task?.cancel();
    shown = '';
    const nodes: HTMLElement[] = [];
    const next = new Map<HTMLElement, { page: number; viewport: PageViewport }>();
    const numbers = visible();
    const width = Math.max(scroller.clientWidth - 32, 200) / numbers.length;
    for (const number of numbers) {
      const page = await pdf.getPage(number);
      if (mine !== ticket) return;
      const turn = (page.rotate + rotation) % 360;
      const scale = zoom ?? (width - 12) / page.getViewport({ scale: 1, rotation: turn }).width;
      const viewport = page.getViewport({ scale, rotation: turn });
      const box = document.createElement('div');
      box.className = 'pdf-page';
      box.dataset.page = String(number);
      box.style.width = `${viewport.width}px`;
      box.style.height = `${viewport.height}px`;
      box.style.setProperty('--total-scale-factor', String(scale));
      const canvas = document.createElement('canvas');
      const ratio = window.devicePixelRatio || 1;
      canvas.width = Math.floor(viewport.width * ratio);
      canvas.height = Math.floor(viewport.height * ratio);
      const marks = document.createElement('div');
      marks.className = 'pdf-marks';
      const layer = document.createElement('div');
      layer.className = 'textLayer';
      box.append(canvas, marks, layer);
      task = page.render({ canvas, viewport, transform: [ratio, 0, 0, ratio, 0, 0] });
      try {
        await task.promise;
        await new pdfjs.TextLayer({ textContentSource: page.streamTextContent(), container: layer, viewport }).render();
      } catch (e) {
        if (mine !== ticket) return;
        fail(e);
      }
      if (mine !== ticket) return;
      nodes.push(box);
      next.set(box, { page: number, viewport });
    }
    // Free the old bitmaps at once instead of waiting for the collector.
    for (const canvas of host.querySelectorAll('canvas')) canvas.width = canvas.height = 0;
    host.replaceChildren(...nodes);
    boxes.clear();
    for (const [box, value] of next) boxes.set(box, value);
    drawMarks();
    shown = numbers.join(',');
  }

  function drawMarks() {
    for (const [box, { page, viewport }] of boxes) {
      const marks = box.querySelector('.pdf-marks')!;
      marks.replaceChildren();
      for (const note of notes.filter((n) => n.page === page && n.kind === 'highlight')) {
        for (const rect of note.anchor ?? []) {
          const [a, b] = viewport.convertToViewportPoint(rect[0], rect[1]) as number[];
          const [c, d] = viewport.convertToViewportPoint(rect[2], rect[3]) as number[];
          const mark = document.createElement('div');
          mark.className = `pdf-mark ${note.color}`;
          mark.dataset.note = note.id;
          Object.assign(mark.style, {
            left: `${Math.min(a, c)}px`,
            top: `${Math.min(b, d)}px`,
            width: `${Math.abs(c - a)}px`,
            height: `${Math.abs(d - b)}px`
          });
          marks.append(mark);
        }
      }
    }
  }
  $effect(() => {
    void notes.length;
    void notes.map((n) => n.color).join();
    untrack(drawMarks);
  });

  function flush() {
    if (saveTimer === undefined || !pages) return;
    clearTimeout(saveTimer);
    saveTimer = undefined;
    const view = { zoom, rotation, spread };
    void library({ op: 'state', id: start.id, page: pageNo, pages, view }).catch(fail);
  }
  function remember() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(flush, 500);
  }

  async function show(change: () => void) {
    change();
    remember();
    await render();
  }
  const go = (to: number) => {
    const target = Math.min(Math.max(Math.trunc(to) || 1, 1), pages);
    if (target !== pageNo) void show(() => (pageNo = target));
    scroller.scrollTop = 0;
  };
  const currentScale = () => [...boxes.values()][0]?.viewport.scale ?? 1;
  const setZoom = (factor: number) => show(() => (zoom = Math.min(Math.max(currentScale() * factor, 0.25), 6)));

  async function highlight(color: string) {
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed || !host.contains(selection.anchorNode)) {
      status = t('cabook.reader.selectFirst');
      return;
    }
    const quote = selection.toString().trim();
    const found = new Map<number, number[][]>();
    for (let i = 0; i < selection.rangeCount; i += 1) {
      for (const rect of selection.getRangeAt(i).getClientRects()) {
        if (rect.width < 1 || rect.height < 1) continue;
        const x = rect.left + rect.width / 2;
        const y = rect.top + rect.height / 2;
        for (const [box, { page, viewport }] of boxes) {
          const area = box.getBoundingClientRect();
          if (x < area.left || x > area.right || y < area.top || y > area.bottom) continue;
          const anchor = [
            ...viewport.convertToPdfPoint(rect.left - area.left, rect.top - area.top),
            ...viewport.convertToPdfPoint(rect.right - area.left, rect.bottom - area.top)
          ].map((v) => Math.round((v as number) * 100) / 100);
          const list = found.get(page) ?? [];
          if (!list.some((r) => r.join() === anchor.join())) list.push(anchor);
          found.set(page, list);
        }
      }
    }
    for (const [page, anchor] of found) {
      await library({ op: 'add_note', id: start.id, note: { kind: 'highlight', page, color, quote, anchor } }).catch(fail);
    }
    selection.removeAllRanges();
    status = '';
    await reload();
  }

  const marked = $derived(notes.find((n) => n.kind === 'bookmark' && n.page === pageNo));
  async function toggleBookmark() {
    if (marked) await library({ op: 'delete_note', note: marked.id }).catch(fail);
    else await library({ op: 'add_note', id: start.id, note: { kind: 'bookmark', page: pageNo } }).catch(fail);
    await reload();
  }
  async function addNote() {
    if (!noteText.trim()) return;
    try {
      await library({ op: 'add_note', id: start.id, note: { kind: 'note', page: pageNo, body: noteText.trim() } });
      noteText = '';
      await reload();
    } catch (e) {
      fail(e);
    }
  }
  function editNote(note: ReaderNote, body: string) {
    note.body = body;
    queue.set(`note|${note.id}`, body, (v) =>
      library({ op: 'update_note', note: note.id, body: v as string }).catch((e) => {
        fail(e);
        throw e;
      })
    );
  }
  const deleteNote = async (note: ReaderNote) => {
    await queue.flush();
    await library({ op: 'delete_note', note: note.id }).then(reload, fail);
  };

  async function exportNotes() {
    const path = await save({ defaultPath: `${start.title}.md`, filters: [{ name: 'Markdown', extensions: ['md'] }] });
    if (!path) return;
    await library({ op: 'export_notes', id: start.id, path }).then(() => (status = t('cabook.reader.exported')), fail);
  }

  async function readOutline() {
    if (!pdf) return;
    type Node = { title: string; dest: string | unknown[] | null; items: Node[] };
    const out: typeof outline = [];
    const walk = async (nodes: Node[], depth: number) => {
      for (const node of nodes) {
        if (out.length >= 500) return;
        const dest = typeof node.dest === 'string' ? await pdf!.getDestination(node.dest) : node.dest;
        if (dest?.[0]) {
          const page = typeof dest[0] === 'number' ? dest[0] : await pdf!.getPageIndex(dest[0] as never).catch(() => -1);
          if (page >= 0) out.push({ title: node.title, depth, page: page + 1 });
        }
        if (depth < 3) await walk(node.items ?? [], depth + 1);
      }
    };
    await walk(((await pdf.getOutline()) ?? []) as Node[], 0).catch(fail);
    outline = out;
  }

  async function search() {
    const mine = ++searchTicket;
    const needle = query.trim().toLowerCase();
    hits = [];
    searched = false;
    if (!pdf || needle.length < 2) return;
    searching = true;
    let letters = 0;
    for (let n = 1; n <= pages && hits.length < 100; n += 1) {
      let text = texts.get(n);
      if (text === undefined) {
        const page = await pdf.getPage(n);
        const content = await page.getTextContent();
        text = content.items.map((i) => ('str' in i ? i.str : '')).join(' ').replace(/\s+/g, ' ');
        texts.set(n, text);
        if (!visible().includes(n)) page.cleanup();
      }
      if (mine !== searchTicket) return;
      letters += text.trim().length;
      const at = text.toLowerCase().indexOf(needle);
      if (at >= 0) hits.push({ page: n, snippet: text.slice(Math.max(0, at - 30), at + needle.length + 30) });
    }
    scanned = letters === 0;
    searched = true;
    searching = false;
  }

  function keys(event: KeyboardEvent) {
    if ((event.target as HTMLElement).closest('input, textarea')) return;
    const step = spread ? 2 : 1;
    if (event.key === 'ArrowRight' || event.key === 'PageDown') go(pageNo + step);
    else if (event.key === 'ArrowLeft' || event.key === 'PageUp') go(pageNo - step);
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onkeydown={keys} />

<div class="reader" data-shown={shown} data-pages={pages}>
  <div class="bar">
    <button type="button" onclick={onClose}>← {t('cabook.reader.back')}</button>
    <strong class="title">{start.title}</strong>
    <button type="button" aria-label={t('cabook.reader.previous')} onclick={() => go(pageNo - (spread ? 2 : 1))} disabled={pageNo <= 1}>‹</button>
    <label>
      {t('cabook.reader.page')}
      <input class="number" type="number" min="1" max={pages} value={pageNo} onchange={(e) => go(e.currentTarget.valueAsNumber)} />
      / {pages}
    </label>
    <button type="button" aria-label={t('cabook.reader.next')} onclick={() => go(pageNo + (spread ? 2 : 1))} disabled={pageNo >= pages}>›</button>
    <button type="button" aria-label={t('cabook.reader.zoomOut')} onclick={() => setZoom(0.8)}>−</button>
    <button type="button" aria-label={t('cabook.reader.zoomIn')} onclick={() => setZoom(1.25)}>+</button>
    <button type="button" aria-pressed={zoom === null} onclick={() => show(() => (zoom = null))}>{t('cabook.reader.fit')}</button>
    <button type="button" onclick={() => show(() => (rotation = (rotation + 90) % 360))}>{t('cabook.reader.rotate')}</button>
    <button type="button" aria-pressed={spread} onclick={() => show(() => (spread = !spread))}>{t('cabook.reader.spread')}</button>
    <button type="button" aria-pressed={!!marked} onclick={toggleBookmark}>{t('cabook.reader.bookmark')}</button>
    {#each COLORS as color (color)}
      <button type="button" class="swatch {color}" aria-label={`${t('cabook.reader.highlight')}: ${t(`cabook.reader.${color}`)}`} title={t(`cabook.reader.${color}`)} onmousedown={(e) => e.preventDefault()} onclick={() => highlight(color)}></button>
    {/each}
    {#each ['outline', 'search', 'notes'] as const as name (name)}
      <button type="button" aria-pressed={panel === name} onclick={() => ((panel = panel === name ? '' : name), requestAnimationFrame(() => zoom === null && render()))}>{t(`cabook.reader.${name}`)}</button>
    {/each}
    <CalmButtons />
  </div>
  {#if problem}<p class="message" role="alert">{problem}</p>{/if}
  {#if status}<p class="message" role="status">{status}</p>{/if}
  {#if askPassword}
    <form class="message" onsubmit={(e) => (e.preventDefault(), givePassword?.(password), (password = ''))}>
      <span>{t(askPassword === 'wrong' ? 'cabook.reader.wrongPassword' : 'cabook.reader.password')}</span>
      <input type="password" bind:value={password} />
      <button type="submit">{t('cabook.reader.open')}</button>
    </form>
  {:else if !pages && !problem}
    <p class="message">{t('cabook.reader.loading')}</p>
  {/if}

  <div class="body">
    {#if panel}
      <aside>
        {#if panel === 'outline'}
          {#each outline as item, i (i)}
            <button type="button" class="row" style:padding-left={`${item.depth * 12 + 4}px`} onclick={() => go(item.page)}>{item.title} · {item.page}</button>
          {:else}<p>{t('cabook.reader.noOutline')}</p>{/each}
        {:else if panel === 'search'}
          <form onsubmit={(e) => (e.preventDefault(), void search())}>
            <input class="wide" type="search" placeholder={t('cabook.reader.searchHint')} bind:value={query} />
          </form>
          {#if searching}<p>{t('cabook.reader.searching')}</p>{/if}
          {#each hits as hit (hit.page)}
            <button type="button" class="row" onclick={() => go(hit.page)}>{t('cabook.reader.page')} {hit.page}: …{hit.snippet}…</button>
          {/each}
          {#if searched && !hits.length}<p>{t(scanned ? 'cabook.reader.scanned' : 'cabook.reader.noResult')}</p>{/if}
        {:else}
          <textarea class="wide" rows="3" bind:value={noteText} aria-label={t('cabook.reader.addNote')} placeholder={t('cabook.reader.addNote')}></textarea>
          <button type="button" onclick={addNote}>{t('cabook.reader.addNote')}</button>
          <button type="button" onclick={exportNotes} disabled={!notes.length}>{t('cabook.reader.exportNotes')}</button>
          {#each notes as note (note.id)}
            <div class="note">
              <button type="button" class="row" onclick={() => go(note.page)}>{t(`cabook.reader.${note.kind}`)} · {t('cabook.reader.page')} {note.page}</button>
              {#if note.quote}<q class={note.color}>{note.quote}</q>{/if}
              <textarea class="wide" rows="2" value={note.body} aria-label={t('cabook.reader.note')} oninput={(e) => editNote(note, e.currentTarget.value)}></textarea>
              <button type="button" onclick={() => deleteNote(note)}>{t('cabook.reader.delete')}</button>
            </div>
          {:else}<p>{t('cabook.reader.noNotes')}</p>{/each}
        {/if}
      </aside>
    {/if}
    <div class="scroller" bind:this={scroller}>
      <div class="sheets" bind:this={host}></div>
    </div>
  </div>
</div>

<style>
  .reader { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 8px 12px; font-size: 13px; }
  .title { max-width: 18rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button, input, textarea { border: 1px solid color-mix(in srgb, currentColor 25%, transparent); border-radius: 6px; padding: 2px 8px; background: transparent; }
  button[aria-pressed='true'] { background: color-mix(in srgb, currentColor 18%, transparent); }
  button:disabled { opacity: 0.4; }
  .number { width: 5rem; }
  .wide { width: 100%; }
  .swatch { width: 20px; height: 20px; padding: 0; }
  .yellow { background: #facc15; } .green { background: #4ade80; } .blue { background: #60a5fa; }
  .pink { background: #f472b6; } .purple { background: #c084fc; }
  q { display: block; color: #111; border-radius: 4px; padding: 2px 4px; }
  .message { padding: 4px 12px; }
  .body { display: flex; flex: 1; min-height: 0; }
  aside { width: 17rem; flex-shrink: 0; overflow: auto; padding: 8px; font-size: 13px; }
  .row { display: block; width: 100%; text-align: left; border: 0; }
  .note { margin-top: 10px; }
  .scroller { flex: 1; overflow: auto; min-width: 0; scrollbar-gutter: stable; }
  .sheets { display: flex; justify-content: safe center; align-items: flex-start; gap: 12px; padding: 16px; width: max-content; min-width: 100%; }

  /* The page nodes are built in script, so their rules are global. */
  /* PDF.js sizes its text layer with the two rounding steps. */
  :global(.pdf-page) { position: relative; background: #fff; flex-shrink: 0; --scale-round-x: 1px; --scale-round-y: 1px; }
  :global(.pdf-page canvas) { display: block; width: 100%; height: 100%; }
  :global(.pdf-marks) { position: absolute; inset: 0; pointer-events: none; }
  :global(.pdf-mark) { position: absolute; opacity: 0.4; mix-blend-mode: multiply; }
  :global(.pdf-mark.yellow) { background: #facc15; }
  :global(.pdf-mark.green) { background: #4ade80; }
  :global(.pdf-mark.blue) { background: #60a5fa; }
  :global(.pdf-mark.pink) { background: #f472b6; }
  :global(.pdf-mark.purple) { background: #c084fc; }
  :global(.textLayer) {
    position: absolute; inset: 0; overflow: clip; line-height: 1; text-align: initial; transform-origin: 0 0;
    text-size-adjust: none; forced-color-adjust: none;
    --min-font-size: 1;
    --text-scale-factor: calc(var(--total-scale-factor) * var(--min-font-size));
    --min-font-size-inv: calc(1 / var(--min-font-size));
  }
  :global(.textLayer :is(span, br)) { color: transparent; position: absolute; white-space: pre; cursor: text; transform-origin: 0% 0%; user-select: text; }
  :global(.textLayer > :not(.markedContent)), :global(.textLayer .markedContent span:not(.markedContent)) {
    --font-height: 0; --scale-x: 1; --rotate: 0deg;
    font-size: calc(var(--text-scale-factor) * var(--font-height));
    transform: rotate(var(--rotate)) scaleX(var(--scale-x)) scale(var(--min-font-size-inv));
  }
  :global(.textLayer .markedContent) { display: contents; }
  :global(.textLayer ::selection) { background: rgb(0 0 255 / 0.25); color: transparent; }
  :global(.textLayer[data-main-rotation='90']) { transform: rotate(90deg) translateY(-100%); }
  :global(.textLayer[data-main-rotation='180']) { transform: rotate(180deg) translate(-100%, -100%); }
  :global(.textLayer[data-main-rotation='270']) { transform: rotate(270deg) translateX(-100%); }
</style>
