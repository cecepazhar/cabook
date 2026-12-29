<script lang="ts">
  import type { HanaSprites } from './bridge';

  let { mood = 'idle', sprites, size = 48 }: {
    mood?: keyof HanaSprites;
    sprites?: HanaSprites;
    size?: number;
  } = $props();

  const frames = { idle: 4, talk: 6, done: 6 };
  let broken = $state(false);
  const sheet = $derived(sprites?.[mood]);

  $effect(() => {
    broken = false;
    if (!sheet) return;
    const probe = new Image();
    probe.onerror = () => (broken = true);
    probe.src = sheet;
  });
</script>

{#if sheet && !broken}
  <span
    class="sprite"
    data-state={mood}
    aria-hidden="true"
    style="--size: {size}px; --frames: {frames[mood]}; background-image: url('{sheet}')"
  ></span>
{:else}
  <span class="badge" data-state={mood} aria-hidden="true" style="--size: {size}px"></span>
{/if}

<style>
  /* The letter is decoration, not part of the button's name. */
  .badge::before {
    content: 'H';
  }
  .sprite,
  .badge {
    display: inline-block;
    width: var(--size);
    height: var(--size);
    flex: none;
  }
  .sprite {
    background-size: calc(var(--size) * var(--frames)) var(--size);
    image-rendering: pixelated;
    animation: play 0.9s steps(var(--frames)) infinite;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    background: var(--ca-brand, #7c3aed);
    color: #fff;
    font-weight: 700;
    font-size: calc(var(--size) * 0.5);
  }
  @keyframes play {
    to {
      background-position-x: calc(var(--size) * var(--frames) * -1);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sprite {
      animation: none;
    }
  }
</style>
