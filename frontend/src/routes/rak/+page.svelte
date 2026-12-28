<script lang="ts">
  import { goto } from '$app/navigation';
  import { PageContainer, PageHeader } from '@cecepazhar/caui';
  import { t } from '$lib/i18n/index.svelte';
  import { readShelf, write } from '$lib/cabook/api';
  import { errorText } from '$lib/cabook/autosave';
  import { tx } from '$lib/cabook/text';
  import type { Shelf, ShelfEdition } from '$lib/cabook/types';
  import LicensePanel from '$lib/cabook/LicensePanel.svelte';

  let shelf = $state<Shelf | null>(null);
  let failure = $state('');
  let creating = $state('');
  let title = $state('');

  async function load() {
    failure = '';
    try {
      shelf = await readShelf();
    } catch (e) {
      failure = errorText(e);
    }
  }
  void load();

  const statusLabel = (e: ShelfEdition) =>
    e.free ? t('cabook.free')
    : e.status === 'licensed' ? t('cabook.owned')
    : e.books.length ? t('cabook.readOnly')
    : t('cabook.preview');

  async function create(event: SubmitEvent, edition: ShelfEdition) {
    event.preventDefault();
    try {
      const { id } = await write({ op: 'create_book', edition: edition.key, title });
      await goto(`/buku?book=${id}`);
    } catch (e) {
      failure = errorText(e);
    }
  }

  const button = 'rounded-md border border-[var(--ca-border)] px-3 py-1 text-sm';
</script>

<PageContainer surface="none">
  <PageHeader title={t('nav.rak')} />
  {#if failure}<p role="alert" class="rounded-md border border-[var(--ca-danger)] p-2 text-sm">{failure} <button class="underline" onclick={load}>{t('cabook.retry')}</button></p>{/if}
  {#if shelf}
    <ul class="m-0 grid list-none gap-3 p-0 md:grid-cols-2">
      {#each shelf.editions as edition (edition.key)}
        <li class="flex flex-col gap-2 rounded-lg border border-[var(--ca-border)] bg-[var(--ca-surface)] p-4" data-edition={edition.key}>
          <div class="h-1.5 rounded-full" style="background: var(--color-{edition.accent}-500)"></div>
          <div class="flex items-start justify-between gap-2">
            <div>
              <h2 class="m-0 text-lg font-semibold">{tx(edition.title)}</h2>
              <p class="m-0 text-sm text-[var(--ca-text-muted)]">{tx(edition.subtitle)}</p>
            </div>
            <span class="rounded-full border border-[var(--ca-border)] px-2 text-xs">{statusLabel(edition)}</span>
          </div>
          {#if edition.status === 'expired'}<p class="m-0 text-sm">{t('cabook.expiredNotice')}</p>{/if}
          {#if edition.status === 'needs_online'}<p class="m-0 text-sm">{t('cabook.needsOnlineNotice')}</p>{/if}
          {#each edition.books as book (book.id)}
            <a class="underline" href="/buku?book={book.id}">{book.title}</a>
          {/each}
          <div class="mt-auto flex flex-wrap gap-2">
            {#if edition.status === 'licensed'}
              {#if creating === edition.key}
                <form class="flex flex-wrap gap-2" onsubmit={(e) => create(e, edition)}>
                  <!-- svelte-ignore a11y_autofocus -->
                  <input autofocus class="{button} bg-transparent" bind:value={title} maxlength="120" required aria-label={t('cabook.bookTitle')} />
                  <button type="submit" class={button}>{t('cabook.newBook')}</button>
                  <button type="button" class={button} onclick={() => (creating = '')}>{t('cabook.cancel')}</button>
                </form>
              {:else}
                <button type="button" class={button} onclick={() => { creating = edition.key; title = tx(edition.title); }}>{t('cabook.newBook')}</button>
              {/if}
            {/if}
            <a class={button} href="/buku?demo={edition.key}">{t('cabook.viewSample')}</a>
          </div>
        </li>
      {/each}
    </ul>
    {#each shelf.missing as book (book.id)}
      <p class="text-sm">{book.title}: {t('cabook.missingEdition')}</p>
    {/each}
    {#each shelf.refused as reason (reason)}
      <p class="text-sm" role="alert">{t('cabook.refusedPack')}: {reason}</p>
    {/each}
    <LicensePanel changed={load} />
  {/if}
</PageContainer>
