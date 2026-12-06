<!--
  The rooms that read like this one: a room's description is its own seven lines, and rooms
  share one only by holding the same words. This says how many other rooms of its map read the
  same, and changes the description on all of them at once (one save, one undo); the text above
  changes this room alone. The room card and the card beside the map both show it.
-->
<svelte:options css="injected" />

<script lang="ts">
  import { api } from '../api';
  import { DESC_COLUMNS, DESC_LINE_MAX, descLines, descProblem, descText } from '../desc';
  import { realmChanged, undo } from '../shell/state.svelte';
  import { messageOf, toast } from '../shell/toasts.svelte';
  import { sfx } from '../shell/prefs.svelte';

  let {
    map,
    room,
    version = 0,
    edited = false,
    alone = true,
  }: {
    map: number;
    room: number;
    /** Bumped by every write, so the rooms are found again. */
    version?: number;
    /** Whether the card holds unsaved changes to this room's description. */
    edited?: boolean;
    /** Whether the card edits this room's own text above (the full page) or not (the card beside the map). */
    alone?: boolean;
  } = $props();

  let got = $state<{ lines: string[]; rooms: number[] } | null>(null);
  let error = $state('');
  let editing = $state(false);
  let text = $state('');
  let writing = $state(false);

  $effect(() => {
    const [m, r] = [map, room];
    void version;
    let gone = false;
    error = '';
    api
      .roomLook(m, r)
      .then((l) => {
        if (!gone) got = l;
      })
      .catch((e) => {
        if (!gone) error = messageOf(e);
      });
    return () => (gone = true);
  });
  // another room: its own description
  $effect(() => {
    void map;
    void room;
    editing = false;
  });

  const others = $derived(got?.rooms.length ?? 0);
  const all = $derived(others + 1);
  const problem = $derived(editing ? descProblem(text) : '');

  function start() {
    if (!got) return;
    text = descText(got.lines);
    editing = true;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!got || problem || writing) return;
    const lines = descLines(text);
    const rooms = [room, ...got.rooms];
    writing = true;
    try {
      const out = await api.mapSet({ map, rooms, values: DESC_COLUMNS.map((c, i): [string, string] => [c, lines[i]!]), what: 'Description' });
      sfx('pop');
      editing = false;
      const n = out.records;
      toast(n ? `Changed the description of ${n.toLocaleString()} room${n === 1 ? '' : 's'} on map ${map}` : 'They read that way already', {
        action: n ? 'Undo' : undefined,
        onAction: () => void undo(),
      });
      realmChanged();
    } catch (err) {
      sfx('nope');
      toast(messageOf(err), { kind: 'error' });
    } finally {
      writing = false;
    }
  }
</script>

{#if error}
  <p class="faint">{error}</p>
{:else if got && others > 0}
  <div class="same">
    {#if !editing}
      <p>
        <b>{others.toLocaleString()} other room{others === 1 ? '' : 's'}</b> on map {map} read{others === 1 ? 's' : ''} the same, word for word.
        {alone ? 'The text above changes this room alone.' : ''}
      </p>
      {#if edited}
        <p class="faint">Save or undo your change above before changing them all.</p>
      {:else}
        <button type="button" class="btn sm" onclick={start}>Change all {all.toLocaleString()} together</button>
      {/if}
    {:else}
      <form onsubmit={save}>
        <!-- svelte-ignore a11y_autofocus -->
        <textarea bind:value={text} rows={DESC_COLUMNS.length} cols={DESC_LINE_MAX} spellcheck="true" aria-label="The description of all {all} rooms" autofocus></textarea>
        {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
        <div class="acts">
          <button type="submit" class="btn sm primary" disabled={!!problem || writing}>{writing ? 'Saving…' : `Save on all ${all.toLocaleString()} rooms`}</button>
          <button type="button" class="btn sm ghost" onclick={() => (editing = false)}>Cancel</button>
        </div>
      </form>
    {/if}
  </div>
{/if}

<style>
  .same { display: grid; gap: 6px; margin-top: 8px; font-size: 13px; }
  .same p { margin: 0; line-height: 1.4; }
  .same .btn { justify-self: start; }
  textarea { width: 100%; resize: vertical; font: 12px/1.4 var(--font-mono); white-space: pre; overflow-x: auto; }
  .problem { color: var(--bad, #c0245e); font-weight: 700; font-size: 12px; }
  .acts { display: flex; gap: 6px; margin-top: 6px; }
</style>
