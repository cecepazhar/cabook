<script lang="ts">
  import type { Block } from '$lib/cabook/types';
  import { tx } from '$lib/cabook/text';

  let { block }: { block: Block } = $props();
</script>

<p class="m-0 whitespace-pre-line">{tx(block.body)}</p>
