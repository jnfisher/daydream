<!--
  When the working copy's players were read from the game, and the way to have them as they
  are now: someone who joined since is not in the copy. A silvermere game's players are read
  on their own, the world's edits staying as they are; another engine's come with the whole
  game (ReadAgain). Nothing for a realm edited where it is.
-->
<svelte:options css="injected" />

<script lang="ts">
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { games } from '../games';
  import ReadAgain from '../shell/ReadAgain.svelte';
  import { app, realmChanged } from '../shell/state.svelte';
  import { ago } from '../shell/time';
  import { messageOf, toast } from '../shell/toasts.svelte';

  let reading = $state(false);
  let failure = $state('');
  const c = $derived(app.current);
  const at = $derived(Date.parse(c?.players_read ?? ''));
  const edited = $derived((app.changes?.changes ?? []).filter((x) => x.nmr === 'Users').length);

  async function read() {
    reading = true;
    failure = '';
    try {
      const r = await games.readPlayers();
      app.current = r.current;
      realmChanged();
      const news = [r.added && `${r.added} new`, r.changed && `${r.changed} changed`, r.removed && `${r.removed} gone`].filter(Boolean).join(', ');
      toast(`${r.players.toLocaleString()} player${r.players === 1 ? '' : 's'} read: ${news || 'nothing new'}.`);
    } catch (e) {
      failure = messageOf(e);
    } finally {
      reading = false;
    }
  }
</script>

{#if c?.copy}
  <div class="read">
    <p>
      {#if Number.isNaN(at)}These are the players as the game had them when it was last read.{:else}Players read from the game: <b>{ago(at / 1000)}</b>.{/if}
      Anyone who joined since is not here yet.
      {#if c.kind === 'silvermere' && edited}Your edits to {edited} user{edited === 1 ? '' : 's'} give way to the game’s own; undo brings them back.{/if}
    </p>
    {#if c.kind === 'silvermere'}
      <button type="button" class="btn sm" disabled={reading} onclick={() => void read()}>
        {#if reading}<LoaderCircle size={14} class="spin" /> Reading…{:else}<RefreshCw size={14} /> Get the latest players{/if}
      </button>
    {:else}
      <ReadAgain />
    {/if}
    {#if failure}<p class="callout bad">{failure}</p>{/if}
  </div>
{/if}

<style>
  .read { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; margin-top: 12px; }
  p { margin: 0; font-size: 13px; font-weight: 600; color: var(--ink-2); }
</style>
