<script lang="ts">
  import type { Block, Field, Value } from '$lib/cabook/types';
  import { formatValue, tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';
  import { write } from '$lib/cabook/api';
  import { visibleField } from '$lib/cabook/visibility';
  import FieldInput from './FieldInput.svelte';
  import AddName from './AddName.svelte';
  import type { BlockContext } from './context';

  let { block, ctx }: { block: Block; ctx: BlockContext } = $props();

  type Values = Record<string, Value>;
  const columns = $derived((block.columns ?? []) as Field[]);
  const rows = $derived((block.rows ?? []) as { id: string; values: Values }[]);
  const editable = $derived(ctx.view().writable && !ctx.view().demo);

  // Edits of stored rows, kept until the page is left so a reload never shows older text.
  let edits = $state<Record<string, Values>>({});
  let draft = $state<Values>({});
  let draftNumber = $state(0);
  let adding = $state(false);

  const merged = (id: string, values: Values): Values => ({ ...values, ...edits[id] });

  const stored = (values: Values) =>
    Object.fromEntries(columns.filter((c) => !c.computed).map((c) => [c.key, values[c.key] ?? null]));

  function edit(row: { id: string; values: Values }, column: Field, value: Value) {
    edits[row.id] = { ...edits[row.id], [column.key]: value };
    const request = {
      op: 'save_record',
      book: ctx.book(),
      block: block.ref,
      period: block.period ?? ctx.view().period.key,
      person: block.person ?? '',
      id: row.id,
      values: stored(merged(row.id, row.values))
    };
    ctx.queue(`record|${row.id}`, request, (v) => write(v as typeof request));
  }

  async function addRow(event?: SubmitEvent) {
    event?.preventDefault();
    if (adding) return;
    adding = true;
    const ok = await ctx.change({
      op: 'save_record',
      book: ctx.book(),
      block: block.ref,
      period: block.period ?? ctx.view().period.key,
      person: block.person ?? '',
      values: stored(draft)
    });
    if (ok) {
      draft = {};
      draftNumber += 1;
    }
    adding = false;
  }

  const total = (column: string) => (block.totals ?? []).find((x) => x.column === column);
  const filled = $derived(Object.values(draft).some((v) => v !== null && v !== ''));
</script>

<div class="overflow-x-auto">
  <table class="w-full border-collapse text-sm">
    <thead>
      <tr>
        {#each columns as column (column.key)}
          <th scope="col" class="p-1 text-left font-medium">{tx(column.label)}{column.required ? ' *' : ''}</th>
        {/each}
        <th class="w-8"><span class="sr-only">{t('cabook.actions')}</span></th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row, i (row.id)}
        {@const values = merged(row.id, row.values)}
        <tr class="border-t border-[var(--ca-border)]">
          {#each columns as column (column.key)}
            <td class="p-1 align-top">
              {#if visibleField(column, (key) => values[key] ?? null)}
                {#if column.computed}
                  <output class="block px-2 py-1.5 text-right tabular-nums">{formatValue(row.values[column.key], column.type)}</output>
                {:else}
                  <FieldInput
                    field={column}
                    value={values[column.key] ?? null}
                    label="{tx(column.label)} {i + 1}"
                    disabled={!ctx.view().writable && !ctx.view().demo}
                    save={(value) => !ctx.view().demo && edit(row, column, value)}
                  />
                {/if}
              {/if}
            </td>
          {/each}
          <td class="p-1">
            {#if editable}
              <button
                type="button"
                class="rounded px-2 py-1 text-[var(--ca-text-muted)] hover:bg-[var(--ca-border)] print:hidden"
                aria-label="{t('cabook.deleteRow')} {i + 1}"
                onclick={() => confirm(t('cabook.confirmDeleteRow')) && ctx.change({ op: 'delete_record', book: ctx.book(), id: row.id })}
              >×</button>
            {/if}
          </td>
        </tr>
      {:else}
        <tr><td class="p-2 text-[var(--ca-text-muted)]" colspan={columns.length + 1}>{t('cabook.noRows')}</td></tr>
      {/each}
      {#if editable}
        {#key draftNumber}
          <tr class="border-t-2 border-[var(--ca-border)] print:hidden" data-draft-row>
            {#each columns as column (column.key)}
              <td class="p-1 align-top">
                {#if !column.computed && visibleField(column, (key) => draft[key] ?? null)}
                  <FieldInput
                    field={column}
                    value={draft[column.key] ?? null}
                    label="{t('cabook.newRow')}: {tx(column.label)}"
                    save={(value) => (draft[column.key] = value)}
                  />
                {/if}
              </td>
            {/each}
            <td class="p-1">
              <button type="button" class="rounded-md border border-[var(--ca-border)] px-2 py-1 disabled:opacity-40" disabled={!filled || adding} onclick={() => addRow()}>{t('cabook.add')}</button>
            </td>
          </tr>
        {/key}
      {/if}
    </tbody>
    {#if (block.totals ?? []).length}
      <tfoot>
        <tr class="border-t-2 border-[var(--ca-border)] font-medium">
          {#each columns as column (column.key)}
            <td class="p-1 text-right tabular-nums">{total(column.key) ? formatValue(total(column.key)!.value, column.type) : ''}</td>
          {/each}
          <td></td>
        </tr>
      </tfoot>
    {/if}
  </table>
</div>
{#if editable && block.addField}
  <AddName
    kinds
    label={t('cabook.addColumn')}
    add={(name, kind) => ctx.change({ op: 'add_field', book: ctx.book(), block: block.ref, label: name, kind })}
  />
{/if}
