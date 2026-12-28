<script lang="ts">
  import type { Cell, Field, Value } from '$lib/cabook/types';
  import { fromDecimal, shift, toDecimal } from '$lib/cabook/parse';
  import { tx } from '$lib/cabook/text';
  import { t } from '$lib/i18n/index.svelte';

  interface Props {
    field: Field;
    value: Value;
    label: string;
    disabled?: boolean;
    states?: Cell['states'];
    placeholder?: string | null;
    /** `now` skips the typing pause, for clicks. */
    save: (value: Value, now: boolean) => void;
  }

  let { field, value, label, disabled = false, states, placeholder = null, save }: Props = $props();

  const numeric = $derived(['number', 'money', 'percent'].includes(field.type));

  function show(v: Value): string {
    if (typeof v !== 'string') return '';
    if (field.type === 'money' || field.type === 'number') return fromDecimal(v, field.type === 'money');
    if (field.type === 'percent') return fromDecimal(shift(v, 2), false);
    return v;
  }

  let focused = $state(false);
  let draft = $state('');
  let invalid = $state(false);
  let chosen = $state<Value>(null);
  let menu = $state(false);

  // A reload of the page must not overwrite what is being typed.
  $effect(() => {
    const next = value;
    if (!focused) {
      draft = show(next);
      invalid = false;
    }
    chosen = next;
  });

  function typed(text: string) {
    draft = text;
    invalid = false;
    if (!numeric) return save(text === '' ? null : text, false);
    const decimal = toDecimal(text);
    if (decimal === null) {
      invalid = true;
      return;
    }
    if (decimal === '') return save(null, false);
    save(field.type === 'percent' ? shift(decimal, -2) : decimal, false);
  }

  function pick(next: Value) {
    chosen = next;
    menu = false;
    save(next, true);
  }

  const options = $derived(states ?? [{ key: 'done', label: { id: t('cabook.done') }, counts: true }]);
  const stateIndex = $derived(options.findIndex((s) => s.key === chosen));
  const stateName = $derived(stateIndex < 0 ? t('cabook.empty') : tx(options[stateIndex].label));
  // The first counting state is a full mark, the next ones have their own shape.
  const symbol = $derived(stateIndex < 0 ? '' : (['✓', '◐', '—', '•'][stateIndex] ?? '•'));

  function cycle() {
    const next = stateIndex + 1;
    pick(next >= options.length ? null : options[next].key);
  }

  const toggled = (key: string) => {
    const list = Array.isArray(chosen) ? chosen : [];
    const next = list.includes(key) ? list.filter((k) => k !== key) : [...list, key];
    pick(next.length ? next : null);
  };

  const inputClass =
    'w-full min-w-24 rounded-md border bg-[var(--ca-surface)] px-2 py-1.5 text-sm text-[var(--ca-text)] disabled:opacity-60';
</script>

{#if field.type === 'check'}
  <span class="relative inline-block">
    <button
      type="button"
      class="flex size-8 items-center justify-center rounded-md border border-[var(--ca-border)] text-base font-bold disabled:opacity-30 {stateIndex >= 0 && options[stateIndex].counts ? 'bg-[var(--ca-brand)] text-[var(--ca-brand-contrast)]' : 'bg-[var(--ca-surface)]'}"
      aria-label="{label}: {stateName}"
      aria-pressed={stateIndex >= 0}
      title={stateName}
      {disabled}
      data-cell="check"
      onclick={cycle}
      oncontextmenu={(e) => {
        e.preventDefault();
        if (!disabled && options.length > 1) menu = !menu;
      }}
      onkeydown={(e) => e.key === 'Escape' && (menu = false)}
    >{symbol}</button>
    {#if menu}
      <span class="absolute left-0 top-9 z-20 flex min-w-36 flex-col rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] p-1 shadow-lg" role="menu">
        {#each options as s (s.key)}
          <button type="button" role="menuitem" class="rounded px-2 py-1 text-left text-sm hover:bg-[var(--ca-border)]" onclick={() => pick(s.key)}>{tx(s.label)}</button>
        {/each}
        <button type="button" role="menuitem" class="rounded px-2 py-1 text-left text-sm hover:bg-[var(--ca-border)]" onclick={() => pick(null)}>{t('cabook.empty')}</button>
      </span>
    {/if}
  </span>
{:else if field.type === 'choice' || field.type === 'person' || field.type === 'ref'}
  <select
    class="{inputClass} border-[var(--ca-border)]"
    aria-label={label}
    {disabled}
    value={typeof chosen === 'string' ? chosen : ''}
    onchange={(e) => pick(e.currentTarget.value || null)}
  >
    <option value="">–</option>
    {#each field.options ?? [] as o (o.key)}
      <option value={o.key}>{tx(o.label)}</option>
    {/each}
  </select>
{:else if field.type === 'multi'}
  <fieldset class="flex flex-wrap gap-2" {disabled} aria-label={label}>
    {#each field.options ?? [] as o (o.key)}
      <label class="flex items-center gap-1 text-sm">
        <input type="checkbox" checked={Array.isArray(chosen) && chosen.includes(o.key)} onchange={() => toggled(o.key)} />
        {tx(o.label)}
      </label>
    {/each}
  </fieldset>
{:else if field.type === 'rating'}
  <span class="flex gap-0.5" role="group" aria-label={label}>
    {#each Array.from({ length: field.max ?? 5 }, (_, i) => i + 1) as n (n)}
      <button
        type="button"
        class="text-lg disabled:opacity-40 {Number(chosen) >= n ? 'text-[var(--ca-brand)]' : 'text-[var(--ca-border)]'}"
        aria-label="{label}: {n}"
        aria-pressed={Number(chosen) === n}
        {disabled}
        onclick={() => pick(Number(chosen) === n ? null : String(n))}
      >★</button>
    {/each}
  </span>
{:else if field.type === 'longtext'}
  <textarea
    class="{inputClass} border-[var(--ca-border)]"
    rows="3"
    maxlength="20000"
    aria-label={label}
    {disabled}
    value={draft}
    onfocus={() => (focused = true)}
    onblur={() => (focused = false)}
    oninput={(e) => typed(e.currentTarget.value)}
  ></textarea>
{:else}
  <input
    class="{inputClass} {invalid ? 'border-[var(--ca-danger)]' : 'border-[var(--ca-border)]'} {numeric ? 'text-right tabular-nums' : ''}"
    type={field.type === 'date' ? 'date' : field.type === 'time' ? 'time' : 'text'}
    inputmode={numeric ? 'decimal' : undefined}
    maxlength="500"
    aria-label={label}
    aria-invalid={invalid}
    title={invalid ? t('cabook.notANumber') : undefined}
    placeholder={placeholder ?? undefined}
    {disabled}
    value={draft}
    onfocus={() => (focused = true)}
    onblur={() => {
      focused = false;
      if (!invalid) draft = draft && numeric ? show(value) || draft : draft;
    }}
    oninput={(e) => typed(e.currentTarget.value)}
  />
{/if}
