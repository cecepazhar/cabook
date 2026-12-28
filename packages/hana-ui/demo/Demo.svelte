<script lang="ts">
  import { HanaWidget, type HanaBridge } from '../src';

  let open = $state(true);
  let written = $state<string[]>([]);

  // A pretend host: every sentence becomes a proposal to write it down.
  const waiting = new Map<string, string>();
  let next = 0;
  const bridge: HanaBridge = {
    async ask(text) {
      const id = String(++next);
      waiting.set(id, text);
      return { kind: 'proposal', id, message: `Catat "${text}"?` };
    },
    async confirm(id) {
      written.push(waiting.get(id) ?? '');
      return { kind: 'done', id, message: 'Tersimpan.' };
    },
    async cancel(id) {
      waiting.delete(id);
    },
    async undo(id) {
      written = written.filter((line) => line !== waiting.get(id));
      return { kind: 'say', message: 'Dibatalkan.' };
    },
    async consent() {},
  };
</script>

<h1>Demo Hana (jembatan tiruan)</h1>
<p>Catatan tersimpan:</p>
<ul>
  {#each written as line, i (i)}
    <li>{line}</li>
  {/each}
</ul>
<HanaWidget {bridge} {open} ontoggle={() => (open = !open)} suggestions={['beli kurma', 'siapkan sahur']} />
