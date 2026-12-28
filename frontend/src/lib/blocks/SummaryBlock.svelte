<script lang="ts">
  import type { Block } from '$lib/cabook/types';
  import { formatValue, tx } from '$lib/cabook/text';

  let { block }: { block: Block } = $props();
</script>

<dl class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
  {#each block.tiles ?? [] as tile (tx(tile.label))}
    <div class="rounded-md border border-[var(--ca-border)] p-3">
      <dt class="text-sm text-[var(--ca-text-muted)]">{tx(tile.label)}</dt>
      {#each tile.results as result, i (i)}
        <dd class="m-0 flex items-baseline justify-between gap-2 tabular-nums">
          {#if result.person}<span class="text-sm">{result.person}</span>{/if}
          <span class="text-xl font-semibold">{formatValue(result.value, tile.format)}</span>
        </dd>
      {/each}
    </div>
  {/each}
</dl>
