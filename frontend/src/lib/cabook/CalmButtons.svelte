<script lang="ts">
  // CACalm is another app: CABook only opens its three fixed addresses and never claims
  // to know whether something is playing.
  import { invoke_cabookCacalm } from '$lib/api/generated_bindings';
  import { t } from '$lib/i18n/index.svelte';
  import { errorText } from './autosave';

  let installed = $state<boolean | null>(null);
  let problem = $state('');

  const run = (action: string) =>
    invoke_cabookCacalm(action).catch((e) => ((problem = errorText(e)), false));
  run('status').then((found) => (installed = found));
</script>

<div class="flex flex-wrap items-center gap-2 text-sm" data-calm={installed === null ? '' : String(installed)}>
  {#if installed}
    <button type="button" class="calm" onclick={() => run('open')}>{t('cabook.reader.calmOpen')}</button>
    <button type="button" class="calm" onclick={() => run('play')}>{t('cabook.reader.calmPlay')}</button>
    <button type="button" class="calm" onclick={() => run('pause')}>{t('cabook.reader.calmPause')}</button>
  {:else if installed === false}
    <span class="opacity-70">{t('cabook.reader.calm')}</span>
    <button type="button" class="calm" onclick={() => run('store')}>{t('cabook.reader.calmGet')}</button>
  {/if}
  {#if problem}<span role="alert">{problem}</span>{/if}
</div>

<style>
  .calm {
    border: 1px solid color-mix(in srgb, currentColor 25%, transparent);
    border-radius: 6px;
    padding: 2px 10px;
  }
</style>
