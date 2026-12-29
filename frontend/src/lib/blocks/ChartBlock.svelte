<script lang="ts">
  import type { Block } from '$lib/cabook/types';
  import { bucketLabel, formatValue, tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';

  let { block }: { block: Block } = $props();

  const series = $derived(block.series ?? []);
  const dated = $derived(block.x === 'record_date');
  const xs = $derived(series[0]?.points.map((p) => p.x) ?? []);
  const COLORS = ['var(--ca-brand)', '#f59e0b', '#8b5cf6', '#ef4444', '#0ea5e9', '#22c55e', '#ec4899', '#64748b'];
  const W = 640;
  const H = 200;
  const number = (y: unknown) => (typeof y === 'string' && Number.isFinite(Number(y)) ? Number(y) : 0);
  const max = $derived(Math.max(1, ...series.flatMap((s) => s.points.map((p) => number(p.y)))));
  const step = $derived(W / Math.max(1, xs.length));
  const y = (v: number) => H - (Math.max(v, 0) / max) * (H - 10);
  const name = (s: { label: { id: string; en?: string }; person: string | null }) =>
    s.person ? `${tx(s.label)} · ${s.person}` : tx(s.label);
  const hasData = $derived(series.some((s) => s.points.some((p) => p.y !== null && number(p.y) !== 0)));
</script>

{#if !hasData}
  <p class="text-sm text-[var(--ca-text-muted)]">{t('cabook.noData')}</p>
{:else}
  <figure class="m-0">
    <svg viewBox="0 0 {W} {H + 18}" class="w-full" role="img" aria-label={series.map(name).join(', ')}>
      <line x1="0" y1={H} x2={W} y2={H} stroke="var(--ca-border)" />
      {#each series as s, si (name(s))}
        {#if block.kind === 'line'}
          {@const drawn = s.points.flatMap((p, i) => (p.y === null ? [] : [{ x: i * step + step / 2, y: y(number(p.y)) }]))}
          <polyline
            fill="none"
            stroke={COLORS[si % COLORS.length]}
            stroke-width="2"
            points={drawn.map((d) => `${d.x},${d.y}`).join(' ')}
          />
          {#each drawn as d (d.x)}
            <circle cx={d.x} cy={d.y} r="3" fill={COLORS[si % COLORS.length]} />
          {/each}
        {:else}
          {#each s.points as p, i (p.x.key)}
            {@const width = (step * 0.8) / series.length}
            <rect x={i * step + step * 0.1 + si * width} y={y(number(p.y))} width={Math.max(width - 1, 1)} height={H - y(number(p.y))} fill={COLORS[si % COLORS.length]}>
              <title>{name(s)}, {bucketLabel(p.x, dated)}: {formatValue(p.y, 'number')}</title>
            </rect>
          {/each}
        {/if}
      {/each}
      {#each xs as x, i (x.key)}
        {#if xs.length <= 16 || i % Math.ceil(xs.length / 16) === 0}
          <text x={i * step + step / 2} y={H + 13} text-anchor="middle" font-size="10" fill="var(--ca-text-muted)">{bucketLabel(x, dated)}</text>
        {/if}
      {/each}
    </svg>
    <figcaption class="flex flex-wrap gap-3 text-xs">
      {#each series as s, si (name(s))}
        <span class="flex items-center gap-1"><span class="inline-block size-3 rounded-sm" style="background:{COLORS[si % COLORS.length]}"></span>{name(s)}</span>
      {/each}
      <span class="text-[var(--ca-text-muted)]">{t('cabook.highest')}: {formatValue(String(max), 'number')}</span>
    </figcaption>
  </figure>
{/if}
