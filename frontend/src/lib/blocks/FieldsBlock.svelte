<script lang="ts">
  import type { Block, Cell } from '$lib/cabook/types';
  import { tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';
  import CellView from './CellView.svelte';
  import AddName from './AddName.svelte';
  import { visibleField } from '$lib/cabook/visibility';
  import { cellKey, type BlockContext } from './context';

  let { block, ctx }: { block: Block; ctx: BlockContext } = $props();
  const cells = $derived((block.cells ?? []) as Cell[]);
  const editable = $derived(ctx.view().writable && !ctx.view().demo);
  const valueOf = (key: string) => {
    const sibling = cells.find((c) => c.field.key === key);
    return sibling ? ctx.valueOf(sibling) : null;
  };
</script>

<div class="grid gap-3 sm:grid-cols-2">
  {#each cells as cell (cellKey(cell))}
    {#if visibleField(cell.field, valueOf)}
      <div class="flex flex-col gap-1 {cell.field.type === 'longtext' ? 'sm:col-span-2' : ''}">
        <span class="text-sm font-medium">{tx(cell.field.label)}{cell.field.unit ? ` (${cell.field.unit})` : ''}</span>
        <CellView {cell} {ctx} label={tx(cell.field.label)} />
      </div>
    {/if}
  {/each}
</div>
{#if editable && block.addField}
  <AddName
    kinds
    label={t('cabook.addField')}
    add={(name, kind) => ctx.change({ op: 'add_field', book: ctx.book(), block: block.ref, label: name, kind })}
  />
{/if}
