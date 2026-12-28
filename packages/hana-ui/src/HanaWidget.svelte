<script lang="ts">
  import HanaSprite from './HanaSprite.svelte';
  import type { HanaBridge, HanaReply, HanaSprites } from './bridge';

  let {
    bridge,
    open = false,
    ontoggle,
    suggestions = [],
    sprites,
    ready = true,
    onchanged,
    onopen,
    header,
  }: {
    bridge: HanaBridge;
    open?: boolean;
    ontoggle: () => void;
    suggestions?: string[];
    sprites?: HanaSprites;
    /** False while there is nothing to talk about. */
    ready?: boolean;
    onchanged?: () => void;
    onopen?: (reply: HanaReply) => void;
    header?: import('svelte').Snippet;
  } = $props();

  interface Line {
    mine: boolean;
    text: string;
    /** Waiting for a yes. */
    proposal?: string;
    undo?: string;
    consent?: { to: string; payload: string; text: string };
  }

  let lines = $state<Line[]>([]);
  let text = $state('');
  let busy = $state(false);
  let mood = $state<keyof HanaSprites>('idle');
  let log: HTMLElement | undefined = $state();

  $effect(() => {
    void lines.length;
    log?.scrollTo({ top: log.scrollHeight });
  });

  function show(reply: HanaReply, asked = '') {
    const line: Line = { mine: false, text: reply.message ?? '' };
    if (reply.kind === 'proposal') line.proposal = reply.id;
    if (reply.kind === 'done') line.undo = reply.id;
    if (reply.kind === 'consent') {
      line.text = `Untuk menjawab ini, teks berikut akan dikirim ke ${reply.to}.`;
      line.consent = { to: reply.to ?? '', payload: JSON.stringify(reply.payload, null, 2), text: asked };
    }
    lines.push(line);
    mood = reply.kind === 'done' ? 'done' : 'talk';
    setTimeout(() => (mood = 'idle'), 1800);
    if (reply.kind === 'open') onopen?.(reply);
  }

  async function run(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await action();
    } catch (error) {
      // The host explains its own errors; show them as they are.
      lines.push({ mine: false, text: String((error as { message?: string })?.message ?? error) });
    } finally {
      busy = false;
    }
  }

  function send(sentence: string) {
    const asked = sentence.trim();
    if (!asked || !ready) return;
    text = '';
    void run(async () => {
      lines.push({ mine: true, text: asked });
      show(await bridge.ask(asked), asked);
    });
  }

  function answer(line: Line, yes: boolean) {
    const id = line.proposal;
    if (!id) return;
    void run(async () => {
      line.proposal = undefined;
      if (yes) {
        show(await bridge.confirm(id));
        onchanged?.();
      } else {
        await bridge.cancel(id);
        lines.push({ mine: false, text: 'Baik, tidak jadi.' });
      }
    });
  }

  function takeBack(line: Line) {
    const id = line.undo;
    if (!id) return;
    void run(async () => {
      line.undo = undefined;
      show(await bridge.undo(id));
      onchanged?.();
    });
  }

  function agree(line: Line, yes: boolean) {
    const consent = line.consent;
    if (!consent) return;
    void run(async () => {
      line.consent = undefined;
      if (!yes) {
        lines.push({ mine: false, text: 'Tidak ada yang dikirim.' });
        return;
      }
      await bridge.consent();
      show(await bridge.ask(consent.text), consent.text);
    });
  }
</script>

{#if open}
  <section class="panel" aria-label="Hana, asisten AI">
    <header>
      <HanaSprite {mood} {sprites} size={36} />
      <div class="who">
        <strong>Hana</strong>
        <small>Asisten AI di aplikasi ini, dibuat oleh Cecep</small>
      </div>
      <button type="button" class="ghost" onclick={ontoggle} aria-label="Tutup Hana">✕</button>
    </header>
    {@render header?.()}
    <div class="log" bind:this={log} aria-live="polite">
      <p class="bubble">Halo, saya Hana. Saya bisa mencentang, mencatat, dan menghitung isi buku. Tidak ada yang disimpan sebelum Anda bilang "Ya".</p>
      {#each lines as line, i (i)}
        <div class="bubble" class:mine={line.mine}>
          <span>{line.text}</span>
          {#if line.proposal}
            <div class="actions">
              <button type="button" class="primary" data-yes disabled={busy} onclick={() => answer(line, true)}>Ya</button>
              <button type="button" disabled={busy} onclick={() => answer(line, false)}>Batal</button>
            </div>
          {/if}
          {#if line.undo}
            <div class="actions">
              <button type="button" data-undo disabled={busy} onclick={() => takeBack(line)}>Batalkan perubahan</button>
            </div>
          {/if}
          {#if line.consent}
            <details>
              <summary>Lihat yang akan dikirim</summary>
              <pre>{line.consent.payload}</pre>
            </details>
            <div class="actions">
              <button type="button" class="primary" disabled={busy} onclick={() => agree(line, true)}>Setuju dan kirim</button>
              <button type="button" disabled={busy} onclick={() => agree(line, false)}>Jangan kirim</button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
    {#if suggestions.length && lines.length === 0}
      <div class="suggestions">
        {#each suggestions as suggestion (suggestion)}
          <button type="button" disabled={!ready} onclick={() => send(suggestion)}>{suggestion}</button>
        {/each}
      </div>
    {/if}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        send(text);
      }}
    >
      <input bind:value={text} maxlength="1000" placeholder="Tulis perintah atau pertanyaan" aria-label="Pesan untuk Hana" disabled={!ready} />
      <button type="submit" class="primary" disabled={busy || !ready}>Kirim</button>
    </form>
  </section>
{:else}
  <button type="button" class="fab" onclick={ontoggle} aria-label="Buka Hana, asisten AI">
    <HanaSprite {sprites} size={32} />
    <span>Hana</span>
  </button>
{/if}

<style>
  .fab,
  .panel {
    position: fixed;
    right: 1.25rem;
    bottom: 1.25rem;
    z-index: 40;
    background: var(--ca-surface, #fff);
    color: var(--ca-text-primary, #111);
    border: 1px solid var(--ca-border, #ccc);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.25);
  }
  .fab {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
    padding: 0.35rem 0.9rem 0.35rem 0.4rem;
    border-radius: 999px;
    font-weight: 600;
    cursor: pointer;
  }
  .panel {
    display: flex;
    flex-direction: column;
    width: min(24rem, calc(100vw - 2rem));
    height: min(34rem, calc(100vh - 6rem));
    border-radius: 0.75rem;
    overflow: hidden;
    font-size: 0.875rem;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.75rem;
    border-bottom: 1px solid var(--ca-border, #ccc);
  }
  .who {
    display: flex;
    flex-direction: column;
    flex: 1;
  }
  small {
    color: var(--ca-text-muted, #666);
  }
  .log {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .bubble {
    margin: 0;
    align-self: flex-start;
    max-width: 92%;
    padding: 0.5rem 0.7rem;
    border-radius: 0.6rem;
    background: var(--ca-surface-elevated, #f2f2f2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .bubble.mine {
    align-self: flex-end;
    background: var(--ca-brand, #7c3aed);
    color: #fff;
  }
  .actions,
  .suggestions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-top: 0.5rem;
  }
  .suggestions {
    padding: 0 0.75rem 0.5rem;
  }
  button {
    font: inherit;
    border: 1px solid var(--ca-border, #ccc);
    border-radius: 0.4rem;
    background: var(--ca-surface, #fff);
    color: inherit;
    padding: 0.35rem 0.75rem;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.6;
    cursor: default;
  }
  button.primary {
    background: var(--ca-brand, #7c3aed);
    border-color: var(--ca-brand, #7c3aed);
    color: #fff;
  }
  button.ghost {
    border: 0;
    background: transparent;
  }
  pre {
    max-height: 10rem;
    overflow: auto;
    font-size: 0.7rem;
    white-space: pre-wrap;
  }
  form {
    display: flex;
    gap: 0.4rem;
    padding: 0.6rem;
    border-top: 1px solid var(--ca-border, #ccc);
  }
  input {
    flex: 1;
    min-width: 0;
    font: inherit;
    padding: 0.4rem 0.6rem;
    border-radius: 0.4rem;
    border: 1px solid var(--ca-border, #ccc);
    background: var(--ca-surface, #fff);
    color: inherit;
  }
</style>
