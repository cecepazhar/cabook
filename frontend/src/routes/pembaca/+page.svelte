<script lang="ts">
  import { page } from '$app/state';
  import { goto } from '$app/navigation';
  import { invoke_cabookLibrary } from '$lib/api/generated_bindings';
  import { open } from '@tauri-apps/plugin-dialog';
  import { EmptyState, PageContainer, PageHeader } from '@cecepazhar/caui';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from '$lib/cabook/autosave';
  import PdfReader from '$lib/cabook/PdfReader.svelte';
  import CalmButtons from '$lib/cabook/CalmButtons.svelte';
  import type { LibraryDocument } from '$lib/cabook/types';

  let documents = $state<LibraryDocument[] | null>(null);
  let problem = $state('');
  let removing = $state('');
  const id = $derived(page.url.searchParams.get('doc') ?? '');
  const current = $derived(documents?.find((d) => d.id === id) ?? null);

  const library = <T,>(request: Record<string, unknown>): Promise<T> => invoke_cabookLibrary(request);
  const load = () =>
    library<LibraryDocument[]>({ op: 'list' }).then((d) => (documents = d), (e) => (problem = errorText(e)));

  $effect(() => {
    void id;
    void load();
  });

  async function add() {
    const picked = await open({ multiple: true, filters: [{ name: 'PDF', extensions: ['pdf'] }] });
    problem = '';
    for (const path of picked ?? []) {
      await library({ op: 'import', path }).catch((e) => (problem = `${path}: ${errorText(e)}`));
    }
    await load();
  }
  async function remove(document: string) {
    removing = '';
    await library({ op: 'remove', id: document }).catch((e) => (problem = errorText(e)));
    await load();
  }
</script>

{#if current}
  {#key current.id}
    <PdfReader doc={current} onClose={() => goto('/pembaca')} />
  {/key}
{:else}
  <PageContainer surface="none">
    <PageHeader title={t('nav.pembaca')} />
    <div class="mb-4 flex flex-wrap items-center gap-3">
      <button type="button" class="act" onclick={add}>{t('cabook.reader.importPdf')}</button>
      <CalmButtons />
    </div>
    {#if problem}<p role="alert">{problem}</p>{/if}
    {#if documents && !documents.length}
      <EmptyState title={t('cabook.reader.empty')} />
    {/if}
    <ul class="flex flex-col gap-2" aria-label={t('cabook.reader.library')}>
      {#each documents ?? [] as d (d.id)}
        <li class="flex flex-wrap items-center gap-3">
          <a class="font-medium underline" href={`/pembaca?doc=${d.id}`}>{d.title}</a>
          <span class="text-sm opacity-70">{t('cabook.reader.page')} {d.lastPage}{d.pages ? ` / ${d.pages}` : ''}</span>
          {#if removing === d.id}
            <span class="text-sm">{t('cabook.reader.removeAsk')}</span>
            <button type="button" class="act" onclick={() => remove(d.id)}>{t('cabook.reader.remove')}</button>
          {:else}
            <button type="button" class="act" onclick={() => (removing = d.id)}>{t('cabook.reader.remove')}</button>
          {/if}
        </li>
      {/each}
    </ul>
  </PageContainer>
{/if}

<style>
  .act {
    border: 1px solid color-mix(in srgb, currentColor 25%, transparent);
    border-radius: 6px;
    padding: 4px 12px;
  }
</style>
