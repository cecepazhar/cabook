<script lang="ts">
  // One page of a book as plain text and tables. No form controls, no computation.
  import type { Block, Cell, Field, Head, PageView, Value } from './types';
  import { bucketLabel, formatDate, formatValue, periodLabel, tx } from './text';
  import { fromDecimal, shift } from './parse';

  let { view, blank = false }: { view: PageView; blank?: boolean } = $props();

  const names = $derived(new Map(view.people.map((p) => [p.id, p.name])));

  function show(field: Field, value: Value | undefined, states?: Cell['states']): string {
    if (blank && !field.computed) return '';
    if (value === null || value === undefined) return '';
    if (Array.isArray(value)) return value.map((v) => option(field, v)).join(', ');
    switch (field.type) {
      case 'check': {
        const index = states ? states.findIndex((s) => s.key === value) : 0;
        return states ? (['✓', '◐', '—', '•'][index] ?? '•') : '✓';
      }
      case 'money':
        return formatValue(value, 'money');
      case 'number':
        return fromDecimal(value, false);
      case 'percent':
        return `${fromDecimal(shift(value, 2), false)}%`;
      case 'rating':
        return '★'.repeat(Number(value));
      case 'date':
        return formatDate(value, { dateStyle: 'medium' });
      default:
        return option(field, value);
    }
  }

  function option(field: Field, key: string): string {
    const found = field.options?.find((o) => o.key === key);
    return found ? tx(found.label) : (names.get(key) ?? key);
  }

  const computed = (value: Value, format: string) => (blank ? '' : formatValue(value, format));
  const gridCells = (block: Block) => (block.cells ?? []) as (Cell | null)[][];
  const rowsOf = (block: Block) => (block.rows ?? []) as (Head & { id: string; values: Record<string, Value> })[];
  const legend = (block: Block) =>
    gridCells(block)
      .flat()
      .find((c) => c?.states)?.states;
</script>

<header class="print-head">
  <span>{view.bookTitle}</span>
  <strong>{tx(view.title)}</strong>
  <span>{blank && view.kind !== 'book' ? '' : periodLabel(view.period)}</span>
</header>

{#each view.blocks as block (block.ref)}
  <section class="print-block">
    {#if block.title}<h2>{tx(block.title)}{block.perPerson && names.get(view.person) ? ` · ${names.get(view.person)}` : ''}</h2>{/if}

    {#if block.type === 'people'}
      <table><tbody>
        {#each (block.people ?? []).filter((p) => !p.hidden) as p (p.id)}
          <tr><td>{p.name}</td><td>{tx(block.roles?.find((r) => r.key === p.role)?.label)}</td></tr>
        {/each}
      </tbody></table>
    {:else if block.type === 'text'}
      <p class="pre">{tx(block.body)}</p>
    {:else if block.type === 'fields'}
      <table class="pairs"><tbody>
        {#each (block.cells ?? []) as Cell[] as cell (cell.at.field)}
          <tr>
            <th scope="row">{tx(cell.field.label)}</th>
            <td class="pre {blank && cell.field.type === 'longtext' ? 'tall' : ''}">{show(cell.field, cell.value, cell.states)}</td>
          </tr>
        {/each}
      </tbody></table>
    {:else if block.type === 'grid'}
      <table class="ticks">
        <thead><tr>
          <th></th>
          {#each block.cols ?? [] as col (col.key)}<th scope="col">{tx(col.label)}</th>{/each}
        </tr></thead>
        <tbody>
          {#each rowsOf(block) as row, r (row.key)}
            <tr>
              <th scope="row">{tx(row.label)}</th>
              {#each gridCells(block)[r] ?? [] as cell, c (c)}
                <td>{cell ? show(cell.field, cell.value, cell.states) : '·'}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      {#if legend(block)}
        <p class="note">{legend(block)!.map((s, i) => `${['✓', '◐', '—', '•'][i] ?? '•'} ${tx(s.label)}`).join('   ')}</p>
      {/if}
    {:else if block.type === 'table'}
      <table>
        <thead><tr>
          {#each block.columns ?? [] as column (column.key)}<th scope="col">{tx(column.label)}</th>{/each}
        </tr></thead>
        <tbody>
          {#each blank ? [] : rowsOf(block) as row (row.id)}
            <tr>
              {#each block.columns ?? [] as column (column.key)}<td class="pre">{show(column, row.values[column.key])}</td>{/each}
            </tr>
          {/each}
          {#each Array.from({ length: blank ? 15 : rowsOf(block).length ? 0 : 3 }) as _, i (i)}
            <tr>{#each block.columns ?? [] as column (column.key)}<td></td>{/each}</tr>
          {/each}
          {#if !blank && block.totals?.length}
            <tr class="total">
              {#each block.columns ?? [] as column (column.key)}
                {@const total = block.totals.find((x) => x.column === column.key)}
                <td>{total ? formatValue(total.value, column.type) : ''}</td>
              {/each}
            </tr>
          {/if}
        </tbody>
      </table>
    {:else if block.type === 'schedule'}
      <table>
        <thead><tr><th></th>{#each (block.fields ?? []) as field (field.key)}<th scope="col">{tx(field.label)}</th>{/each}</tr></thead>
        <tbody>
          {#each block.slots ?? [] as slot (slot.slot)}
            <tr><th scope="row">{slot.slot}</th>{#each slot.cells as cell (cell.at.field)}<td>{show(cell.field, cell.value)}</td>{/each}</tr>
          {/each}
        </tbody>
      </table>
    {:else if block.type === 'calendar'}
      <div class="calendar">
        {#each Array.from({ length: block.days?.[0]?.weekday ?? 0 }) as _, i (i)}<div></div>{/each}
        {#each block.days ?? [] as day (day.date)}
          <div class="day">
            <strong>{Number(day.date.slice(8))}</strong>{#if day.hijri}<small> {day.hijri.day}</small>{/if}
            {#if !blank}{#each day.marks as mark, i (i)}<div>{mark.title ?? tx(mark.label)}</div>{/each}{/if}
          </div>
        {/each}
      </div>
    {:else if block.type === 'summary'}
      <table><tbody>
        {#each block.tiles ?? [] as tile (tx(tile.label))}
          {#each tile.results as result, i (i)}
            <tr><th scope="row">{tx(tile.label)}{result.person ? ` · ${result.person}` : ''}</th><td>{computed(result.value, tile.format)}</td></tr>
          {/each}
        {/each}
      </tbody></table>
    {:else if block.type === 'goal'}
      <p>{computed(block.progress ?? null, block.format ?? 'number')} / {computed(block.target ?? null, block.format ?? 'number')} {block.format === 'money' ? '' : tx(block.unit)}</p>
    {:else if block.type === 'chart'}
      <table>
        <thead><tr><th></th>{#each block.series ?? [] as s, i (i)}<th scope="col">{tx(s.label)}{s.person ? ` · ${s.person}` : ''}</th>{/each}</tr></thead>
        <tbody>
          {#each block.series?.[0]?.points ?? [] as point, row (point.x.key)}
            <tr><th scope="row">{bucketLabel(point.x, block.x === 'record_date')}</th>{#each block.series ?? [] as s, i (i)}<td>{computed(s.points[row]?.y ?? null, 'number')}</td>{/each}</tr>
          {/each}
        </tbody>
      </table>
    {:else if block.type === 'reading'}
      {#each block.items ?? [] as item (item.key)}
        <article>
          <h3>{tx(item.title)}</h3>
          {#if item.arabic}<p class="font-arabic arabic" dir="rtl" lang="ar">{item.arabic}</p>{/if}
          {#if item.latin}<p><em>{item.latin}</em></p>{/if}
          <p class="pre">{tx(item.body)}</p>
          {#if item.question}<p><strong>{tx(item.question)}</strong></p>{/if}
          <p class="note">{item.refs.map((r) => (r.type === 'quran' ? `QS ${r.surah}:${r.ayah}` : r.text)).join(' · ')}</p>
        </article>
      {/each}
    {:else if block.type === 'calculator'}
      <table><tbody>
        {#each block.inputs ?? [] as cell (cell.at.field)}
          <tr><th scope="row">{tx(cell.field.label)}</th><td>{show(cell.field, cell.value ?? cell.placeholder ?? null)}</td></tr>
        {/each}
        {#each block.outputs ?? [] as out (out.key)}
          <tr class="total"><th scope="row">{tx(out.label)}</th><td>{computed(out.value, out.format)} {out.unit ?? ''}</td></tr>
        {/each}
      </tbody></table>
      {#if block.note}<p class="note">{tx(block.note)}</p>{/if}
    {/if}
  </section>
{/each}

<style>
  .print-head { display: flex; justify-content: space-between; gap: 1rem; border-bottom: 2px solid #000; padding-bottom: 4px; }
  h2 { font-size: 12pt; margin: 10px 0 4px; break-after: avoid; }
  h3 { font-size: 11pt; margin: 8px 0 2px; break-after: avoid; }
  table { width: 100%; border-collapse: collapse; }
  thead { display: table-header-group; }
  tr { break-inside: avoid; }
  th, td { border: 1px solid #777; padding: 3px 5px; text-align: left; vertical-align: top; height: 1.5em; }
  table.pairs th { width: 35%; }
  table.ticks td { text-align: center; }
  .tall { height: 6em; }
  .pre { white-space: pre-line; overflow-wrap: anywhere; }
  .total { font-weight: bold; }
  .note { font-size: 8pt; margin: 3px 0; }
  .arabic { font-size: 18pt; line-height: 2.2; text-align: right; }
  article { break-inside: avoid; }
  .calendar { display: grid; grid-template-columns: repeat(7, 1fr); border-top: 1px solid #777; border-left: 1px solid #777; }
  .calendar > div { border-right: 1px solid #777; border-bottom: 1px solid #777; min-height: 4em; padding: 2px; break-inside: avoid; font-size: 8pt; }
</style>
