<!--
  What a room spawns, in words: the monsters its Mon Type, Min Index and Max Index pick from
  (each a link to its record, with how likely one spawn is to be it and its own limits), how
  the room fills (a lair at once, a normal room now and then), and what holds it back: Max
  Regen, the wait after a kill, a control room's cap. As the game does it (silvermere's
  monsters/generate.rs and spawn_pass.rs, silvermere-rules spawn.rs: MajorMUD 1.11p).
  The room card's "What spawns here" and the inspector beside the map both show it.
-->
<svelte:options css="injected" />

<script lang="ts">
  import { api, type RoomSpawns, type SpawnMonster } from '../api';
  import { MONSTER_GROUP, ROOM_TYPE } from '../layouts';
  import { inspect } from '../shell/state.svelte';
  import { messageOf } from '../shell/toasts.svelte';
  import FieldHelp from './FieldHelp.svelte';

  let {
    map,
    room,
    version = 0,
    edited = false,
  }: {
    map: number;
    room: number;
    /** Bumped by every write, so the room is read again. */
    version?: number;
    /** Whether the card holds unsaved changes to the spawn fields (this shows the saved room). */
    edited?: boolean;
  } = $props();

  let got = $state<RoomSpawns | null>(null);
  let error = $state('');

  $effect(() => {
    const [m, r] = [map, room];
    void version;
    let gone = false;
    error = '';
    api
      .roomSpawns(m, r)
      .then((s) => {
        if (!gone) got = s;
      })
      .catch((e) => {
        if (!gone) error = messageOf(e);
      });
    return () => (gone = true);
  });

  const n = (v: number) => v.toLocaleString();
  const plural = (v: number, one: string, many: string) => `${n(v)} ${v === 1 ? one : many}`;
  /** The group's name with its number (NMR's "Group 1" is Mon Type 6, so the name alone misleads). */
  const groupName = (g: number) => (MONSTER_GROUP[g] ? `${MONSTER_GROUP[g]} (${g})` : `group ${g}`);
  const pct = (c: number) => (c >= 0.995 ? '100%' : c < 0.001 ? 'under 0.1%' : `${(c * 100).toFixed(c < 0.1 ? 1 : 0)}%`);
  const range = (s: RoomSpawns) =>
    s.min === 0 ? `index ${s.max} or lower` : s.min === s.max ? `index ${s.min}` : `index ${s.min} to ${s.max}`;
  const hours = (h: number) => (h === 1 ? 'an hour' : `${h} hours`);

  /** A monster's own limits, in words. */
  function limits(m: SpawnMonster): string {
    if (m.limit === 1) return m.regen_hours ? `One of a kind: back about ${hours(m.regen_hours)} after it is killed` : 'One of a kind: back as soon as it is killed';
    if (m.limit > 1) return `At most ${n(m.limit)} alive in the game`;
    return '';
  }

  /** At its Game Limit by the game's own count: it spawns nothing until one is killed. */
  const held = (m: SpawnMonster) => m.limit > 0 && m.active >= m.limit;
  function heldNote(m: SpawnMonster): string {
    return `The game counts ${n(m.active)} of it alive (Active) against a Game Limit of ${n(m.limit)}, so it spawns nothing until one is killed. If none is in the game, the count came with a copy of another monster: set its Active to 0 and publish (a running silvermere takes it at its next restart).`;
  }

  /** A one-of-a-kind monster's last kill, read as the game's clock wrote it (no time zone). */
  const killedAt = (m: SpawnMonster) => (m.limit === 1 && m.regen_hours > 0 && m.killed ? new Date(`${m.killed}:00Z`) : null);
  const when = (d: Date) => d.toLocaleString(undefined, { timeZone: 'UTC', dateStyle: 'medium', timeStyle: 'short' });
  /** When a killed one-of-a-kind monster comes back: its Regen Time after the kill (give or take an eighth). */
  function waitNote(m: SpawnMonster): string {
    const at = killedAt(m);
    if (!at || Number.isNaN(at.getTime())) return '';
    const back = new Date(at.getTime() + m.regen_hours * 3_600_000);
    return `Last killed ${when(at)} (the game's clock). With a Game Limit of 1 and a Regen Time of ${hours(m.regen_hours)}, it comes back around ${when(back)}, not before. To bring it sooner, lower its Regen Time, or set its Date Killed and Time Killed to 0, and publish.`;
  }

  /** How the room fills, in a sentence, or why nothing comes. */
  const how = $derived.by(() => {
    const s = got;
    if (!s) return '';
    const type = ROOM_TYPE[s.type] ?? `type ${s.type}`;
    if (s.type > 3) return `A ${type} room never spawns monsters.`;
    if (s.regen <= 0) return 'Max Regen is 0, so no monster spawns here.';
    if (s.max === 0) return 'Max Index is 0, so no monster spawns here (the game needs one to pick from the group).';
    const from = `from ${groupName(s.group)}, ${range(s)}`;
    const upTo = plural(s.regen, 'monster', 'monsters');
    if (s.type === 3) return `A lair: it is full when the game starts, and whenever a player is in it or next to it, it fills up to ${upTo} at once, ${from}.`;
    if (s.type === 2) return `An arena: while the players here outnumber the monsters, one comes almost every time the game looks (90%, every 5 seconds), up to ${upTo}, ${from}.`;
    if (s.type === 1) return `A shop room: it fills up to ${upTo} when the game starts, and not again after, ${from}.`;
    return `While the players here outnumber the monsters, one comes now and then (5% every 5 seconds), up to ${upTo}, ${from}.`;
  });

  const wait = $derived(got ? (got.delay > 0 ? `After a monster is killed here, nothing new comes for ${plural(got.delay, 'minute', 'minutes')}.` : "After a monster is killed here, nothing new comes for the game's default wait (Delay is 0).") : '');

  const HOW_PICKED =
    'Each time the room spawns, the game walks these monsters in number order: it takes the first, then each later one replaces it on a roll of 1 to 29 of 99, and a roll of 99 stops the walk. So the last ones by number come up most, and the first keeps what the rest leave it. A pick that lands on a monster at its Game Limit, or one of a kind still waiting to come back, spawns nothing that time.';
</script>

{#if error}
  <p class="faint">{error}</p>
{:else if !got}
  <p class="faint">Reading the room…</p>
{:else}
  <div class="rspawns">
    {#if edited}<p class="faint note">As saved: save the card to see your changes here.</p>{/if}
    {#if got.perm}
      <p class="perm">
        Always here:
        <button type="button" class="link" onclick={() => inspect({ table: 'Monsters', key: [got!.perm!.number], name: got!.perm!.name })}>{got.perm.name || `monster ${got.perm.number}`}</button>
        <span class="faint">(Perm NPC), made again whenever it is not alive and a player comes in.</span>
      </p>
      {#if held(got.perm)}<p class="empty held">{heldNote(got.perm)}</p>{/if}
      {#if waitNote(got.perm)}<p class="empty held">{waitNote(got.perm)}</p>{/if}
    {/if}
    {#if got.type <= 3 && (got.max > 0 || got.regen > 0 || got.type === 3)}
      <dl class="facts" role="group" aria-label="Spawn fields">
        <div class:zero={got.regen <= 0}><dt>Max Regen</dt><dd class="num">{n(got.regen)}</dd></div>
        <div><dt>Group</dt><dd>{groupName(got.group)}</dd></div>
        <div class:zero={got.max === 0}><dt>Index</dt><dd class="num">{got.min === got.max ? got.min : `${got.min}–${got.max}`}</dd></div>
        <div><dt>Delay</dt><dd>{got.delay > 0 ? `${n(got.delay)} min` : 'default'}</dd></div>
      </dl>
    {/if}
    {#if got.max > 0 || got.regen > 0 || got.type === 3}
      <p class="how">{how}</p>
    {/if}
    {#if got.pool.length}
      <table class="pool" aria-label="What spawns here">
        <thead>
          <tr>
            <th scope="col">Monster</th>
            <th scope="col" class="r">Index</th>
            <th scope="col" class="r">Chance <FieldHelp note={HOW_PICKED} label="Chance per spawn" /></th>
          </tr>
        </thead>
        <tbody>
          {#each got.pool as m (m.number)}
            {@const lim = limits(m)}
            <tr>
              <td>
                <button type="button" class="link" onclick={() => inspect({ table: 'Monsters', key: [m.number], name: m.name })}>{m.name || `monster ${m.number}`}</button>
                <span class="no">#{m.number}</span>
                {#if lim}<span class="lim">{lim}</span>{/if}
                {#if held(m)}<span class="lim warn">{heldNote(m)}</span>{/if}
                {#if waitNote(m)}<span class="lim warn">{waitNote(m)}</span>{/if}
              </td>
              <td class="r num">{m.index}</td>
              <td class="r">
                <span class="bar" aria-hidden="true"><span style:width="{Math.max(2, (m.chance ?? 0) * 100)}%"></span></span>
                <span class="num">{pct(m.chance ?? 0)}</span>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if got.spawns}
      <p class="empty">No monster of {groupName(got.group)} has {range(got)}, so nothing spawns here.</p>
    {/if}
    {#if got.spawns}
      <ul class="rules">
        <li>{wait}</li>
        {#if got.control && got.control.room !== room}
          <li>
            Its spawns count toward the cap of
            <button type="button" class="link" onclick={() => inspect({ table: 'Rooms', key: [map, got!.control!.room], name: got!.control!.name })}>{got.control.name || `room ${got.control.room}`}</button>
            (Control Room {map}/{got.control.room}): {got.control.max_area > 0 ? `at most ${plural(got.control.max_area, 'monster', 'monsters')}` : 'its Max Area is 0, so none'} across the rooms it controls.
          </li>
        {/if}
      </ul>
    {/if}
    {#if got.controls}
      <p class="ctl">
        A control room: {got.max_area > 0 ? `at most ${plural(got.max_area, 'monster', 'monsters')} spawn` : 'with Max Area 0, nothing spawns'} across the {plural(got.controls, 'room', 'rooms')} of map {map} that name it as their Control Room.
      </p>
    {/if}
    {#if !got.perm && !got.spawns && !got.controls && got.max === 0 && got.regen === 0 && got.type !== 3}
      <p class="faint">Nothing spawns here.</p>
    {/if}
  </div>
{/if}

<style>
  .rspawns { display: grid; gap: 8px; min-width: 0; font-size: 13px; }
  .rspawns p { margin: 0; line-height: 1.45; }
  .how, .perm, .ctl { font-weight: 700; }
  .note { font-size: 12px; }
  .facts { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; }
  .facts div { display: grid; gap: 1px; padding: 4px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
  .facts dt { font-size: 10.5px; font-weight: 800; color: var(--ink-3); text-transform: uppercase; letter-spacing: 0.04em; }
  .facts dd { margin: 0; font-weight: 800; font-size: 13px; }
  .facts .zero dd { color: var(--warn); }
  .pool { width: 100%; border-collapse: collapse; font-size: 13px; }
  .pool th, .pool td { text-align: left; padding: 5px 6px; border-bottom: 1px solid var(--line); vertical-align: top; }
  .pool thead th { color: var(--ink-3); font-weight: 800; font-size: 11.5px; white-space: nowrap; }
  .pool .r { text-align: right; white-space: nowrap; }
  .pool td:first-child { font-weight: 700; }
  .no { margin-left: 4px; font: 600 11px var(--font-mono); color: var(--ink-3); }
  .lim { display: block; font-size: 11.5px; font-weight: 600; color: var(--ink-3); }
  .num { font: 700 12px var(--font-mono); }
  .bar { display: inline-block; width: 3.2rem; height: 8px; margin-right: 6px; border-radius: 4px; background: var(--surface-2); vertical-align: middle; overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--mint); border-radius: 4px; }
  .link { border: 0; background: none; padding: 0; min-height: 0; box-shadow: none; font: inherit; color: var(--link); cursor: pointer; text-align: left; }
  .link:hover:not(:disabled) { background: none; text-decoration: underline; }
  .rules { margin: 0; padding-left: 18px; display: grid; gap: 3px; color: var(--ink-2); font-weight: 600; line-height: 1.45; }
  .empty { font-weight: 700; color: var(--warn); }
  .lim.warn { color: var(--warn); }
  @container (max-width: 360px) {
    .bar { display: none; }
  }
</style>
