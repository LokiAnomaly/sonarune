<script lang="ts">
  import { onMount } from "svelte";
  import { m } from "#lib/paraglide/messages.js";
  import { library } from "#lib/state/library.svelte.js";

  // Re-tick so the "synced X ago" label ages without a new sync event.
  let now = $state(Date.now());
  onMount(() => {
    const t = setInterval(() => (now = Date.now()), 20_000);
    return () => clearInterval(t);
  });

  const label = $derived.by(() => {
    if (library.syncing) return m.sync_syncing();
    const at = library.lastSyncedAt;
    if (at === null) return null;
    const mins = Math.floor(Math.max(0, now - at) / 60_000);
    if (mins < 1) return m.sync_now();
    if (mins < 60) return m.sync_minutes({ count: mins });
    return m.sync_hours({ count: Math.floor(mins / 60) });
  });

  // Circular-arrows "sync" glyph.
  const SYNC_ICON =
    "M16.25 5.18c-.25.33-.19.8.14 1.05a7.24 7.24 0 0 1-3.6 12.98l.68-.68a.75.75 0 0 0-.98-1.13l-.08.07-2 2a.75.75 0 0 0-.07.98l.07.08 2 2a.75.75 0 0 0 1.13-.98l-.07-.08-.75-.75A8.75 8.75 0 0 0 17.3 5.04a.75.75 0 0 0-1.05.14m-5.72-3.71c-.3.3-.3.77 0 1.06l.75.75a8.75 8.75 0 0 0-4.85 15.47.75.75 0 1 0 .96-1.16A7.23 7.23 0 0 1 11.2 4.8l-.68.68a.75.75 0 1 0 1.06 1.06l2-2c.3-.3.3-.77 0-1.06l-2-2a.75.75 0 0 0-1.06 0";
</script>

{#if label}
  <button
    class="mt-auto flex items-center gap-2 rounded-md px-3 py-2 text-xs font-medium text-ink-muted transition-colors hover:text-ink"
    onclick={() => library.syncNow()}
    title={m.sync_check_now()}
  >
    <svg
      viewBox="0 0 24 24"
      class="h-4 w-4 shrink-0 {library.syncing ? 'animate-spin' : ''}"
      fill="currentColor"
      aria-hidden="true"
    >
      <path d={SYNC_ICON} />
    </svg>
    <span class="truncate">{label}</span>
  </button>
{/if}
