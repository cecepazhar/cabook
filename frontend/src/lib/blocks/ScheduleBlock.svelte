<script lang="ts">
  import type { Block, Field } from '$lib/cabook/types';
  import { tx } from '$lib/cabook/text';
  import { visibleField } from '$lib/cabook/visibility';
  import CellView from './CellView.svelte';
  import { cellKey, type BlockContext } from './context';

  let { block, ctx }: { block: Block; ctx: BlockContext } = $props();
  const fields = $derived((block.fields ?? []) as Field[]);
</script>

<div class="overflow-x-auto">
  <table class="w-full border-collapse text-sm">
    <thead>
      <tr>
        <th></th>
        {#each fields as field (field.key)}<th scope="col" class="p-1 text-left font-medium">{tx(field.label)}</th>{/each}
      </tr>
    </thead>
    <tbody>
      {#each block.slots ?? [] as row (row.slot)}
        <tr class="border-t border-[var(--ca-border)]">
          <th scope="row" class="p-1 text-left font-normal tabular-nums">{row.slot}</th>
          {#each row.cells as cell (cellKey(cell))}
            <td class="p-1">
              {#if visibleField(cell.field, (key) => {
                const sibling = row.cells.find((x) => x.field.key === key);
                return sibling ? ctx.valueOf(sibling) : null;
              })}
                <CellView {cell} {ctx} label="{row.slot}, {tx(cell.field.label)}" />
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>
