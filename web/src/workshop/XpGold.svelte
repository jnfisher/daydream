<!--
  Most used › Experience and gold: the world's whole economy turned up or down by one factor,
  one dial at a time: what monsters and quests give, what it takes to level, the coins
  monsters carry and what items cost. Each dial is one Workshop run over one table (quests'
  numbers are read out of the text block scripts), previewed, then one step of the history.
  Scale a field is the same thing for any number of any table.
-->
<svelte:options css="injected" />

<script lang="ts">
  import { api } from '../api';
  import { app } from '../shell/state.svelte';
  import Run from './Run.svelte';

  interface Dial {
    id: string;
    name: string;
    about: string;
    table: string;
    /** The run's action, given the factor. */
    action: (f: number) => Record<string, unknown>;
    /** A second table the run needs. */
    also?: string;
    /** Its own run (Experience to level): the classes' and races' EXP % together, so the
     * experience a level takes scales by the factor. The EXP % adds to 100 (a level takes the
     * base times 100 + race + class percent), so multiplying the EXP % alone would barely move
     * it, and a class at 0 not at all. */
    whole?: boolean;
    /** What the toast calls the records. */
    one: string;
    many: string;
  }

  const COINS = ['Runic', 'Platinum', 'Gold', 'Silver', 'Copper'];
  const mul = (columns: string[]) => (f: number) => ({ kind: 'math', columns, op: 'mul', value: f, limit: null });
  const script = (keyword: string) => (f: number) => ({ kind: 'script', keyword, op: 'mul', value: f, limit: null });

  const DIALS: Dial[] = [
    { id: 'monster-exp', name: 'Experience from monsters', about: 'Each monster’s Experience. It gives that times its Exp Multiplier.', table: 'Monsters', action: mul(['Experience']), one: 'monster', many: 'monsters' },
    { id: 'quest-exp', name: 'Experience from quests', about: 'Every addexp in the text block scripts: what quests, talk and room commands give.', table: 'Textblocks', action: script('addexp'), one: 'text block part', many: 'text block parts' },
    { id: 'exp-to-level', name: 'Experience to level', about: 'What every level takes, for every class and race: ×0.5 halves it. Changes each class’s and race’s EXP %.', table: 'Classes', also: 'Races', action: () => ({}), whole: true, one: 'class and race', many: 'classes and races' },
    { id: 'monster-coins', name: 'Coins monsters carry', about: 'The runic, platinum, gold, silver and copper each monster drops.', table: 'Monsters', action: mul(COINS), one: 'monster', many: 'monsters' },
    { id: 'quest-coins', name: 'Coins from quests', about: 'Every givecoins in the text block scripts.', table: 'Textblocks', action: script('givecoins'), one: 'text block part', many: 'text block parts' },
    { id: 'item-cost', name: 'What items cost', about: 'Each item’s Cost, which shops sell it for (before their markup) and buy it back from.', table: 'Items', action: mul(['Cost']), one: 'item', many: 'items' },
  ];
  const CHIPS = [0.5, 1.5, 2, 3];

  let dial = $state('monster-exp');
  let factor = $state<number | null>(2);

  const d = $derived(DIALS.find((x) => x.id === dial) ?? DIALS[0]!);
  const has = (t: string) => app.tables.some((x) => x.name === t);
  const f = $derived(typeof factor === 'number' && Number.isFinite(factor) ? factor : NaN);
  const blocked = $derived(!has(d.table) || (d.also && !has(d.also)) ? 'The world has no such table.' : !(f > 0) ? 'Give a factor above 0: 2 doubles, 0.5 halves.' : '');
  const body = $derived({ table: d.table, action: d.action(f), range: null, only_if: [] });
  const label = $derived(`${d.name} × ${f}`);
</script>

<div class="ws-form">
  <div class="dials" role="radiogroup" aria-label="What to scale">
    {#each DIALS.filter((x) => has(x.table)) as x (x.id)}
      <button type="button" role="radio" aria-checked={dial === x.id} class="dial" class:on={dial === x.id} onclick={() => (dial = x.id)}>
        <b>{x.name}</b>
        <span>{x.about}</span>
      </button>
    {/each}
  </div>

  <div class="row">
    <span class="lbl">Times</span>
    <input class="num factor" type="number" min="0.01" step="0.05" aria-label="Factor" bind:value={factor} />
    <input class="slide" type="range" min="0.25" max="4" step="0.25" aria-label="Factor" bind:value={factor} />
    {#each CHIPS as c (c)}
      <button type="button" class="btn sm" class:on={f === c} onclick={() => (factor = c)}>×{c}</button>
    {/each}
  </div>
  <p class="hint">
    Values are rounded halves to even and held inside what each field can store.
    For one table, a run of records or a cap, use <a href="#/workshop/scale">Scale a field</a>.
  </p>
</div>

<Run run={(dry) => (d.whole ? api.expToLevel(f, dry, label) : api.modify(body, dry, label))} key={JSON.stringify({ id: d.id, f, body })} {blocked} done={(n) => `${d.name}: scaled ×${f} on ${n.toLocaleString()} ${n === 1 ? d.one : d.many}.`} />

<style>
  .ws-form { display: flex; flex-direction: column; gap: 12px; }
  .dials { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 8px; }
  .dial { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; text-align: left; padding: 10px 12px; border-radius: 14px; border: 1px solid var(--line); background: var(--surface); color: var(--ink); box-shadow: none; min-height: 0; height: auto; white-space: normal; }
  .dial:hover:not(.on) { background: var(--surface-2); }
  .dial.on { background: var(--butter-2); border-color: var(--outline); box-shadow: 0 2px 0 var(--shadow); }
  .dial b { font: 600 14.5px/1.2 var(--font-display); }
  .dial span { font-size: 12px; font-weight: 600; color: var(--ink-2); line-height: 1.35; }
  .row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .lbl { font: 800 12.5px var(--font-ui); color: var(--ink-2); min-width: 7.5em; }
  .num { width: 6.5em; font-family: var(--font-mono); }
  .factor { font-size: 16px; font-weight: 700; }
  .slide { width: min(220px, 100%); accent-color: var(--lilac-ink); padding: 0; border: 0; background: none; }
  .btn.on { background: var(--lilac-2); color: var(--lilac-ink); border-color: var(--outline); }
  .hint { margin: 0; font-size: 12.5px; font-weight: 700; color: var(--ink-3); max-width: 70ch; }
</style>
