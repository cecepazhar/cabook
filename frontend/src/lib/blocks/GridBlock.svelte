<script lang="ts">
  import type { Block, Cell, Head } from '$lib/cabook/types';
  import { formatDate, tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';
  import CellView from './CellView.svelte';
  import ItemTools from './ItemTools.svelte';
  import AddName from './AddName.svelte';
  import { visibleField } from '$lib/cabook/visibility';
  import { cellKey, type BlockContext } from './context';

  let { block, ctx }: { block: Block; ctx: BlockContext } = $props();

  const rows = $derived((block.rows ?? []) as Head[]);
  const cols = $derived((block.cols ?? []) as Head[]);
  const cells = $derived((block.cells ?? []) as (Cell | null)[][]);
  const isList = (heads: Head[]) => heads.some((h) => h.hidden !== undefined);
  const editable = $derived(ctx.view().writable && !ctx.view().demo);

  const heading = (h: Head) =>
    h.date && ctx.view().kind !== 'season' ? `${h.day} ${formatDate(h.date, { weekday: 'short' })}` : tx(h.label);
</script>

<div class="overflow-x-auto" tabindex="-1">
  <table class="w-full border-collapse text-sm">
    {#if !(cols.length === 1 && !cols[0].label.id)}
      <thead>
        <tr>
          <th class="sticky left-0 bg-[var(--ca-surface)] p-1"><span class="sr-only">{t('cabook.row')}</span></th>
          {#each cols as col (col.key)}
            <th scope="col" class="p-1 text-center font-medium">
              <span title={col.date ? formatDate(col.date, { dateStyle: 'full' }) : undefined}>{heading(col)}</span>
              {#if editable && block.list && isList(cols)}<ItemTools {ctx} list={block.list} head={col} heads={cols} />{/if}
            </th>
          {/each}
        </tr>
      </thead>
    {/if}
    <tbody>
      {#each rows as row, r (row.key)}
        <tr class="border-t border-[var(--ca-border)] {row.hidden ? 'opacity-50' : ''}">
          <th scope="row" class="sticky left-0 whitespace-nowrap bg-[var(--ca-surface)] p-1 text-left font-normal">
            {tx(row.label)}{#if row.date && row.day}<span class="ml-2 text-xs text-[var(--ca-text-muted)]">{formatDate(row.date, { day: 'numeric', month: 'short' })}</span>{/if}
            {#if editable && block.list && isList(rows)}<ItemTools {ctx} list={block.list} head={row} heads={rows} />{/if}
          </th>
          {#each cells[r] ?? [] as cell, c (cell ? cellKey(cell) : `gap-${c}`)}
            <td class="p-1 text-center align-middle">
              {#if cell && visibleField(cell.field, (key) => {
                const sibling = (cells[r] ?? []).find((x) => x?.field.key === key);
                return sibling ? ctx.valueOf(sibling) : null;
              })}
                <CellView {cell} {ctx} label="{tx(row.label)}{cols[c]?.label.id ? `, ${tx(cols[c].label)}` : ''}" />
              {:else}
                <span class="text-[var(--ca-text-muted)]">·</span>
              {/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

{#if rows.length === 0 || cols.length === 0}
  <p class="py-2 text-sm text-[var(--ca-text-muted)]">{t('cabook.needPeople')}</p>
{/if}

{#if editable && block.list}
  <AddName
    label={t('cabook.addItem')}
    add={(name) => ctx.change({ op: 'add_item', book: ctx.book(), list: block.list, label: name })}
  />
{/if}
{#if editable && block.addField}
  <AddName
    kinds
    label={t('cabook.addColumn')}
    add={(name, kind) => ctx.change({ op: 'add_field', book: ctx.book(), block: block.source, label: name, kind })}
  />
{/if}
