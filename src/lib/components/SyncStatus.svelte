<script lang="ts">
  import { onMount } from "svelte";
  import { m } from "#lib/paraglide/messages.js";
  import Popover from "#lib/components/Popover.svelte";
  import { library } from "#lib/state/library.svelte.js";
  import { net } from "#lib/state/net.svelte.js";
  import { session } from "#lib/state/session.svelte.js";

  // Re-tick so the "synced X ago" label ages without a new sync event.
  let now = $state(Date.now());
  onMount(() => {
    const t = setInterval(() => (now = Date.now()), 20_000);
    return () => clearInterval(t);
  });

  let button = $state<HTMLButtonElement | null>(null);
  let open = $state(false);
  /** The server ping of a "Sync now" is under way. */
  let pinging = $state(false);

  const busy = $derived(pinging || library.syncing);
  const problem = $derived(!net.online || library.failed);

  const lastSynced = $derived.by(() => {
    const at = library.lastSyncedAt;
    if (at === null) return m.sync_never();
    const mins = Math.floor(Math.max(0, now - at) / 60_000);
    if (mins < 1) return m.sync_now();
    if (mins < 60) return m.sync_minutes({ count: mins });
    return m.sync_hours({ count: Math.floor(mins / 60) });
  });

  const server = $derived(
    net.untrustedCertificate ? m.sync_certificate() : net.online ? m.sync_connected() : m.sync_offline(),
  );

  const label = $derived(
    busy ? m.sync_syncing() : !net.online ? server : library.failed ? m.sync_failed() : lastSynced,
  );

  /** Ping the server, then have the watcher compare the library. */
  async function check() {
    now = Date.now();
    pinging = true;
    try {
      if (await net.check()) library.syncNow();
    } finally {
      pinging = false;
    }
  }

  function toggle() {
    open = !open;
    // Opening asks the server, so the panel does not report an old answer.
    if (open) void check();
  }

  // Circular-arrows "sync" glyph.
  const SYNC_ICON =
    "M16.25 5.18c-.25.33-.19.8.14 1.05a7.24 7.24 0 0 1-3.6 12.98l.68-.68a.75.75 0 0 0-.98-1.13l-.08.07-2 2a.75.75 0 0 0-.07.98l.07.08 2 2a.75.75 0 0 0 1.13-.98l-.07-.08-.75-.75A8.75 8.75 0 0 0 17.3 5.04a.75.75 0 0 0-1.05.14m-5.72-3.71c-.3.3-.3.77 0 1.06l.75.75a8.75 8.75 0 0 0-4.85 15.47.75.75 0 1 0 .96-1.16A7.23 7.23 0 0 1 11.2 4.8l-.68.68a.75.75 0 1 0 1.06 1.06l2-2c.3-.3.3-.77 0-1.06l-2-2a.75.75 0 0 0-1.06 0";
</script>

<!-- Laid out like a navigation item, so icon and text share its columns; in
     the narrow pane only the icon remains. -->
<button
  bind:this={button}
  class="flex min-h-9 w-full shrink-0 items-center gap-3 rounded-md px-3 text-left text-xs font-medium text-ink-muted transition-colors hover:bg-ink/5 hover:text-ink max-[1007px]:justify-center max-[1007px]:px-0"
  onclick={toggle}
  aria-haspopup="dialog"
  aria-expanded={open}
  title={label}
>
  <span class="relative flex h-5 w-5 shrink-0 items-center justify-center">
    <svg viewBox="0 0 24 24" class="h-4 w-4 {busy ? 'animate-spin' : ''}" fill="currentColor" aria-hidden="true">
      <path d={SYNC_ICON} />
    </svg>
    {#if problem}
      <span class="absolute top-0 right-0 h-2 w-2 rounded-full bg-amber-500" aria-hidden="true"></span>
    {/if}
  </span>
  <span class="truncate max-[1007px]:sr-only">{label}</span>
</button>

{#if open}
  <Popover anchor={button} placement="above" role="dialog" label={m.sync_title()} class="w-64" onclose={() => (open = false)}>
    <div class="p-2 text-sm">
      <h2 class="font-semibold">{m.sync_title()}</h2>
      <dl class="mt-3 space-y-2" aria-live="polite">
        <div>
          <dt class="text-xs text-ink-muted">{m.sync_server()}</dt>
          <dd class={net.online ? "" : "text-amber-400"}>{pinging ? m.sync_syncing() : server}</dd>
          {#if session.info}
            <dd class="truncate text-xs text-ink-muted" title={session.info.serverUrl}>{session.info.serverUrl}</dd>
            <dd class="truncate text-xs text-ink-muted">{session.info.username}</dd>
          {/if}
        </div>
        <div>
          <dt class="text-xs text-ink-muted">{m.sync_library()}</dt>
          {#if library.failed}
            <dd class="text-amber-400">{m.sync_failed()}</dd>
          {/if}
          <dd>{lastSynced}</dd>
        </div>
      </dl>
      <p class="mt-3 text-xs text-ink-muted">{m.sync_interval()}</p>
      <button
        class="mt-3 w-full rounded-md border border-ink-muted/50 px-3 py-1.5 font-semibold transition-colors hover:border-ink disabled:opacity-40"
        onclick={check}
        disabled={busy}
      >
        {m.sync_check_now()}
      </button>
    </div>
  </Popover>
{/if}
