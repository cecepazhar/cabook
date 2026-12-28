<script lang="ts">
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { HanaWidget } from '@cecepazhar/hana-ui';
  import { closeAiChat, getAiChatState, toggleAiChat } from '$lib/stores/aiChat.svelte';
  import { readShelf } from './api';
  import { bridgeFor } from './hana';
  import { tx } from './text';

  const chat = getAiChatState();
  let books = $state<{ id: string; title: string }[]>([]);
  let chosen = $state('');

  // The book on screen wins over the one picked in the panel.
  const viewing = $derived(page.url.searchParams.get('book') ?? '');
  const book = $derived(viewing || chosen);

  $effect(() => {
    if (!chat.open) return;
    void page.url.href;
    readShelf().then(
      (shelf) => {
        books = shelf.editions.flatMap((e) => e.books.map((b) => ({ id: b.id, title: `${b.title} (${tx(e.title)})` })));
        if (!books.some((b) => b.id === chosen)) chosen = books[0]?.id ?? '';
      },
      () => (books = []),
    );
  });

  const bridge = bridgeFor(() => book);
  const suggestions = ['Berapa total belanja bulan ini?', 'Buka halaman hari ini'];
</script>

<HanaWidget
  {bridge}
  {suggestions}
  open={chat.open}
  ontoggle={toggleAiChat}
  ready={!!book}
  onchanged={() => window.dispatchEvent(new CustomEvent('cabook:changed'))}
  onopen={(reply) => {
    closeAiChat();
    void goto(`/buku?${new URLSearchParams({ book: reply.book ?? book, page: reply.page ?? '' })}`);
  }}
>
  {#snippet header()}
    {#if !viewing && books.length > 1}
      <label class="flex items-center gap-2 border-b border-[var(--ca-border)] px-3 py-1 text-xs">
        Buku
        <select class="min-w-0 flex-1 rounded border border-[var(--ca-border)] bg-[var(--ca-surface)] px-1 py-1" bind:value={chosen}>
          {#each books as b (b.id)}<option value={b.id}>{b.title}</option>{/each}
        </select>
      </label>
    {:else if !book}
      <p class="m-0 px-3 py-2 text-xs">Buat dulu sebuah buku di <a class="underline" href="/rak">Rak</a>.</p>
    {/if}
  {/snippet}
</HanaWidget>
