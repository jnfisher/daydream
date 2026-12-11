<!--
  Build mode's "New rooms" choice: what rooms dug or stamped on this map are made like. By
  default a copy of the room they are dug from (NMR's digger), which on a fresh area means a
  copy of whatever room the build started at. A builder starting an area instead digs one
  blank room, sets it up as the area should be (name, description, light, monsters), and
  makes it the seed: every room dug or stamped after copies it. When the area is done, its
  entrance room is renamed on its own.
-->
<svelte:options css="injected" />

<script lang="ts">
  import Sprout from '@lucide/svelte/icons/sprout';
  import type { Seed } from './build';
  import type { MapRoom } from './model';

  let {
    seed,
    selected,
    called,
    onseed,
  }: {
    seed: Seed;
    selected: MapRoom | null;
    /** A room for a sentence: "Dark forest 1/3500". */
    called: (n: number) => string;
    onseed: (s: Seed) => void;
  } = $props();

  // the select's value: 'from', 'blank', 'seed' (the seed room set) or 'pin' (make the selected room it)
  const value = $derived(seed === null ? 'from' : seed === 'blank' ? 'blank' : 'seed');
  const canPin = $derived(selected !== null && selected.room !== seed);

  function pick(e: Event) {
    const v = (e.currentTarget as HTMLSelectElement).value;
    if (v === 'from') onseed(null);
    else if (v === 'blank') onseed('blank');
    else if (v === 'pin' && selected) onseed(selected.room);
  }
</script>

<label class="seed glass" class:on={seed !== null} title="What new rooms dug or stamped on this map are made like">
  <Sprout size={15} />
  <span class="lead">New rooms</span>
  <select aria-label="New rooms" {value} onchange={pick}>
    <option value="from">copy the room they’re dug from</option>
    {#if typeof seed === 'number'}<option value="seed">copy {called(seed)}</option>{/if}
    {#if canPin && selected}<option value="pin">copy {called(selected.room)} (the room selected)</option>{/if}
    <option value="blank">are blank, to set up</option>
  </select>
</label>

<style>
  .seed { display: inline-flex; align-items: center; gap: 7px; min-height: 34px; padding: 0 6px 0 10px; border-radius: 12px; font-size: 13px; font-weight: 700; color: var(--ink-2); }
  .seed.on { background: var(--mint-2); color: var(--mint-ink); }
  .lead { white-space: nowrap; }
  select { max-width: 260px; min-height: 26px; font: inherit; font-weight: 700; border-radius: 8px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); padding: 0 6px; }
</style>
