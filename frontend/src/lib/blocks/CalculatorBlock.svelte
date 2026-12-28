<script lang="ts">
  import type { Block, Cell } from '$lib/cabook/types';
  import { formatValue, tx } from '$lib/cabook/text';
  import CellView from './CellView.svelte';
  import { cellKey, type BlockContext } from './context';

  let { block, ctx }: { block: Block; ctx: BlockContext } = $props();
</script>

<div class="grid gap-3 sm:grid-cols-3">
  {#each (block.inputs ?? []) as cell (cellKey(cell as Cell))}
    <div class="flex flex-col gap-1">
      <span class="text-sm font-medium">{tx(cell.field.label)}</span>
      <CellView {cell} {ctx} label={tx(cell.field.label)} />
    </div>
  {/each}
</div>
<dl class="mt-3 flex flex-wrap gap-6">
  {#each block.outputs ?? [] as out (out.key)}
    <div>
      <dt class="text-sm text-[var(--ca-text-muted)]">{tx(out.label)}</dt>
      <dd class="m-0 text-xl font-semibold tabular-nums">{formatValue(out.value, out.format)} {out.unit ?? ''}</dd>
    </div>
  {/each}
</dl>
{#if block.note}<p class="mt-2 text-xs text-[var(--ca-text-muted)]">{tx(block.note)}</p>{/if}
