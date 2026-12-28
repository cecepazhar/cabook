<script lang="ts">
  import type { Component } from 'svelte';
  import type { Block } from '$lib/cabook/types';
  import { tx } from '$lib/cabook/text';
  import type { BlockContext } from './context';
  import PeopleBlock from './PeopleBlock.svelte';
  import TextBlock from './TextBlock.svelte';
  import FieldsBlock from './FieldsBlock.svelte';
  import GridBlock from './GridBlock.svelte';
  import TableBlock from './TableBlock.svelte';
  import GoalBlock from './GoalBlock.svelte';
  import ScheduleBlock from './ScheduleBlock.svelte';
  import CalendarBlock from './CalendarBlock.svelte';
  import ChartBlock from './ChartBlock.svelte';
  import SummaryBlock from './SummaryBlock.svelte';
  import ReadingBlock from './ReadingBlock.svelte';
  import CalculatorBlock from './CalculatorBlock.svelte';

  let { blocks, ctx }: { blocks: Block[]; ctx: BlockContext } = $props();

  const registry: Record<string, Component<{ block: Block; ctx: BlockContext }>> = {
    people: PeopleBlock,
    text: TextBlock,
    fields: FieldsBlock,
    grid: GridBlock,
    table: TableBlock,
    goal: GoalBlock,
    schedule: ScheduleBlock,
    calendar: CalendarBlock,
    chart: ChartBlock,
    summary: SummaryBlock,
    reading: ReadingBlock,
    calculator: CalculatorBlock
  };
</script>

{#each blocks as block (block.ref)}
  {@const Body = registry[block.type]}
  <section class="rounded-lg border border-[var(--ca-border)] bg-[var(--ca-surface)] p-3 print:break-inside-auto" data-block={block.ref}>
    {#if block.title}<h2 class="mb-2 mt-0 text-base font-semibold">{tx(block.title)}</h2>{/if}
    {#if block.help}<p class="mt-0 text-sm text-[var(--ca-text-muted)]">{tx(block.help)}</p>{/if}
    {#if Body}<Body {block} {ctx} />{/if}
  </section>
{/each}
