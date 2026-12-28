<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { invoke_cabookRecover } from '$lib/api/generated_bindings';
  import { errorText } from './autosave';

  let { unlocked }: { unlocked: () => void } = $props();

  let show = $state(false);
  let words = $state('');
  let password = $state('');
  let busy = $state(false);
  let failure = $state('');

  async function recover() {
    busy = true;
    failure = '';
    try {
      await invoke_cabookRecover(words, password);
      unlocked();
    } catch (e) {
      failure = errorText(e);
    } finally {
      busy = false;
    }
  }

  const field = 'w-full rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-3 py-2 text-sm';
</script>

<button type="button" class="text-xs underline" onclick={() => (show = !show)}>{t('cabook.forgot')}</button>
{#if show}
  <form
    class="space-y-2"
    onsubmit={(e) => {
      e.preventDefault();
      void recover();
    }}
  >
    <textarea class={field} rows="3" bind:value={words} aria-label={t('cabook.typeWords')} placeholder={t('cabook.typeWords')} required></textarea>
    <input type="password" class={field} bind:value={password} minlength="12" aria-label={t('cabook.newPassword')} placeholder={t('cabook.newPassword')} required />
    <button type="submit" class={field} disabled={busy}>{t('cabook.recover')}</button>
    {#if failure}<p class="text-sm" role="alert">{failure}</p>{/if}
  </form>
{/if}
