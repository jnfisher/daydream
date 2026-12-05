<!--
  Reading the open game again into its working copy: asked first (what is waiting to be
  published is set aside as `.previous`), then the page starts again on the new copy. For a
  silvermere game this brings its players too, and works while silvermere runs. In the
  world menu (WorldPill) and on an empty Players page (Roster).
-->
<svelte:options css="injected" />

<script lang="ts">
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { games } from '../games';
  import { app } from './state.svelte';

  /** `menu`: a menu item; `button`: a button. */
  let { look = 'button', confirming = $bindable(false) }: { look?: 'menu' | 'button'; confirming?: boolean } = $props();

  let reading = $state(false);
  let failure = $state('');
  const c = $derived(app.current);
  const name = $derived(c?.label ?? 'the game');
  const waiting = $derived(app.changes?.changes.length ?? 0);
  const silvermere = $derived(c?.kind === 'silvermere');

  async function read() {
    if (!c?.id) return;
    reading = true;
    failure = '';
    try {
      await games.open({ id: c.id, refresh: true });
      // the copy is new: the page starts again on it
      location.reload();
    } catch (e) {
      failure = e instanceof Error ? e.message : String(e);
      reading = false;
    }
  }
</script>

{#if c?.copy && c.id}
  {#if confirming}
    <div class="confirm" class:menu={look === 'menu'} role="group" aria-label="Read the game again">
      <p>
        Replace the working copy with {name} as it is now{silvermere ? ', its players too' : ''}?
        {#if waiting}The {waiting} change{waiting === 1 ? '' : 's'} not yet published {waiting === 1 ? 'is' : 'are'} set aside beside it, as <code>.previous</code>.{/if}
      </p>
      <div class="acts">
        <button type="button" class="btn sm primary sticker" disabled={reading} onclick={() => void read()}>
          {#if reading}<LoaderCircle size={14} class="spin" />Reading…{:else}Read it again{/if}
        </button>
        <button type="button" class="btn sm ghost" disabled={reading} onclick={() => ((confirming = false), (failure = ''))}>Keep my copy</button>
      </div>
      {#if failure}<p class="callout bad">{failure}</p>{/if}
    </div>
  {:else if look === 'menu'}
    <button type="button" class="menu-item" onclick={() => (confirming = true)}>
      <RefreshCw size={16} /><span>Read the game again…<span class="sub">{silvermere ? 'Its world and players as they are now, even while it runs' : 'Its world as it is now, into the working copy'}</span></span>
    </button>
  {:else}
    <button type="button" class="btn" onclick={() => (confirming = true)}><RefreshCw size={16} /> Read the game again</button>
  {/if}
{/if}

<style>
  .confirm { display: flex; flex-direction: column; gap: 8px; max-width: 60ch; }
  .confirm.menu { padding: 6px 10px 8px; }
  .confirm p { margin: 0; font-size: 12.5px; font-weight: 600; color: var(--ink-2); }
  .acts { display: flex; gap: 6px; flex-wrap: wrap; }
  .callout { margin: 0; }
</style>
