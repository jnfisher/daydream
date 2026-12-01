<!--
  What a field means, behind a small (i): it opens on hover (after a moment), on a click or tap,
  and from the keyboard, and stays open while the pointer is on it, so a long note can be read.
  The field's notes are fields.json's (layouts.ts noteOf), what the game does with the value.
-->
<svelte:options css="injected" />

<script lang="ts">
  import Info from '@lucide/svelte/icons/info';
  import { Popover } from 'bits-ui';

  let { note, label, col }: { note: string; label: string; col?: string } = $props();
  let open = $state(false);
</script>

<Popover.Root bind:open>
  <Popover.Trigger class="field-help" aria-label="What {label} means" openOnHover openDelay={250} closeDelay={200}>
    <Info size={12} />
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content class="pop help-pop" side="top" align="start" sideOffset={6} collisionPadding={8} trapFocus={false} onOpenAutoFocus={(e) => e.preventDefault()}>
      <div class="help-head">{label}{#if col && col !== label}<span class="help-col">{col}</span>{/if}</div>
      <p>{note}</p>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
