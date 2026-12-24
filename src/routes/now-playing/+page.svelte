<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import CoverBackdrop from "#lib/components/CoverBackdrop.svelte";
  import ArtistLinks from "#lib/components/ArtistLinks.svelte";
  import SpectrumBar from "#lib/components/SpectrumBar.svelte";
  import LyricsView from "#lib/components/LyricsView.svelte";
  import PlaybackProgress from "#lib/components/PlaybackProgress.svelte";
  import TransportControls from "#lib/components/TransportControls.svelte";
  import { api, coverUrl } from "#lib/api.js";
  import { ambientColors, type AmbientColors } from "#lib/ambient.js";
  import { isModalOpen } from "#lib/modal.js";
  import { nextEntries } from "#lib/queueOrder.js";
  import { lyrics } from "#lib/state/lyrics.svelte.js";
  import { player } from "#lib/state/player.svelte.js";
  import { VisualizerController } from "#lib/visualizer/controller.js";

  const MODES = ["ambient", "cover", "visualizer"] as const;
  type BackdropMode = (typeof MODES)[number];
  const MODE_KEY = "sonarune.nowplaying.backdrop";
  const MODE_LABELS: Record<BackdropMode, () => string> = {
    ambient: m.nowplaying_backdrop_ambient,
    cover: m.nowplaying_backdrop_cover,
    visualizer: m.nowplaying_backdrop_visualizer,
  };

  const storedMode = localStorage.getItem(MODE_KEY);
  let mode = $state<BackdropMode>(
    MODES.find((candidate) => candidate === storedMode) ?? "ambient",
  );
  const modeTitle = $derived(m.nowplaying_backdrop_mode({ mode: MODE_LABELS[mode]() }));
  let canvas = $state<HTMLCanvasElement | null>(null);
  let controller: VisualizerController | null = null;

  const current = $derived(player.state.current);
  const currentTrackId = $derived(current?.itemId);

  // The next few tracks in play order (the shuffle order while shuffle is
  // on), with their stored queue index for jumping.
  const upNext = $derived(nextEntries(player.queue, 3));

  const HEART_ON =
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6";
  const HEART_OFF =
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6m6.55 6.54L12 19.48l-7.36-7.36a3.87 3.87 0 1 1 5.48-5.48L11.47 8c.3.3.79.29 1.08-.02l1.33-1.34a3.88 3.88 0 0 1 5.49 5.48";
  const coverSrc = $derived(
    current ? coverUrl(current.imageItemId, current.imageTag, 640) : null,
  );
  const hasLyrics = $derived(
    !!current &&
      lyrics.forTrackId === current.itemId &&
      (lyrics.lyrics?.lines.length ?? 0) > 0,
  );

  function close() {
    goto("/");
  }

  function toggleMode() {
    mode = MODES[(MODES.indexOf(mode) + 1) % MODES.length];
    localStorage.setItem(MODE_KEY, mode);
  }

  // Ambient backdrop colors follow the cover; null = plain panel fallback.
  let ambient = $state<AmbientColors | null>(null);
  $effect(() => {
    const src = coverSrc;
    if (!src) {
      ambient = null;
      return;
    }
    let stale = false;
    ambientColors(src).then((colors) => {
      if (!stale) ambient = colors;
    });
    return () => {
      stale = true;
    };
  });

  // Visualizer backdrop only lives while its mode is active.
  $effect(() => {
    if (mode !== "visualizer" || !canvas) return;
    const el = canvas;
    let cancelled = false;
    let observer: ResizeObserver | undefined;

    (async () => {
      try {
        const created = await VisualizerController.create(el, {
          onError: (message) => console.warn("now-playing backdrop:", message),
          onPreset: () => {},
          isCancelled: () => cancelled,
        }, "lead");
        if (!created) return;
        if (cancelled) {
          created.destroy();
          return;
        }
        controller = created;
        // The backdrop always follows the music on its own.
        controller.setCycle("auto", false);
        observer = new ResizeObserver(() => {
          if (controller) controller.setSize(el.clientWidth, el.clientHeight);
        });
        observer.observe(el);
      } catch (e) {
        console.warn("now-playing backdrop failed:", e);
      }
    })();

    return () => {
      cancelled = true;
      observer?.disconnect();
      controller?.destroy();
      controller = null;
    };
  });

  // New track -> new preset for the backdrop too.
  let lastTrackId: string | undefined;
  $effect(() => {
    const id = currentTrackId;
    if (id && lastTrackId && id !== lastTrackId) {
      controller?.onTrackChange();
    }
    lastTrackId = id;
  });

  onMount(() => {
    const onKey = (event: KeyboardEvent) => {
      // An overlay (palette, shortcut help, a confirmation) owns Escape. It
      // either handled it already (defaultPrevented) or — opened after this
      // page registered its listener — only gets it after this handler.
      if (event.key === "Escape" && !event.defaultPrevented && !isModalOpen()) close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

<!-- @container: the layout goes by this view's width, not the window's; the
     sidebar and the queue take their share first.
     isolate: the cover backdrop sits at -z-10 inside this view, not behind it. -->
<div class="on-dark @container relative isolate h-full min-h-0 overflow-hidden bg-base">
  {#if mode === "ambient"}
    <div class={["absolute inset-0 overflow-hidden", { "ambient-still": !player.playing }]}>
      <div class="ambient-blob blob-a" style:background-color={ambient?.a ?? "transparent"}></div>
      <div class="ambient-blob blob-b" style:background-color={ambient?.b ?? "transparent"}></div>
    </div>
  {:else if mode === "cover"}
    <CoverBackdrop
      itemId={current?.imageItemId ?? null}
      tag={current?.imageTag ?? null}
      strength={1}
      scrim={false}
    />
  {:else}
    <canvas bind:this={canvas} class="absolute inset-0 h-full w-full bg-black"></canvas>
  {/if}
  <!-- Dim layer keeps the track info readable over busy backdrops. -->
  <div class="absolute inset-0 bg-black/45"></div>

  <button
    class="absolute right-14 top-4 z-10 rounded-md bg-black/50 p-2 text-ink/70 transition-colors hover:text-ink"
    onclick={toggleMode}
    aria-label={modeTitle}
    title={modeTitle}
  >
    <!-- The icon shows the current backdrop; a click moves to the next. -->
    <svg viewBox="0 0 24 24" class="h-5 w-5" fill="currentColor" aria-hidden="true">
      {#if mode === "ambient"}
        <path d="M12 2s-7 8.16-7 13a7 7 0 0 0 14 0c0-4.84-7-13-7-13zm0 18a5 5 0 0 1-5-5c0-2.9 3.32-7.7 5-9.83 1.68 2.13 5 6.93 5 9.83a5 5 0 0 1-5 5z" />
      {:else if mode === "cover"}
        <path d="M17.75 3C19.55 3 21 4.46 21 6.25v11.5c0 1.8-1.46 3.25-3.25 3.25H6.25A3.25 3.25 0 0 1 3 17.75V6.25C3 4.45 4.46 3 6.25 3zm.58 16.4-5.8-5.69a.75.75 0 0 0-.97-.07l-.08.07-5.81 5.7q.28.09.58.09h11.5q.3 0 .58-.1l-5.8-5.69zm-.58-14.9H6.25c-.97 0-1.75.78-1.75 1.75v11.5q0 .3.1.6l5.83-5.7a2.25 2.25 0 0 1 3.02-.12l.12.11 5.83 5.7q.1-.27.1-.59V6.25c0-.97-.78-1.75-1.75-1.75m-2.5 2a2.25 2.25 0 1 1 0 4.5 2.25 2.25 0 0 1 0-4.5m0 1.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5" />
      {:else}
        <path d="M5.75 3C6.99 3 8 4 8 5.25v13.5a2.25 2.25 0 1 1-4.5 0V5.25C3.5 4 4.5 3 5.75 3m6.5 4c1.24 0 2.25 1 2.25 2.25v9.5a2.25 2.25 0 1 1-4.5 0v-9.5C10 8 11 7 12.25 7m6.5 4c1.24 0 2.25 1 2.25 2.25v5.5a2.25 2.25 0 1 1-4.5 0v-5.5c0-1.24 1-2.25 2.25-2.25m-13-6.5a.75.75 0 0 0-.75.75v13.5a.75.75 0 0 0 1.5 0V5.25a.75.75 0 0 0-.75-.75m6.5 4a.75.75 0 0 0-.75.75v9.5a.75.75 0 0 0 1.5 0v-9.5a.75.75 0 0 0-.75-.75m6.5 4a.75.75 0 0 0-.75.75v5.5a.75.75 0 0 0 1.5 0v-5.5a.75.75 0 0 0-.75-.75" />
      {/if}
    </svg>
  </button>

  <button
    class="absolute right-4 top-4 z-10 rounded-md bg-black/50 p-2 text-ink/70 transition-colors hover:text-ink"
    onclick={close}
    aria-label={m.nowplaying_close()}
    title={m.nowplaying_close()}
  >
    <svg viewBox="0 0 24 24" class="h-5 w-5" fill="currentColor" aria-hidden="true">
      <path d="M4.22 8.47c.3-.3.77-.3 1.06 0L12 15.19l6.72-6.72a.75.75 0 1 1 1.06 1.06l-7.25 7.25c-.3.3-.77.3-1.06 0L4.22 9.53a.75.75 0 0 1 0-1.06" />
    </svg>
  </button>

  {#if current}
    <div
      class="relative z-[5] flex h-full min-h-0 flex-col items-center justify-center gap-6 p-8 @max-4xl:pt-16
        {hasLyrics ? '@4xl:flex-row @4xl:gap-14' : ''}"
    >
      <div
        class="flex min-h-0 flex-col items-center gap-5
          {hasLyrics
          ? 'w-full max-w-sm shrink-0 @4xl:h-full @4xl:max-w-md @4xl:justify-center'
          : 'h-full w-full max-w-xl justify-center'}"
      >
        <!-- The art takes the height the controls leave (up to a cap), so it
             grows with the window without pushing them out of the view: a size
             container, with the square as large as both its sides allow. Below
             56rem with lyrics the column has no fixed height, so the box gets one. -->
        <div
          class="flex w-full justify-center [container-type:size]
            {hasLyrics
            ? 'h-[min(16rem,28vh)] @4xl:h-auto @4xl:max-h-[26rem] @4xl:min-h-0 @4xl:flex-1'
            : 'max-h-[32rem] min-h-0 flex-1'}"
        >
          <div class="w-[min(100cqw,100cqh)] shadow-2xl">
            <Cover
              itemId={current.imageItemId}
              tag={current.imageTag}
              size={640}
              alt={current.name}
              blurhash={current.imageBlurHash}
            />
          </div>
        </div>
        <div class="w-full max-w-2xl shrink-0 text-center">
          <h1
            class="truncate font-black tracking-tight text-ink
              {hasLyrics ? 'text-2xl' : 'text-3xl'}"
          >
            {current.name}
          </h1>
          <p
            class="mt-2 truncate font-medium text-ink/70
              {hasLyrics ? 'text-md' : 'text-lg'}"
          >
            <ArtistLinks
              artists={current.artists}
              fallback={current.artist}
              class="text-ink/70"
            />{current.album ? ` · ${current.album}` : ""}
          </p>
          <button
            class="mt-3 rounded-md p-1.5 transition-colors {player.currentIsFavorite
              ? 'text-accent'
              : 'text-ink/70 hover:text-ink'}"
            onclick={() => player.toggleCurrentFavorite()}
            aria-pressed={player.currentIsFavorite}
            aria-label={player.currentIsFavorite ? m.favorite_remove() : m.favorite_add()}
            title={player.currentIsFavorite ? m.favorite_remove() : m.favorite_add()}
          >
            <svg viewBox="0 0 24 24" class="h-6 w-6" fill="currentColor" aria-hidden="true">
              <path d={player.currentIsFavorite ? HEART_ON : HEART_OFF} />
            </svg>
          </button>

          <PlaybackProgress size="lg" class="mt-3" />
          <div class="mt-2 flex justify-center">
            <TransportControls size="lg" />
          </div>

          <!-- Stacked above lyrics, the height goes to the lines instead. -->
          <SpectrumBar class="mt-4 h-14 w-full opacity-90 {hasLyrics ? 'hidden @4xl:block' : ''}" />

          {#if !hasLyrics && upNext.length > 0}
            <!-- Low windows give its height to the art instead. -->
            <div class="mt-6 w-full text-left short:hidden">
              <p class="mb-2 text-xs font-semibold text-ink/50">
                {m.queue_up_next()}
              </p>
              <ul class="space-y-1">
                {#each upNext as item (item.index)}
                  <li>
                    <button
                      class="flex w-full items-center gap-2 rounded-md px-2 py-1 text-left transition-colors hover:bg-ink/10"
                      onclick={() => player.run(api.queueJump(item.index))}
                    >
                      <div class="w-8 shrink-0">
                        <Cover itemId={item.track.imageItemId} tag={item.track.imageTag} size={96} alt="" blurhash={item.track.imageBlurHash} />
                      </div>
                      <div class="min-w-0">
                        <p class="truncate text-xs font-medium text-ink">{item.track.name}</p>
                        <p class="truncate text-xs text-ink/60">{item.track.artist}</p>
                      </div>
                    </button>
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        </div>
      </div>
      {#if hasLyrics}
        <div class="min-h-0 w-full max-w-2xl flex-1 @4xl:h-full @4xl:max-w-xl">
          <LyricsView variant="fullscreen" />
        </div>
      {/if}
    </div>
  {:else}
    <div class="relative z-[5] flex h-full items-center justify-center">
      <p class="text-sm text-ink/60">{m.player_nothing_playing()}</p>
    </div>
  {/if}
</div>

<style>
  /*
   * Two huge soft discs drifting slowly; color transition on track change.
   * Kept cheap, since each step is a frame the desktop compositor has to
   * redraw: the softness is a gradient mask rather than a blur filter, the
   * drift takes 10 steps a second instead of one per screen refresh, and it
   * stands still while nothing plays.
   */
  .ambient-blob {
    position: absolute;
    width: 110vmax;
    height: 110vmax;
    /* Many stops, so the falloff has no visible rim. */
    mask-image: radial-gradient(
      closest-side,
      #000 30%,
      rgb(0 0 0 / 0.95) 42%,
      rgb(0 0 0 / 0.83) 52%,
      rgb(0 0 0 / 0.65) 62%,
      rgb(0 0 0 / 0.44) 72%,
      rgb(0 0 0 / 0.24) 82%,
      rgb(0 0 0 / 0.08) 91%,
      transparent
    );
    transition: background-color 1500ms ease;
    will-change: transform;
  }
  .blob-a {
    top: -46%;
    left: -33%;
    animation: drift-a 26s steps(260) infinite alternate;
  }
  .blob-b {
    right: -38%;
    bottom: -51%;
    animation: drift-b 32s steps(320) infinite alternate;
  }
  .ambient-still .ambient-blob {
    animation-play-state: paused;
  }
  @keyframes drift-a {
    from {
      transform: translate(0, 0) scale(1);
    }
    to {
      transform: translate(10%, 8%) scale(1.15);
    }
  }
  @keyframes drift-b {
    from {
      transform: translate(0, 0) scale(1.1);
    }
    to {
      transform: translate(-9%, -7%) scale(0.95);
    }
  }
</style>
