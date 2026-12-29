<script lang="ts">
  import type { Block } from '$lib/cabook/types';
  import { formatValue, tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';

  let { block }: { block: Block } = $props();
  const target = $derived(Number(block.target ?? 0));
  const progress = $derived(Number(block.progress ?? 0));
  const percent = $derived(target > 0 ? Math.min(100, Math.round((progress / target) * 100)) : 0);
</script>

{#if target > 0}
  <div class="flex items-baseline justify-between text-sm tabular-nums">
    <span>{formatValue(block.progress ?? '0', block.format)} / {formatValue(block.target, block.format)} {block.format === 'money' ? '' : tx(block.unit)}</span>
    <span class="font-semibold">{percent}%</span>
  </div>
  <div class="mt-1 h-3 overflow-hidden rounded-full bg-[var(--ca-border)]" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent} aria-label={tx(block.title)}>
    <div class="h-full bg-[var(--ca-brand)]" style="width:{percent}%"></div>
  </div>
{:else}
  <p class="text-sm text-[var(--ca-text-muted)]">{t('cabook.noTarget')}</p>
{/if}
