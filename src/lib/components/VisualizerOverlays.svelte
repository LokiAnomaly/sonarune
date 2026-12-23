<script lang="ts">
  // The cover, title, progress and lyrics layers over a visualizer: the
  // projector's and the main window's. Sizes are relative to the surrounding
  // size container, so both look alike.
  import { onMount } from "svelte";
  import { formatDuration } from "#lib/api.js";
  import Cover from "#lib/components/Cover.svelte";
  import { lyrics } from "#lib/state/lyrics.svelte.js";
  import { player } from "#lib/state/player.svelte.js";
  import type { LyricLineDto } from "#lib/types.js";
  import {
    burnInTransform,
    isOverlayVisible,
    type VisualizerOverlayKind,
    type VisualizerProjectorSettings,
  } from "#lib/visualizer/projector.js";

  let { settings }: { settings: VisualizerProjectorSettings } = $props();

  let now = $state(performance.now());
  let positionMs = $state(0);
  let activatedAt = $state<Record<VisualizerOverlayKind, number>>({
    cover: performance.now(),
    track: performance.now(),
    progress: performance.now(),
    lyrics: performance.now(),
  });

  const s = $derived(player.state);
  const currentTrackId = $derived(s.current?.itemId ?? "");
  const driftStep = $derived(Math.floor(now / 30_000));
  const progressPercent = $derived(s.durationMs > 0
    ? Math.min(100, Math.max(0, (positionMs / s.durationMs) * 100))
    : 0);

  // The store picks up nudges made in the main window via `storage` events.
  const effectiveLyricsOffset = $derived((lyrics.lyrics?.offsetMs ?? 0) + lyrics.manualOffsetMs);

  const activeLyricIndex = $derived.by(() => {
    const data = lyrics.lyrics;
    if (!data?.synced || lyrics.forTrackId !== currentTrackId) return -1;
    let index = -1;
    for (let i = 0; i < data.lines.length; i++) {
      const start = data.lines[i].startMs;
      if (start != null && start - effectiveLyricsOffset <= positionMs) index = i;
    }
    return index;
  });
  const activeLyric = $derived(activeLyricIndex >= 0
    ? lyrics.lyrics?.lines[activeLyricIndex] ?? null
    : null);
  const nextLyric = $derived(activeLyricIndex >= 0
    ? lyrics.lyrics?.lines[activeLyricIndex + 1] ?? null
    : null);

  type Segment = { text: string; startMs: number | null };
  function lyricSegments(line: LyricLineDto): Segment[] {
    const cues = line.cues
      .filter((cue) => cue.position != null)
      .sort((a, b) => a.position! - b.position!);
    if (cues.length === 0) return [{ text: line.text, startMs: null }];
    const result: Segment[] = [];
    if (cues[0].position! > 0) {
      result.push({ text: line.text.slice(0, cues[0].position!), startMs: null });
    }
    for (let i = 0; i < cues.length; i++) {
      const end = i + 1 < cues.length ? cues[i + 1].position! : undefined;
      result.push({ text: line.text.slice(cues[i].position!, end), startMs: cues[i].startMs });
    }
    return result;
  }

  function layerVisible(kind: VisualizerOverlayKind): boolean {
    return isOverlayVisible(settings.overlays[kind], now, activatedAt[kind]);
  }

  function layerTransform(kind: VisualizerOverlayKind): string {
    return burnInTransform(
      kind,
      driftStep,
      currentTrackId,
      settings.burnInMovement,
      settings.reducedMotion,
    );
  }

  function activateOverlays() {
    const at = performance.now();
    activatedAt = { cover: at, track: at, progress: at, lyrics: at };
  }

  /** Pointer movement brings timed layers back, unless set to songs only. */
  export function poke() {
    if (!settings.songChangeOnly) activateOverlays();
  }

  $effect(() => {
    void currentTrackId;
    activateOverlays();
  });

  onMount(() => {
    const tick = setInterval(() => {
      now = performance.now();
      positionMs = player.estimatedPositionMs();
    }, 200);
    positionMs = player.estimatedPositionMs();
    return () => clearInterval(tick);
  });
</script>

{#if s.current && layerVisible("cover")}
  <div
    class="pointer-events-none absolute left-[6cqw] top-[8cqh] w-[min(22cqw,320px)] drop-shadow-2xl"
    style:opacity={settings.overlays.cover.opacity}
    style:transform={layerTransform("cover")}
    style:transition={settings.reducedMotion ? "none" : "transform 20s ease-in-out, opacity 500ms"}
  >
    <Cover
      itemId={s.current.imageItemId}
      tag={s.current.imageTag}
      blurhash={s.current.imageBlurHash}
      size={640}
      alt=""
      class="shadow-2xl"
    />
  </div>
{/if}

{#if s.current && layerVisible("track")}
  <div
    class="pointer-events-none absolute bottom-[13cqh] left-[7cqw] max-w-[55cqw] rounded-overlay bg-black/35 px-5 py-4 shadow-2xl backdrop-blur-sm"
    style:opacity={settings.overlays.track.opacity}
    style:transform={layerTransform("track")}
    style:transition={settings.reducedMotion ? "none" : "transform 20s ease-in-out, opacity 500ms"}
  >
    <p class="truncate text-[clamp(1.5rem,3cqw,3.5rem)] font-black leading-snug tracking-tight">{s.current.name}</p>
    <p class="mt-1 truncate text-[clamp(1rem,1.7cqw,2rem)] font-semibold text-ink/70">{s.current.artist}</p>
  </div>
{/if}

{#if activeLyric && layerVisible("lyrics")}
  <!-- Centered by the translate utilities alone: Tailwind 4 compiles them to
       the CSS `translate` property, which the browser applies on top of
       `transform` — repeating the -50% there shifted the block by its whole
       size. `transform` only carries the burn-in drift, as on every layer. -->
  <div
    class="pointer-events-none absolute left-1/2 top-1/2 w-[min(76cqw,1100px)] -translate-x-1/2 -translate-y-1/2 text-center drop-shadow-[0_3px_10px_rgba(0,0,0,0.95)]"
    style:opacity={settings.overlays.lyrics.opacity}
    style:transform={layerTransform("lyrics")}
    style:transition={settings.reducedMotion ? "none" : "transform 20s ease-in-out, opacity 350ms"}
  >
    <p class="whitespace-pre-wrap text-[clamp(1.7rem,4cqw,4.5rem)] font-black leading-tight">
      {#each lyricSegments(activeLyric) as segment}
        <span class={segment.startMs == null || segment.startMs - effectiveLyricsOffset <= positionMs ? "text-ink" : "text-ink/45"}>{segment.text}</span>
      {/each}
    </p>
    {#if nextLyric}
      <p class="mt-5 whitespace-pre-wrap text-[clamp(1rem,2cqw,2rem)] font-semibold text-ink/45">{nextLyric.text}</p>
    {/if}
  </div>
{/if}

{#if s.current && layerVisible("progress")}
  <div
    class="pointer-events-none absolute inset-x-[7cqw] bottom-[5cqh]"
    style:opacity={settings.overlays.progress.opacity}
    style:transform={layerTransform("progress")}
    style:transition={settings.reducedMotion ? "none" : "transform 20s ease-in-out, opacity 500ms"}
  >
    <div class="h-1.5 overflow-hidden rounded-full bg-ink/20 shadow-lg">
      <div class="h-full rounded-full bg-ink" style:width={`${progressPercent}%`}></div>
    </div>
    <div class="mt-2 flex justify-between text-sm font-semibold tabular-nums text-ink/70">
      <span>{formatDuration(positionMs)}</span>
      <span>{formatDuration(s.durationMs)}</span>
    </div>
  </div>
{/if}
