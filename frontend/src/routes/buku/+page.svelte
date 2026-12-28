<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { PageContainer } from '@cecepazhar/caui';
  import { t } from '$lib/i18n/index.svelte';
  import BookPage from '$lib/cabook/BookPage.svelte';
  import { readDemo, readPage, readShelf } from '$lib/cabook/api';
  import { errorText } from '$lib/cabook/autosave';
  import { tx } from '$lib/cabook/text';
  import type { PageQuery, Shelf } from '$lib/cabook/types';

  let shelf = $state<Shelf | null>(null);
  let failure = $state('');
  readShelf().then((s) => (shelf = s), (e) => (failure = errorText(e)));

  const params = $derived(page.url.searchParams);
  const book = $derived(params.get('book') ?? '');
  const demo = $derived(params.get('demo') ?? '');
  const edition = $derived(
    shelf?.editions.find((e) => (demo ? e.key === demo : e.books.some((b) => b.id === book))) ?? null
  );
  const pageKey = $derived(params.get('page') ?? edition?.sections[0]?.pages[0]?.key ?? '');
  const query = $derived<PageQuery>({
    page: pageKey,
    period: params.get('period'),
    date: params.get('date'),
    person: params.get('person')
  });

  function href(change: Record<string, string | null | undefined>): string {
    const next = new URLSearchParams(params);
    for (const [k, v] of Object.entries(change)) {
      if (v) next.set(k, v);
      else next.delete(k);
    }
    return `/buku?${next}`;
  }

  const go = (change: Partial<PageQuery>) => {
    const next: Record<string, string | null | undefined> = { ...(change as Record<string, string | null>) };
    if ('period' in change) next.date = change.date ?? null;
    void goto(href(next), { keepFocus: true, noScroll: true });
  };
</script>

<PageContainer surface="none">
  {#if failure}
    <p role="alert">{failure}</p>
  {:else if shelf && !edition}
    <p>{t('cabook.bookNotFound')} <a class="underline" href="/rak">{t('nav.rak')}</a></p>
  {:else if edition}
    <div class="flex flex-col gap-4 lg:flex-row">
      <nav class="shrink-0 text-sm lg:w-52 print:hidden" aria-label={t('cabook.chapters')}>
        {#each edition.sections as section (section.key)}
          <h2 class="mb-1 mt-3 text-xs font-semibold uppercase text-[var(--ca-text-muted)]">{tx(section.title)}</h2>
          <ul class="m-0 list-none p-0">
            {#each section.pages as p (p.key)}
              <li>
                <a
                  class="block rounded px-2 py-1 {p.key === pageKey ? 'bg-[var(--ca-brand)] text-[var(--ca-brand-contrast)]' : 'hover:bg-[var(--ca-border)]'}"
                  aria-current={p.key === pageKey ? 'page' : undefined}
                  href={href({ page: p.key, period: null, date: null, person: null })}>{tx(p.title)}</a>
              </li>
            {/each}
          </ul>
        {/each}
      </nav>
      <div class="min-w-0 flex-1">
        {#if demo}
          <BookPage book="" {query} {go} load={(q) => readDemo(demo, q)} />
        {:else}
          {#key book}
            <BookPage {book} {query} {go} load={(q) => readPage(book, q)} />
          {/key}
        {/if}
      </div>
    </div>
  {/if}
</PageContainer>
