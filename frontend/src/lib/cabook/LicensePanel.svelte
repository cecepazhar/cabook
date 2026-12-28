<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';
  import { invoke_cabookLicense, invoke_cabookOpenShop } from '$lib/api/generated_bindings';
  import { errorText } from './autosave';
  import { formatDate } from './text';

  let { changed }: { changed: () => void } = $props();

  type Answer =
    | { result: 'activated'; products: string[] }
    | { result: 'device_limit' | 'transfer_limit'; transfer_available_at: string | null }
    | { result: 'refused'; message: string }
    | { result: 'offline' };

  let key = $state('');
  let busy = $state(false);
  let answer = $state<Answer | null>(null);
  let failure = $state('');

  /** A server date or timestamp as the user reads it. */
  const when = (value: string | null) => {
    if (!value) return '';
    const date = /^\d+$/.test(value) ? new Date(Number(value) * 1000).toISOString() : value;
    return formatDate(date.slice(0, 10), { dateStyle: 'long' });
  };

  async function send(op: 'activate' | 'refresh', transfer = false) {
    busy = true;
    failure = '';
    try {
      const result = await invoke_cabookLicense(op === 'activate' ? { op, key, transfer } : { op });
      answer = op === 'activate' ? (result as Answer) : null;
      changed();
    } catch (e) {
      failure = errorText(e);
    } finally {
      busy = false;
    }
  }

  const button = 'rounded-md border border-[var(--ca-border)] px-3 py-1 text-sm disabled:opacity-40';
</script>

<section class="mt-4 rounded-lg border border-[var(--ca-border)] bg-[var(--ca-surface)] p-4">
  <h2 class="m-0 text-base font-semibold">{t('cabook.enterKey')}</h2>
  <form
    class="mt-2 flex flex-wrap gap-2"
    onsubmit={(e) => {
      e.preventDefault();
      void send('activate');
    }}
  >
    <input class="{button} min-w-72 bg-transparent" bind:value={key} aria-label={t('cabook.licenseKey')} placeholder={t('cabook.licenseKey')} maxlength="128" required />
    <button type="submit" class={button} disabled={busy}>{t('cabook.activate')}</button>
    <button type="button" class={button} disabled={busy} onclick={() => send('refresh')}>{t('cabook.refreshLicense')}</button>
    <button type="button" class={button} onclick={() => invoke_cabookOpenShop().catch((e) => (failure = errorText(e)))}>{t('cabook.buy')}</button>
  </form>
  <div aria-live="polite" class="mt-2 text-sm">
    {#if answer?.result === 'activated'}
      <p>{t('cabook.activated')}</p>
    {:else if answer?.result === 'device_limit'}
      <p>{t('cabook.deviceLimit')} {answer.transfer_available_at ? t('cabook.nextMove', { date: when(answer.transfer_available_at) }) : ''}</p>
      <button type="button" class={button} disabled={busy} onclick={() => send('activate', true)}>{t('cabook.moveHere')}</button>
    {:else if answer?.result === 'transfer_limit'}
      <p>{t('cabook.transferLimit', { date: when(answer.transfer_available_at) })}</p>
    {:else if answer?.result === 'refused'}
      <p>{answer.message}</p>
    {:else if answer?.result === 'offline'}
      <p>{t('cabook.offline')}</p>
    {/if}
    {#if failure}<p role="alert">{failure}</p>{/if}
  </div>
</section>
