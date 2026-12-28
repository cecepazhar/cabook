<script lang="ts">
  import { t } from '$lib/i18n/index.svelte';

  interface Props {
    label: string;
    add: (name: string, kind: string) => Promise<boolean>;
    /** Offer the field types a user may add. */
    kinds?: boolean;
  }
  let { label, add, kinds = false }: Props = $props();

  let open = $state(false);
  let name = $state('');
  let kind = $state('text');

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    if (await add(name.trim(), kind)) {
      name = '';
      open = false;
    }
  }
</script>

<div class="mt-2 print:hidden">
  {#if open}
    <form class="flex flex-wrap gap-2" onsubmit={submit}>
      <!-- svelte-ignore a11y_autofocus -->
      <input autofocus class="rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 text-sm" bind:value={name} maxlength="80" aria-label={label} placeholder={label} />
      {#if kinds}
        <select class="rounded-md border border-[var(--ca-border)] bg-[var(--ca-surface)] px-2 py-1 text-sm" bind:value={kind} aria-label={t('cabook.fieldType')}>
          <option value="check">{t('cabook.typeCheck')}</option>
          <option value="number">{t('cabook.typeNumber')}</option>
          <option value="text">{t('cabook.typeText')}</option>
        </select>
      {/if}
      <button type="submit" class="rounded-md border border-[var(--ca-border)] px-3 py-1 text-sm">{t('cabook.add')}</button>
      <button type="button" class="px-2 py-1 text-sm text-[var(--ca-text-muted)]" onclick={() => (open = false)}>{t('cabook.cancel')}</button>
    </form>
  {:else}
    <button type="button" class="text-sm text-[var(--ca-brand)]" onclick={() => (open = true)}>+ {label}</button>
  {/if}
</div>
