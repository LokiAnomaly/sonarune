<script lang="ts">
  import type { ScrollBarStyle } from "@tauri-apps/api/window";
  import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { errorMessage } from "#lib/appErrors.js";
  import { player } from "#lib/state/player.svelte.js";
  import { api } from "#lib/api.js";
  import { m } from "#lib/paraglide/messages.js";
  import { getLocale } from "#lib/paraglide/runtime.js";
  // Perceptual taper, shared with the volume shortcuts (see volume.ts).
  import { positionToVolume as posToVol, volumeToPosition as volToPos } from "#lib/volume.js";
  import Cover from "./Cover.svelte";
  import PlaybackProgress from "./PlaybackProgress.svelte";
  import Popover from "./Popover.svelte";
  import TransportControls from "./TransportControls.svelte";

  const s = $derived(player.state);

  // Closing the visualizer should return to wherever it was opened from (e.g.
  // the album you were viewing), not the landing view. Track the last route
  // that wasn't the visualizer, however it was opened (button/palette/direct)
  // — with its query, which is where a search keeps its term.
  let lastNonVisualizerPath = $state("/");
  $effect(() => {
    const { pathname, search, hash } = page.url;
    if (pathname !== "/visualizer") lastNonVisualizerPath = pathname + search + hash;
  });
  function toggleVisualizer() {
    goto(page.url.pathname === "/visualizer" ? lastNonVisualizerPath : "/visualizer");
  }

  const HEART_ON =
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6";
  const HEART_OFF =
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6m6.55 6.54L12 19.48l-7.36-7.36a3.87 3.87 0 1 1 5.48-5.48L11.47 8c.3.3.79.29 1.08-.02l1.33-1.34a3.88 3.88 0 0 1 5.49 5.48";

  // Sleep timer: active state + popover. 0 remaining = waiting for track end.
  let sleepOpen = $state(false);
  let sleepButton = $state<HTMLElement | null>(null);
  let sleepFadeSeconds = $state(30);
  const sleepDetail = $derived(
    s.sleepRemainingMs === null
      ? null
      : s.sleepRemainingMs === 0
        ? m.sleep_end_of_track()
        : m.sleep_minutes({ minutes: Math.max(1, Math.ceil(s.sleepRemainingMs / 60000)) }),
  );

  function setSleep(minutes: number | null, endOfTrack: boolean) {
    sleepOpen = false;
    player.run(api.setSleepTimer(minutes, endOfTrack, sleepFadeSeconds));
  }

  // Playback speed: popover with presets, a slider and the pitch switch.
  let speedOpen = $state(false);
  let speedButton = $state<HTMLElement | null>(null);
  const SPEED_PRESETS = [0.75, 0.9, 1, 1.1, 1.25, 1.5];
  const speedLabel = (speed: number) =>
    m.speed_value({
      speed: speed.toLocaleString(getLocale(), { maximumFractionDigits: 2 }),
    });
  const speedChanged = $derived(Math.abs(s.speed - 1) >= 0.005);

  function setSpeed(speed: number, preservePitch = s.preservePitch) {
    player.run(api.playerSetSpeed(speed, preservePitch));
  }

  /** Open (or focus) the frameless mini-player window. */
  async function openMini() {
    try {
      const existing = await WebviewWindow.getByLabel("mini");
      if (existing) {
        // Focus alone does nothing for a minimized window (taskbar, Win+D).
        await existing.unminimize();
        await existing.setFocus();
        return;
      }
      new WebviewWindow("mini", {
        url: "/mini",
        width: 380,
        height: 120,
        resizable: false,
        alwaysOnTop: true,
        decorations: false,
        // Must match the main window: WebView2 shares one environment.
        scrollBarStyle: "fluentOverlay" as ScrollBarStyle,
        // Tauri's own drop handler would swallow HTML5 drag and drop on
        // Windows; see src-tauri/src/webview_drop.rs.
        dragDropEnabled: false,
        title: "Sonarune Mini",
      });
    } catch (e) {
      player.error = errorMessage(e);
    }
  }

  // Mute state (the toggle itself lives in the player store so the global
  // shortcut and this button share one pre-mute level).
  const muted = $derived(s.volume === 0);
</script>

<footer class="surface mx-2 mt-2 mb-2 flex h-[5.5rem] shrink-0 items-center gap-4 rounded-panel bg-panel px-4">
  <!-- Now playing (click -> full screen player) -->
  <div class="flex w-48 min-w-0 items-center gap-3 min-[1008px]:w-64">
    {#if s.current}
      <button
        class="flex min-w-0 items-center gap-3 rounded-md text-left transition-opacity hover:opacity-80"
        onclick={() => goto(page.url.pathname === "/now-playing" ? "/" : "/now-playing")}
        data-testid="now-playing-open"
        aria-label={m.nowplaying_open()}
        title={m.nowplaying_open()}
      >
        <div class="w-12 shrink-0">
          <Cover itemId={s.current.imageItemId} tag={s.current.imageTag} size={96} alt="" blurhash={s.current.imageBlurHash} />
        </div>
        <div class="min-w-0">
          <p class="truncate text-sm font-medium">{s.current.name}</p>
          <p class="truncate text-xs text-ink-muted">{s.current.artist}</p>
        </div>
      </button>
      <button
        class="shrink-0 rounded-md p-1.5 transition-colors {player.currentIsFavorite
          ? 'text-accent hover:text-accent-hover'
          : 'text-ink-muted hover:text-ink'}"
        onclick={() => player.toggleCurrentFavorite()}
        aria-pressed={player.currentIsFavorite}
        aria-label={player.currentIsFavorite ? m.favorite_remove() : m.favorite_add()}
        title={player.currentIsFavorite ? m.favorite_remove() : m.favorite_add()}
      >
        <svg viewBox="0 0 24 24" class="h-5 w-5" fill="currentColor" aria-hidden="true">
          <path d={player.currentIsFavorite ? HEART_ON : HEART_OFF} />
        </svg>
      </button>
    {:else}
      <p class="text-sm text-ink-muted">{m.player_nothing_playing()}</p>
    {/if}
  </div>

  <!-- Transport + seek -->
  <div class="flex min-w-0 flex-1 flex-col items-center gap-1.5">
    <TransportControls />
    <PlaybackProgress class="max-w-xl" />
  </div>

  <!-- Speed + sleep timer + mini player + visualizer + panels + volume -->
  <div class="flex min-w-72 shrink-0 items-center justify-end gap-1.5">
    <div>
      {#if speedOpen}
        <Popover
          anchor={speedButton}
          placement="above"
          align="end"
          role="dialog"
          label={m.speed_title()}
          onclose={() => (speedOpen = false)}
          class="w-60"
        >
          <p class="px-3 pt-1.5 pb-1 text-xs font-semibold text-ink-muted ">
            {m.speed_title()}
          </p>
          <div class="flex items-center gap-2 px-3 py-1">
            <input
              type="range"
              min="0.5"
              max="2"
              step="0.05"
              value={s.speed}
              oninput={(e) => setSpeed(Number(e.currentTarget.value))}
              class="h-1 min-w-0 flex-1 accent-(--color-accent)"
              aria-label={m.speed_title()}
              data-testid="speed-slider"
            />
            <span class="w-12 text-right text-sm tabular-nums">{speedLabel(s.speed)}</span>
          </div>
          <div class="grid grid-cols-3 gap-1 px-2 py-1">
            {#each SPEED_PRESETS as preset (preset)}
              <button
                class="rounded-md px-2 py-1 text-sm tabular-nums {Math.abs(s.speed - preset) < 0.005
                  ? 'bg-accent/20 text-accent'
                  : 'hover:bg-ink/10'}"
                onclick={() => setSpeed(preset)}
              >
                {speedLabel(preset)}
              </button>
            {/each}
          </div>
          <label class="mx-2 mt-1 flex items-center gap-2 border-t border-edge px-1 pt-2 pb-1 text-sm">
            <input
              type="checkbox"
              checked={s.preservePitch}
              onchange={(e) => setSpeed(s.speed, e.currentTarget.checked)}
              class="h-4 w-4 accent-(--color-accent)"
            />
            {m.speed_preserve_pitch()}
          </label>
          <button
            class="w-full rounded-md px-3 py-1.5 text-left text-sm hover:bg-ink/10 disabled:opacity-50"
            disabled={!speedChanged}
            onclick={() => {
              speedOpen = false;
              setSpeed(1);
            }}
          >
            {m.speed_reset()}
          </button>
        </Popover>
      {/if}
      <button
        bind:this={speedButton}
        class="rounded p-1.5 transition-colors {speedChanged
          ? 'text-accent'
          : 'text-ink-muted hover:text-ink'}"
        onclick={() => (speedOpen = !speedOpen)}
        aria-label={m.speed_title()}
        title={`${m.speed_title()} · ${speedLabel(s.speed)}`}
        data-testid="speed-toggle"
      >
        {#if speedChanged}
          <span class="block h-4.5 min-w-4.5 text-xs leading-4.5 font-semibold tabular-nums">{speedLabel(s.speed)}</span>
        {:else}
          <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true">
            <path d="M6.54 5.48a8.5 8.5 0 0 1 4.71-1.95v1.72a.75.75 0 0 0 1.5 0V3.53a8.5 8.5 0 0 1 7.74 7.97h-1.74a.75.75 0 0 0 0 1.5h1.7a8.5 8.5 0 0 1-3.17 5.67.75.75 0 0 0 .94 1.16A10 10 0 0 0 22 12a10 10 0 1 0-16.23 7.83.75.75 0 0 0 .96-1.16A8.7 8.7 0 0 1 3.56 13h1.69a.75.75 0 0 0 0-1.5H3.51c.11-1.88.84-3.6 1.97-4.96l1.24 1.24a.75.75 0 0 0 1.06-1.06zm10.22 1.15a.65.65 0 0 0-.8.02l-.23.18-4.21 3.6-1.1 1.05c-.66.8-.52 1.98.3 2.62s2.03.5 2.68-.3q.14-.19.32-.5l.46-.8a153 153 0 0 0 2.62-4.85l.13-.24a.6.6 0 0 0-.17-.78"/>
          </svg>
        {/if}
      </button>
    </div>
    <div>
      {#if sleepOpen}
        <Popover
          anchor={sleepButton}
          placement="above"
          align="end"
          role="dialog"
          label={m.sleep_timer()}
          onclose={() => (sleepOpen = false)}
          class="w-48"
        >
          <p class="px-3 pt-1.5 pb-1 text-xs font-semibold text-ink-muted ">
            {m.sleep_timer()}
          </p>
          <button class="w-full rounded-md px-3 py-1.5 text-left text-sm hover:bg-ink/10" onclick={() => setSleep(null, true)}>
            {m.sleep_end_of_track()}
          </button>
          {#each [15, 30, 60] as minutes (minutes)}
            <button class="w-full rounded-md px-3 py-1.5 text-left text-sm hover:bg-ink/10" onclick={() => setSleep(minutes, false)}>
              {m.sleep_minutes({ minutes })}
            </button>
          {/each}
          <label class="mx-2 mt-1 block border-t border-edge px-1 pt-2 pb-1 text-xs text-ink-muted">
            <span class="mb-1 block">{m.sleep_fade()}</span>
            <select
              class="w-full rounded-md border border-edge bg-base px-2 py-1 text-xs text-ink outline-none focus:border-accent"
              bind:value={sleepFadeSeconds}
            >
              {#each [10, 30, 60] as seconds (seconds)}
                <option value={seconds}>{m.sleep_fade_seconds({ seconds })}</option>
              {/each}
            </select>
          </label>
          <button class="w-full rounded-md px-3 py-1.5 text-left text-sm hover:bg-ink/10" onclick={() => setSleep(null, false)}>
            {m.sleep_off()}
          </button>
        </Popover>
      {/if}
      <button
        bind:this={sleepButton}
        class="rounded p-1.5 transition-colors {s.sleepRemainingMs !== null
          ? 'text-accent'
          : 'text-ink-muted hover:text-ink'}"
        onclick={() => (sleepOpen = !sleepOpen)}
        aria-label={m.sleep_timer()}
        title={sleepDetail ? `${m.sleep_timer()} · ${sleepDetail}` : m.sleep_timer()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true">
          <path d="M20.03 17a10 10 0 0 1-16.9.68.75.75 0 0 1 .36-1.13c3.77-1.35 5.79-2.91 6.96-5.15 1.23-2.35 1.55-4.93.69-8.46A.75.75 0 0 1 11.9 2 10 10 0 0 1 20.03 17m-8.25-4.9c-1.25 2.39-3.31 4.1-6.82 5.5a8.5 8.5 0 0 0 13.77-1.35 8.5 8.5 0 0 0-5.9-12.63c.64 3.39.22 6.05-1.05 8.48"/>
        </svg>
      </button>
    </div>
    <button
      class="rounded p-1.5 text-ink-muted transition-colors hover:text-ink"
      onclick={openMini}
      aria-label={m.mini_open()}
      title={m.mini_open()}
    >
      <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true">
        <path d="M2 6.25C2 4.45 3.46 3 5.25 3h13.5C20.55 3 22 4.46 22 6.25V12h-1.5V6.25c0-.97-.78-1.75-1.75-1.75H5.25c-.97 0-1.75.78-1.75 1.75v9.5c0 .97.78 1.75 1.75 1.75H11V19H5.25A3.25 3.25 0 0 1 2 15.75zM14 13a2 2 0 0 0-2 2v5c0 1.1.9 2 2 2h7a2 2 0 0 0 2-2v-5a2 2 0 0 0-2-2z"/>
      </svg>
    </button>
    <button
      class="rounded p-1.5 transition-colors {page.url.pathname === '/visualizer'
        ? 'text-accent'
        : 'text-ink-muted hover:text-ink'}"
      onclick={toggleVisualizer}
      aria-label={m.visualizer_show()}
      title={m.visualizer_show()}
      data-testid="visualizer-toggle"
    >
      <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true">
        <path d="M5.75 3C6.99 3 8 4 8 5.25v13.5a2.25 2.25 0 1 1-4.5 0V5.25C3.5 4 4.5 3 5.75 3m6.5 4c1.24 0 2.25 1 2.25 2.25v9.5a2.25 2.25 0 1 1-4.5 0v-9.5C10 8 11 7 12.25 7m6.5 4c1.24 0 2.25 1 2.25 2.25v5.5a2.25 2.25 0 1 1-4.5 0v-5.5c0-1.24 1-2.25 2.25-2.25m-13-6.5a.75.75 0 0 0-.75.75v13.5a.75.75 0 0 0 1.5 0V5.25a.75.75 0 0 0-.75-.75m6.5 4a.75.75 0 0 0-.75.75v9.5a.75.75 0 0 0 1.5 0v-9.5a.75.75 0 0 0-.75-.75m6.5 4a.75.75 0 0 0-.75.75v5.5a.75.75 0 0 0 1.5 0v-5.5a.75.75 0 0 0-.75-.75"/>
      </svg>
    </button>
    <button
      class="rounded p-1.5 transition-colors {player.showLyrics
        ? 'text-accent'
        : 'text-ink-muted hover:text-ink'}"
      onclick={player.toggleLyricsPanel}
      aria-label={m.lyrics_show()}
      title={m.lyrics_show()}
    >
      <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true">
        <path d="M18.25 11c.38 0 .7.28.74.65l.01.1v.5a6.75 6.75 0 0 1-6.25 6.73v2.27a.75.75 0 0 1-1.5.1v-2.37A6.75 6.75 0 0 1 5 12.48v-.73a.75.75 0 0 1 1.5-.1v.6a5.25 5.25 0 0 0 5.03 5.25h.72a5.25 5.25 0 0 0 5.25-5.03v-.72c0-.41.34-.75.75-.75M12 2a4 4 0 0 1 4 4v6a4 4 0 0 1-8 0V6a4 4 0 0 1 4-4m0 1.5A2.5 2.5 0 0 0 9.5 6v6a2.5 2.5 0 0 0 5 0V6A2.5 2.5 0 0 0 12 3.5"/>
      </svg>
    </button>
    <button
      class="rounded p-1.5 transition-colors {player.showQueue
        ? 'text-accent'
        : 'text-ink-muted hover:text-ink'}"
      onclick={player.toggleQueuePanel}
      aria-label={m.queue_show()}
      title={m.queue_show()}
    >
      <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true">
        <path d="M3.25 17.5a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5z"/>
      </svg>
    </button>
    <button
      class="rounded p-1 text-ink-muted transition-colors hover:text-ink"
      onclick={() => player.run(player.toggleMute())}
      aria-label={muted ? m.player_unmute() : m.player_mute()}
      title={muted ? m.player_unmute() : m.player_mute()}
    >
      {#if muted}
        <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
          <path d="M12.92 3.32c.8-.72 2.08-.15 2.08.93v15.5a1.25 1.25 0 0 1-2.08.93l-4.5-4a.8.8 0 0 0-.49-.18H4.25C3.01 16.5 2 15.49 2 14.25v-4.5C2 8.5 3 7.5 4.25 7.5h3.68q.28 0 .5-.2zm.58 1.49L9.42 8.43c-.4.37-.94.57-1.49.57H4.25a.75.75 0 0 0-.75.75v4.5c0 .41.34.75.75.75h3.68c.55 0 1.08.2 1.5.56l4.07 3.63zm2.72 4.4c.3-.28.77-.28 1.06 0L19 10.95l1.72-1.72a.75.75 0 1 1 1.06 1.06L20.06 12l1.72 1.72a.75.75 0 0 1-1.06 1.06L19 13.06l-1.72 1.72a.75.75 0 1 1-1.06-1.06L17.94 12l-1.72-1.72a.75.75 0 0 1 0-1.06"/>
        </svg>
      {:else}
        <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
          <path d="M15 4.25a1.25 1.25 0 0 0-2.08-.93L8.42 7.3a.8.8 0 0 1-.49.19H4.25C3.01 7.5 2 8.5 2 9.75v4.5c0 1.24 1 2.25 2.25 2.25h3.68q.28 0 .5.19l4.49 3.99c.8.72 2.08.14 2.08-.93zM9.42 8.43l4.08-3.62v14.38l-4.08-3.63A2.3 2.3 0 0 0 7.93 15H4.25a.75.75 0 0 1-.75-.75v-4.5c0-.42.34-.75.75-.75h3.68c.55 0 1.08-.2 1.5-.57M19 5.9a.75.75 0 0 1 1.05.15 10 10 0 0 1 0 11.9.75.75 0 1 1-1.2-.9 8.5 8.5 0 0 0 0-10.1.75.75 0 0 1 .15-1.05m-1.85 2.47a.75.75 0 0 1 1.02.3 7 7 0 0 1 0 6.66.75.75 0 0 1-1.32-.72 5.5 5.5 0 0 0 0-5.22.75.75 0 0 1 .3-1.02"/>
        </svg>
      {/if}
    </button>
    <input
      type="range"
      class="h-1 w-20 accent-ink min-[1008px]:w-28"
      min="0"
      max="1"
      step="0.005"
      value={volToPos(s.volume)}
      oninput={(e) => player.run(player.setVolume(posToVol(Number(e.currentTarget.value))))}
      aria-label={m.player_volume()}
    />
  </div>
</footer>
