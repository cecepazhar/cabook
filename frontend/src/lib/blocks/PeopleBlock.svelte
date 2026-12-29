<script lang="ts">
  import type { Block, Person } from '$lib/cabook/types';
  import { write } from '$lib/cabook/api';
  import { tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';
  import type { BlockContext } from './context';

  let { block, ctx }: { block: Block; ctx: BlockContext } = $props();
  const editable = $derived(ctx.view().writable && !ctx.view().demo);
  const roles = $derived(block.roles ?? []);

  let name = $state('');
  let role = $state('');

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    const ok = await ctx.change({ op: 'add_person', book: ctx.book(), name, role: role || roles[0]?.key });
    if (ok) name = '';
  }

  const request = (p: Person, change: Partial<Person> = {}) => ({
    op: 'update_person' as const, book: ctx.book(), id: p.id, name: p.name, role: p.role, hidden: p.hidden, ...change
  });
  const update = (p: Person, change: Partial<Person>) => ctx.change(request(p, change));

  // Saved while typing: waiting for the field to lose focus would lose it when the app stops.
  function rename(p: Person, value: string) {
    if (!value.trim()) return;
    p.name = value;
    ctx.queue(`person|${p.id}`, request(p), (v) => write(v as ReturnType<typeof request>));
  }

  const field = 'rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 text-sm disabled:opacity-60';
</script>

<ul class="m-0 flex list-none flex-col gap-2 p-0">
  {#each block.people ?? [] as person (person.id)}
    <li class="flex flex-wrap items-center gap-2 {person.hidden ? 'opacity-50' : ''}">
      <input class={field} value={person.name} maxlength="80" aria-label={t('cabook.name')} disabled={!editable}
        oninput={(e) => rename(person, e.currentTarget.value)} />
      <select class={field} value={person.role} aria-label={t('cabook.role')} disabled={!editable}
        onchange={(e) => update(person, { role: e.currentTarget.value })}>
        {#each roles as r (r.key)}<option value={r.key}>{tx(r.label)}</option>{/each}
      </select>
      {#if editable}
        <button type="button" class="text-sm text-[var(--ca-text-muted)]" onclick={() => update(person, { hidden: !person.hidden })}>{person.hidden ? t('cabook.unhide') : t('cabook.hide')}</button>
      {/if}
    </li>
  {:else}
    <li class="text-sm text-[var(--ca-text-muted)]">{t('cabook.noPeople')}</li>
  {/each}
</ul>
{#if editable}
  <form class="mt-3 flex flex-wrap gap-2 print:hidden" onsubmit={add}>
    <input class={field} bind:value={name} maxlength="80" placeholder={t('cabook.name')} aria-label={t('cabook.name')} />
    <select class={field} bind:value={role} aria-label={t('cabook.role')}>
      {#each roles as r, i (r.key)}<option value={i === 0 ? '' : r.key}>{tx(r.label)}</option>{/each}
    </select>
    <button type="submit" class="rounded-md border border-[var(--ca-border)] px-3 py-1 text-sm">{t('cabook.addPerson')}</button>
  </form>
{/if}
