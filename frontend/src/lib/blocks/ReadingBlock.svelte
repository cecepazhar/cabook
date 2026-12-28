<script lang="ts">
  import type { Block } from '$lib/cabook/types';
  import { tx } from '$lib/cabook/text';

  let { block }: { block: Block } = $props();
  type Ref = NonNullable<Block['items']>[number]['refs'][number];
  const source = (r: Ref) => (r.type === 'quran' ? `QS ${r.surah}:${r.ayah}` : (r.text ?? ''));
</script>

<div class="flex flex-col gap-4">
  {#each block.items ?? [] as item (item.key)}
    <article class="rounded-md border border-[var(--ca-border)] p-3">
      <h3 class="m-0 text-base font-semibold">{tx(item.title)}</h3>
      {#if item.arabic}
        <p class="font-arabic text-right text-2xl leading-loose" dir="rtl" lang="ar">{item.arabic}</p>
      {/if}
      {#if item.latin}<p class="italic text-[var(--ca-text-muted)]">{item.latin}</p>{/if}
      <p class="whitespace-pre-line">{tx(item.body)}</p>
      {#if item.question}<p class="font-medium">{tx(item.question)}</p>{/if}
      <p class="text-xs text-[var(--ca-text-muted)]">{item.refs.map(source).join(' · ')}</p>
    </article>
  {/each}
</div>
