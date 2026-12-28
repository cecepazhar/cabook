<script lang="ts">
  import type { Block } from '$lib/cabook/types';
  import { formatDate, hijriMonth, tx } from '$lib/cabook/text';

  let { block }: { block: Block } = $props();
  const days = $derived(block.days ?? []);
  const offset = $derived(days[0]?.weekday ?? 0);
  // 2024-01-01 is a Monday.
  const week = $derived(Array.from({ length: 7 }, (_, i) => formatDate(`2024-01-0${i + 1}`, { weekday: 'short' })));
</script>

<div class="grid grid-cols-7 gap-px overflow-hidden rounded-md border border-[var(--ca-border)] bg-[var(--ca-border)] text-sm">
  {#each week as name (name)}
    <div class="bg-[var(--ca-surface)] p-1 text-center font-medium">{name}</div>
  {/each}
  {#each Array.from({ length: offset }) as _, i (i)}
    <div class="bg-[var(--ca-surface)]"></div>
  {/each}
  {#each days as day (day.date)}
    <div class="min-h-16 bg-[var(--ca-surface)] p-1">
      <div class="flex justify-between">
        <span class="font-medium">{Number(day.date.slice(8))}</span>
        {#if day.hijri}
          <span class="text-xs text-[var(--ca-text-muted)]" title="{day.hijri.day} {hijriMonth(day.hijri.month)} {day.hijri.year} H">{day.hijri.day}</span>
        {/if}
      </div>
      {#each day.marks as mark, i (i)}
        <div class="truncate text-xs text-[var(--ca-brand)]" title={tx(mark.label)}>{mark.title ?? tx(mark.label)}</div>
      {/each}
    </div>
  {/each}
</div>
