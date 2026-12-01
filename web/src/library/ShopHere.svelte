<!--
  The shop a room is: its name, kind, prices and who it serves, and what it sells, at the top
  of the room's card, with a way into the shop's own card. It follows the room's Shop number
  as it is edited, and reads the shop again after every save.
-->
<svelte:options css="injected" />

<script lang="ts">
  import Store from '@lucide/svelte/icons/store';
  import { api, type Cell } from '../api';
  import { ROOM_TYPE, SHOP_TYPE } from '../layouts';
  import { recordHref } from '../shell/routes';
  import { messageOf } from '../shell/toasts.svelte';
  import type { Draft } from './draft.svelte';
  import { nameOf } from './names.svelte';
  import RefChip from './RefChip.svelte';

  let { draft, version }: { draft: Draft; version: number } = $props();

  const num = (v: unknown) => Number(v) || 0;
  const shop = $derived(num(draft.get('Shop Number')));

  let values = $state<Record<string, Cell> | null | undefined>(undefined);
  let error = $state('');
  $effect(() => {
    const n = shop;
    void version;
    let gone = false;
    error = '';
    values = undefined;
    if (n <= 0) return;
    api
      .rowIfAny('Shops', [n])
      .then((r) => {
        if (!gone) values = r.values;
      })
      .catch((e) => {
        if (!gone) error = messageOf(e);
      });
    return () => (gone = true);
  });

  const get = (col: string) => values?.[col] ?? null;
  const kind = $derived(SHOP_TYPE[num(get('Type'))] ?? `type ${num(get('Type'))}`);
  const levels = $derived.by(() => {
    const [lo, hi] = [num(get('Min Lvl')), num(get('Max Lvl'))];
    if (lo > 0 && hi > 0) return `levels ${lo} to ${hi}`;
    if (lo > 0) return `level ${lo} and up`;
    if (hi > 0) return `up to level ${hi}`;
    return '';
  });
  const article = $derived(/^[aeiou]/i.test(kind) ? 'an' : 'a');
  const markup = $derived(num(get('MarkUp')));
  const cls = $derived(num(get('Class Limit')));
  /** What it sells, in its slots' order: the item, and how many it keeps and holds at most. */
  const stock = $derived(
    Array.from({ length: 20 }, (_, i) => ({ item: num(get(`Item ${i}`)), normal: num(get(`Normal ${i}`)), max: num(get(`Max ${i}`)) })).filter((s) => s.item > 0),
  );
  const name = $derived(nameOf('Shops', [shop]));
  /** The game opens a room's shop only when the room's Type is Shop. */
  const roomType = $derived(num(draft.get('Type')));
</script>

<div class="shop-here">
  <div class="top">
    <RefChip table="Shops" key={[shop]} />
    <a class="btn sm" href={recordHref('Shops', [shop])} title="Open shop {shop}'s own card, to change what it sells"><Store size={14} /> Open the shop</a>
  </div>
  {#if roomType !== 1}
    <p class="warn">The room's type is {ROOM_TYPE[roomType] ?? roomType}, not Shop, so players here do not see this shop.</p>
  {/if}
  {#if error}
    <p class="faint">{error}</p>
  {:else if values === undefined}
    <p class="faint">Reading the shop…</p>
  {:else if values === null}
    <p class="bad">There is no shop {shop}: players here find nothing to buy. Set the room's Shop to a shop the world has.</p>
  {:else}
    <p class="says">
      {name ? `${name} is ` : 'It is '}{article} {kind.toLowerCase()} shop{markup ? `, with a ${markup}% markup` : ''}{levels ? `, for ${levels}` : ''}{cls ? ',' : '.'}
      {#if cls}<span class="only">only for <RefChip table="Classes" key={[cls]} compact />.</span>{/if}
    </p>
    {#if stock.length}
      <ul class="stock" aria-label="What it sells">
        {#each stock as s, i (i)}
          <li>
            <RefChip table="Items" key={[s.item]} compact />
            <span class="qty" title="It keeps {s.normal} in stock, and holds {s.max} at most">{s.normal}{s.max !== s.normal ? ` of ${s.max}` : ''}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="faint">It sells no items.</p>
    {/if}
  {/if}
</div>

<style>
  .shop-here { display: grid; gap: 10px; }
  .top { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; justify-content: space-between; }
  .says { margin: 0; }
  .only { display: inline-flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .bad { margin: 0; color: var(--bad); font-weight: 700; }
  .faint { margin: 0; }
  .warn { margin: 0; color: var(--warn); font-weight: 700; }
  .stock { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 6px; }
  .stock li { display: inline-flex; gap: 4px; align-items: center; min-width: 0; }
  .qty { font: 600 12px/1 var(--font-mono); color: var(--ink-2); }
</style>
