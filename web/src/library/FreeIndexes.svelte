<!--
  A monster group's free indexes: the Index numbers no monster of it has, and the first one, to
  give a new monster its own place in the group (NMR builders kept a list for this by hand). On a
  monster's card, Use puts the first free one in its Index field.
-->
<svelte:options css="injected" />

<script lang="ts">
  import { freeIndexes, INDEX_MAX, runSaid } from './indexes';

  let {
    used,
    group,
    current = null,
    onpick,
  }: {
    /** The indexes the group's monsters have (leave out the monster being edited). */
    used: number[];
    /** The group, for sentences: "Lair (Mon Type 1)". */
    group: string;
    /** The monster's own index, when it is being edited. */
    current?: number | null;
    /** Sets the monster's Index. */
    onpick?: (ix: number) => void;
  } = $props();

  const SHOWN = 12;
  const free = $derived(freeIndexes(used));
  const shared = $derived(current !== null && current > 0 && used.includes(current));
</script>

<div class="free" aria-label="Free indexes in {group}">
  <span class="lead">Free indexes</span>
  {#each free.gaps.slice(0, SHOWN) as g (g[0])}<span class="run">{runSaid(g)}</span>{/each}
  {#if free.gaps.length > SHOWN}<span class="faint">+{free.gaps.length - SHOWN} more gaps</span>{/if}
  {#if free.above <= INDEX_MAX}<span class="run up">{free.above} and up</span>{/if}
  {#if onpick && current !== free.next}
    <button type="button" class="btn sm use" onclick={() => onpick(free.next)} title="Put {free.next} in Index: the first index no monster of {group} has">Use {free.next}</button>
  {/if}
  {#if shared}<span class="note">Index {current} is shared: rooms that pick it can spawn either monster.</span>{/if}
</div>

<style>
  .free { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; font-size: 12px; font-weight: 700; }
  .lead { color: var(--ink-2); margin-right: 2px; }
  .run { display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border-radius: 999px; background: var(--mint-2); color: var(--mint-ink); font: 800 12px var(--font-mono); }
  .run.up { background: var(--sky-2); color: var(--sky-ink); }
  .use { height: 24px; min-height: 0; font-size: 12px; }
  .note { flex-basis: 100%; color: var(--ink-3); font-weight: 600; }
</style>
