<script lang="ts">
  import { onMount } from "svelte";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import { hasNext } from "#lib/queueOrder.js";
  import PlaybackProgress from "#lib/components/PlaybackProgress.svelte";
  import { player } from "#lib/state/player.svelte.js";

  const s = $derived(player.state);
  const playing = $derived(player.playing);
  // The player bar's rule (TransportControls): follows queue and repeat mode.
  const repeat = $derived(player.state.repeat);
  const canGoNext = $derived(hasNext(player.queue, repeat));

  // This window bypasses the app shell (see root layout), so it wires up its
  // own player event listeners. Rust state/session are shared process-wide.
  onMount(() => {
    player.init();
  });

  async function closeWindow() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  }
</script>

<div class="relative flex h-screen w-screen items-center gap-3 overflow-hidden bg-base p-3" data-tauri-drag-region>
  <div class="relative w-[88px] shrink-0">
    <Cover
      itemId={s.current?.imageItemId ?? null}
      tag={s.current?.imageTag ?? null}
      size={192}
      alt=""
      blurhash={s.current?.imageBlurHash ?? null}
    />
    <!-- Cover stays part of the drag surface. -->
    <div class="absolute inset-0" data-tauri-drag-region></div>
  </div>

  <div class="flex min-w-0 flex-1 flex-col gap-1.5" data-tauri-drag-region>
    <div class="min-w-0 pr-6" data-tauri-drag-region>
      {#if s.current}
        <p class="truncate text-sm font-semibold" data-tauri-drag-region>{s.current.name}</p>
        <p class="truncate text-xs text-ink-muted" data-tauri-drag-region>{s.current.artist}</p>
      {:else}
        <p class="truncate text-sm text-ink-muted" data-tauri-drag-region>{m.player_nothing_playing()}</p>
      {/if}
    </div>

    <div class="flex items-center gap-2">
      <button
        class="rounded-md p-1 text-ink-muted transition-colors hover:text-ink disabled:opacity-40"
        onclick={() => player.run(player.prev())}
        disabled={!s.current}
        aria-label={m.cmd_prev()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M3 3.75a.75.75 0 0 1 1.5 0v16.5a.75.75 0 0 1-1.5 0zm18 1c0-1.4-1.58-2.24-2.74-1.44l-10.5 7.2a1.75 1.75 0 0 0 0 2.87l10.5 7.3c1.15.81 2.74-.02 2.74-1.43z"/></svg>
      </button>
      <button
        class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-ink text-(--color-base) transition-transform hover:scale-105 disabled:opacity-40"
        onclick={() => player.run(player.toggle())}
        disabled={!s.current && s.queueLen === 0}
        aria-label={m.cmd_play_pause()}
      >
        {#if playing}
          <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor"><path d="M5.75 3C4.78 3 4 3.78 4 4.75v14.5c0 .97.78 1.75 1.75 1.75h3.5c.96 0 1.75-.78 1.75-1.75V4.75C11 3.78 10.2 3 9.25 3zm9 0C13.78 3 13 3.78 13 4.75v14.5c0 .97.78 1.75 1.75 1.75h3.5c.96 0 1.75-.78 1.75-1.75V4.75C20 3.78 19.2 3 18.25 3z"/></svg>
        {:else}
          <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor"><path d="M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z"/></svg>
        {/if}
      </button>
      <button
        class="rounded-md p-1 text-ink-muted transition-colors hover:text-ink disabled:opacity-40"
        onclick={() => player.run(player.next())}
        disabled={!s.current || !canGoNext}
        aria-label={m.cmd_next()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M3 4.75c0-1.4 1.58-2.24 2.74-1.44l10.5 7.2c1 .68 1.01 2.17 0 2.87l-10.5 7.3A1.75 1.75 0 0 1 3 19.25zm18-1a.75.75 0 0 0-1.5 0v16.5a.75.75 0 0 0 1.5 0z"/></svg>
      </button>
    </div>

    <!-- The player bar's own seek row: 5 s key steps instead of a range
         input's 1 ms (each press reopened a stream not yet downloaded), and a
         drag held across a track change is dropped instead of seeking the new
         track to a spot picked on the old one. -->
    <PlaybackProgress />
  </div>

  <button
    class="absolute top-1.5 right-1.5 rounded p-1 text-ink-muted transition-colors hover:text-ink"
    onclick={closeWindow}
    aria-label={m.mini_close()}
    title={m.mini_close()}
  >
    <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor">
      <path d="m4.4 4.55.07-.08a.75.75 0 0 1 .98-.07l.08.07L12 10.94l6.47-6.47a.75.75 0 1 1 1.06 1.06L13.06 12l6.47 6.47c.27.27.3.68.07.98l-.07.08a.75.75 0 0 1-.98.07l-.08-.07L12 13.06l-6.47 6.47a.75.75 0 0 1-1.06-1.06L10.94 12 4.47 5.53a.75.75 0 0 1-.07-.98l.07-.08z"/>
    </svg>
  </button>
</div>
