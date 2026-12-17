<!--
  Import and export › NMR database export: every record of the world in one file, as NMR's
  Export Records writes it, over the library's export (daydream_nmr::export), as `daydream
  nmr-export` writes it. Sysops keep one now and then as a backup: NMR database import brings
  it back, every table or some. It only reads the world. The .mdb needs Windows' Jet engine,
  which NMR's own import also reads; the JSON is written anywhere, and Daydream reads it.
-->
<svelte:options css="injected" />

<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type MmeInfo } from '../api';
  import { saveFile } from '../desktop';
  import { app } from '../shell/state.svelte';
  import { messageOf } from '../shell/toasts.svelte';
  import { exportName } from './nmr';
  import Seg from './Seg.svelte';
  import Tally from './Tally.svelte';
  import Transfer from './Transfer.svelte';

  type Result = { tables: { name: string; rows: number }[] } | { file: string };

  let info = $state.raw<MmeInfo | null>(null);
  let failed = $state('');
  let format = $state<'mdb' | 'json'>('json');
  /** Keep room cash and floor items, shop stock and kill timers, so a restore puts them back too. */
  let keep = $state(true);

  onMount(() => {
    api
      .mmeInfo()
      .then((i) => {
        info = i;
        if (i.jet) format = 'mdb';
      })
      .catch((e) => (failed = messageOf(e)));
  });

  const name = $derived(exportName(app.current?.label ?? '', new Date(), format));

  async function run(dry: boolean): Promise<Result> {
    if (dry) return api.nmrSummary(keep);
    const file = name;
    await saveFile(await api.nmrFile(keep, format), file);
    return { file };
  }

  const rows = (r: Result) => ('tables' in r ? r.tables.reduce((n, t) => n + t.rows, 0) : 0);
</script>

{#if failed}
  <p class="bad">{failed}</p>
{:else if !info}
  <p class="faint">Loading…</p>
{:else}
  <div class="ws-form">
    <p class="hint">
      A copy of every record in the world: items, monsters, spells, shops, races, classes, rooms, actions, messages and text blocks, with the edits you
      have not published yet. Keep one now and then. If something goes wrong, <a href="#/workshop/nmr">NMR database import</a> brings it back, all of
      it or just the tables and records you pick.
    </p>

    {#if info.jet}
      <div class="row">
        <span class="lbl">File</span>
        <Seg
          label="File"
          options={[
            ['mdb', '.mdb (NMR and Access open it)'],
            ['json', '.json'],
          ]}
          bind:value={format}
        />
      </div>
    {/if}

    <label class="check">
      <input type="checkbox" bind:checked={keep} /> Keep the running game's state (room cash and floor items, shop stock, kill timers), so bringing the
      copy back puts them back too. NMR's export leaves them out.
    </label>

    {#if !info.jet}
      <p class="hint">
        The copy comes as JSON, which Daydream brings back on any machine. A .mdb for NMR or Access needs Windows' Jet engine: on Windows, Daydream
        offers that too.
      </p>
    {/if}
  </div>

  <Transfer
    {run}
    key={JSON.stringify([keep, format])}
    way="read"
    verb="Download {name}"
    act={() => `Download ${name}`}
    done={(r: Result) => ('file' in r ? `Saved ${r.file}.` : 'Done.')}
  >
    {#snippet result(r, dry)}
      {#if 'tables' in r}
        <p class="said">{dry ? 'The copy would hold' : 'The copy holds'} {rows(r).toLocaleString()} records in {r.tables.length} tables.</p>
        <Tally heads={['Table', 'Records']} rows={r.tables.map((t) => [t.name, t.rows])} />
      {:else}
        <p class="said">Keep it somewhere safe. NMR database import brings it back.</p>
      {/if}
    {/snippet}
  </Transfer>
{/if}

<style>
  .ws-form { display: flex; flex-direction: column; gap: 12px; }
  .row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .lbl { font: 800 12.5px var(--font-ui); color: var(--ink-2); min-width: 9.5em; }
  .check { display: inline-flex; align-items: flex-start; gap: 6px; font-weight: 700; font-size: 13px; max-width: 85ch; }
  .check input { flex: none; margin-top: 2px; }
  .hint { margin: 0; font-size: 12.5px; font-weight: 700; color: var(--ink-3); max-width: 80ch; }
  .said { margin: 0; font-weight: 700; color: var(--ink-2); }
  .bad { color: var(--bad); font-weight: 700; font-size: 12.5px; }
  @media (max-width: 560px) {
    .lbl { flex-basis: 100%; }
  }
</style>
