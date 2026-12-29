<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from './autosave';
  import { hana } from './hana';
  import { guardWindowClose, queue } from './saving.svelte';

  let memories = $state<{ id: string; content: string }[]>([]);
  let provider = $state('off');
  let url = $state('');
  let model = $state('');
  let key = $state('');
  let hasKey = $state(false);
  let fresh = $state('');
  let status = $state('');
  let failure = $state('');

  async function load() {
    memories = await hana({ op: 'memories' });
    const s = await hana({ op: 'settings' });
    ({ provider, url, model } = s);
    hasKey = s.hasKey;
    key = '';
  }

  async function run(action: () => Promise<unknown>, done = t('cabook.hana.saved')) {
    failure = '';
    status = '';
    try {
      await action();
      await load();
      status = done;
    } catch (e) {
      failure = errorText(e);
    }
  }
  void run(async () => {}, '');

  function editMemory(memory: { id: string; content: string }, content: string) {
    if (!content.trim()) return;
    memory.content = content;
    queue.set(`memory|${memory.id}`, content, (v) =>
      hana({ op: 'update_memory', id: memory.id, content: v as string }).catch((e) => {
        failure = errorText(e);
        throw e;
      })
    );
  }
  void guardWindowClose(() => t('cabook.closeAnyway'));

  async function exportAll() {
    const path = await save({ defaultPath: 'yang-hana-ingat.md', filters: [{ name: 'Markdown', extensions: ['md'] }] });
    if (path) await run(() => hana({ op: 'export_memories', path }), t('cabook.hana.exported'));
  }

  const field = 'w-full rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1';
  const button = 'rounded-md border border-[var(--ca-border)] px-3 py-1 cursor-pointer';
</script>

<div class="space-y-6 text-sm">
  {#if failure}<p role="alert" class="rounded-md border border-[var(--ca-danger)] p-2">{failure}</p>{/if}
  <p role="status" class="m-0 min-h-5">{status}</p>

  <section>
    <h2 class="mt-0 text-base font-semibold">{t('cabook.hana.remembers')}</h2>
    <p class="text-[var(--ca-text-muted)]">{t('cabook.hana.remembersText')}</p>
    <ul class="m-0 list-none space-y-2 p-0">
      {#each memories as memory (memory.id)}
        <li class="flex gap-2">
          <input class={field} value={memory.content} maxlength="500" aria-label={t('cabook.hana.memory')} oninput={(e) => editMemory(memory, e.currentTarget.value)} />
          <button type="button" class={button} onclick={() => run(() => hana({ op: 'forget', id: memory.id }), t('cabook.hana.forgotten'))}>{t('cabook.hana.delete')}</button>
        </li>
      {:else}
        <li class="text-[var(--ca-text-muted)]">{t('cabook.hana.none')}</li>
      {/each}
    </ul>
    <form
      class="mt-3 flex gap-2"
      onsubmit={(e) => {
        e.preventDefault();
        void run(async () => {
          await hana({ op: 'remember', content: fresh });
          fresh = '';
        });
      }}
    >
      <input class={field} bind:value={fresh} maxlength="500" placeholder={t('cabook.hana.addMemory')} aria-label={t('cabook.hana.newMemory')} />
      <button type="submit" class={button} disabled={!fresh.trim()}>{t('cabook.hana.remember')}</button>
    </form>
    {#if memories.length}
      <div class="mt-2 flex gap-2">
        <button type="button" class={button} onclick={exportAll}>{t('cabook.hana.export')}</button>
        <button type="button" class={button} onclick={() => confirm(t('cabook.hana.deleteAllAsk')) && run(() => hana({ op: 'forget_all' }), t('cabook.hana.allForgotten'))}>{t('cabook.hana.deleteAll')}</button>
      </div>
    {/if}
  </section>

  <section>
    <h2 class="text-base font-semibold">{t('cabook.hana.ai')}</h2>
    <p class="text-[var(--ca-text-muted)]">{t('cabook.hana.aiText')}</p>
    <form
      class="space-y-2"
      onsubmit={(e) => {
        e.preventDefault();
        void run(() => hana({ op: 'save_settings', provider, url, model, key: key || null }));
      }}
    >
      <label class="block">{t('cabook.hana.provider')}
        <select class={field} bind:value={provider}>
          <option value="off">{t('cabook.hana.off')}</option>
          <option value="local">{t('cabook.hana.local')}</option>
          <option value="openai">{t('cabook.hana.compatible')}</option>
          <option value="opencode">OpenCode Zen</option>
        </select>
      </label>
      {#if provider !== 'off'}
        <label class="block">{t('cabook.hana.url')}
          <input class={field} bind:value={url} placeholder={provider === 'local' ? 'http://localhost:11434/v1' : 'https://…/v1'} />
        </label>
        <label class="block">{t('cabook.hana.model')}
          <input class={field} bind:value={model} />
        </label>
        {#if provider !== 'local'}
          <label class="block">{t('cabook.hana.key')} {hasKey ? t('cabook.hana.keyStored') : ''}
            <input class={field} type="password" bind:value={key} autocomplete="off" />
          </label>
        {/if}
      {/if}
      <button type="submit" class={button}>{t('cabook.hana.save')}</button>
    </form>
  </section>
</div>
