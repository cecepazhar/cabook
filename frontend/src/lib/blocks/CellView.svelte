<script lang="ts">
  import type { Cell } from '$lib/cabook/types';
  import { formatValue } from '$lib/cabook/text';
  import FieldInput from './FieldInput.svelte';
  import type { BlockContext } from './context';

  let { cell, label, ctx }: { cell: Cell; label: string; ctx: BlockContext } = $props();
</script>

{#if cell.field.computed}
  <output class="block px-2 py-1.5 text-right text-sm font-medium tabular-nums" aria-label={label}>
    {formatValue(cell.value, cell.field.type)}
  </output>
{:else}
  <FieldInput
    field={cell.field}
    value={ctx.valueOf(cell)}
    {label}
    states={cell.states}
    placeholder={cell.placeholder}
    disabled={cell.off || (!ctx.view().writable && !ctx.view().demo)}
    save={(value, now) => ctx.saveCell(cell, value, now)}
  />
{/if}
