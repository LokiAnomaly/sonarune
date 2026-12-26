<script lang="ts">
  import { onMount } from "svelte";
  import { VList } from "virtua/svelte";
  import { errorCause } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import { player } from "#lib/state/player.svelte.js";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import VisualizerOverlays from "#lib/components/VisualizerOverlays.svelte";
  import {
    PROJECTOR_SETTINGS_EVENT,
    PROJECTOR_SETTINGS_KEY,
    loadProjectorSettings,
    normalizeProjectorSettings,
  } from "#lib/visualizer/projector.js";
  import VisualizerProjectorPanel from "#lib/components/VisualizerProjectorPanel.svelte";
  import {
    VisualizerController,
    loadCycleSetting,
    loadBlendSetting,
    loadSensitivitySetting,
    loadQualitySetting,
    loadRemotePresetsSetting,
    saveBlendSetting,
    saveCycleSetting,
    saveRemotePresetsSetting,
    type CycleSetting,
    type VisualizerQuality,
  } from "#lib/visualizer/controller.js";
  import { VisualizerBanner } from "#lib/visualizer/banner.svelte.js";
  import type { EnergyLevel } from "#lib/visualizer/engine.js";
  import type {
    PresetCatalogProgress,
    PresetComplexity,
    PresetEntry,
  } from "#lib/visualizer/presets.js";
  import { PRESET_PACK_COUNT } from "#lib/visualizer/presets.js";

  const CYCLE_OPTIONS: CycleSetting[] = ["auto", 10, 15, 30, 60, 0];
  /** Preset transition times in seconds (0 = hard cut). */
  const BLEND_OPTIONS = [0, 1, 2.7, 5];
  const QUALITY_OPTIONS: VisualizerQuality[] = ["low", "medium", "high"];
  /** Overlay hides after this much mouse idle time. */
  const OVERLAY_IDLE_MS = 2_500;

  let container = $state<HTMLElement | null>(null);
  let canvas = $state<HTMLCanvasElement | null>(null);
  let controller: VisualizerController | null = null;

  let presetName = $state("");
  let locked = $state(false);
  let cycle = $state<CycleSetting>(loadCycleSetting());
  let blend = $state(loadBlendSetting());
  let sensitivity = $state(loadSensitivitySetting());
  let quality = $state<VisualizerQuality>(loadQualitySetting());
  let overlayVisible = $state(true);
  const banner = new VisualizerBanner();
  /** The controller is up and put a first preset on screen (e2e marker). */
  let ready = $state(false);
  /** Briefly surfaces the preset name whenever it changes. */
  let nameVisible = $state(false);

  // Preset browser (B2) — reactive mirrors of the controller's persisted sets.
  let browserOpen = $state(false);
  let presetSearch = $state("");
  let authorSearch = $state("");
  let packFilter = $state("all");
  let intensityFilter = $state<"all" | "calm" | "medium" | "intense">("all");
  let complexityFilter = $state<"all" | PresetComplexity>("all");
  let presetList = $state<PresetEntry[]>([]);
  let catalogProgress = $state<PresetCatalogProgress>({
    loadedPacks: 0,
    totalPacks: PRESET_PACK_COUNT,
    failedPacks: [],
  });
  let favorites = $state<Set<string>>(new Set());
  let blocked = $state<Set<string>>(new Set());
  let quarantined = $state<Set<string>>(new Set());
  let favoritesOnly = $state(false);
  /** Opt-in for the online Weekly presets; while off they are not even listed. */
  let remotePresets = $state(loadRemotePresetsSetting());
  let backupInput = $state<HTMLInputElement | null>(null);
  let backupStatus = $state("");
  let projectorPanelOpen = $state(false);
  let overlaySettings = $state(loadProjectorSettings());
  let overlays = $state<VisualizerOverlays | null>(null);

  // The panel here announces its changes as an app event; what the projector
  // changes arrives as a storage event.
  onMount(() => {
    let gone = false;
    let unlisten: UnlistenFn | undefined;
    const onStorage = (event: StorageEvent) => {
      if (event.key === PROJECTOR_SETTINGS_KEY) overlaySettings = loadProjectorSettings();
    };
    window.addEventListener("storage", onStorage);
    void listen(PROJECTOR_SETTINGS_EVENT, (event) => {
      overlaySettings = normalizeProjectorSettings(event.payload);
    }).then((fn) => {
      if (gone) fn();
      else unlisten = fn;
    });
    return () => {
      gone = true;
      unlisten?.();
      window.removeEventListener("storage", onStorage);
    };
  });

  const availablePresets = $derived(
    remotePresets ? presetList : presetList.filter((entry) => !entry.sourceUrl),
  );
  const packOptions = $derived([...new Set(availablePresets.map((entry) => entry.pack))].sort());

  const filteredPresets = $derived.by(() => {
    const q = presetSearch.trim().toLowerCase();
    const author = authorSearch.trim().toLowerCase();
    return availablePresets.filter((entry) => {
      if (q && !entry.name.toLowerCase().includes(q)) return false;
      if (author && !entry.author.toLowerCase().includes(author)) return false;
      if (packFilter !== "all" && entry.pack !== packFilter) return false;
      if (intensityFilter !== "all" && entry.intensity !== intensityFilter) return false;
      if (complexityFilter !== "all" && entry.complexity !== complexityFilter) return false;
      if (favoritesOnly && !favorites.has(entry.name)) return false;
      return true;
    });
  });

  const qualityLabel = (q: VisualizerQuality) =>
    q === "low" ? m.quality_low() : q === "high" ? m.quality_high() : m.quality_medium();

  let overlayTimer: ReturnType<typeof setTimeout> | undefined;
  let nameTimer: ReturnType<typeof setTimeout> | undefined;

  const currentTrackId = $derived(player.state.current?.itemId);

  function flashName(name: string) {
    presetName = name;
    if (name) ready = true;
    nameVisible = true;
    clearTimeout(nameTimer);
    nameTimer = setTimeout(() => (nameVisible = false), 4_000);
  }

  // Without a controller (still starting, or creation failed) the choice is
  // stored: the controller starts from it, or gets it once it is up.
  function setCycle(value: CycleSetting) {
    cycle = value;
    if (controller) controller.setCycle(value);
    else saveCycleSetting(value);
  }

  function setBlend(value: number) {
    blend = value;
    if (controller) controller.setBlend(value);
    else saveBlendSetting(value);
  }

  function setSensitivity(value: number) {
    sensitivity = value;
    controller?.setSensitivity(value);
  }

  function setQuality(value: VisualizerQuality) {
    quality = value;
    controller?.setQuality(value);
  }

  function setFavoritesOnly(on: boolean) {
    favoritesOnly = on;
    controller?.setFavoritesOnly(on);
  }

  function setRemotePresets(on: boolean) {
    // Without a controller (creation failed) the choice is still stored.
    remotePresets = controller
      ? controller.setRemotePresetsEnabled(on)
      : saveRemotePresetsSetting(on);
    if (packFilter !== "all" && !packOptions.includes(packFilter)) packFilter = "all";
  }

  function toggleFavorite(name: string) {
    controller?.toggleFavorite(name);
    favorites = new Set(controller?.favoriteNames() ?? []);
  }

  function toggleBlocked(name: string) {
    controller?.toggleBlocked(name);
    blocked = new Set(controller?.blockedNames() ?? []);
  }

  function selectPreset(name: string) {
    controller?.selectPreset(name);
    quarantined = new Set(controller?.quarantinedNames() ?? []);
  }

  function exportPreferences() {
    if (!controller) return;
    const blob = new Blob([controller.exportPreferences()], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "sonarune-visualizer-preferences.json";
    a.click();
    URL.revokeObjectURL(url);
    backupStatus = m.visualizer_backup_exported();
  }

  async function importPreferences(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || !controller) return;
    try {
      controller.importPreferences(await file.text());
      favorites = new Set(controller.favoriteNames());
      blocked = new Set(controller.blockedNames());
      backupStatus = m.visualizer_backup_imported();
      banner.clearNotice();
    } catch (cause) {
      banner.notice(
        m.visualizer_backup_error({
          message: cause instanceof Error ? cause.message : String(cause),
        }),
      );
    }
  }

  function clearQuarantine() {
    controller?.clearQuarantine();
    quarantined = new Set();
  }

  function screenshot() {
    const url = controller?.capture();
    if (!url) return;
    const a = document.createElement("a");
    a.href = url;
    a.download = "sonarune-visualizer.png";
    a.click();
  }

  function toggleLock() {
    locked = !locked;
    controller?.setLocked(locked);
  }

  function pokeOverlay() {
    overlayVisible = true;
    overlays?.poke();
    clearTimeout(overlayTimer);
    overlayTimer = setTimeout(() => (overlayVisible = false), OVERLAY_IDLE_MS);
  }

  function toggleFullscreen() {
    if (document.fullscreenElement) {
      document.exitFullscreen();
    } else {
      container?.requestFullscreen();
    }
  }

  // New track (unless locked) -> new preset, like Feishin.
  let lastTrackId: string | undefined;
  $effect(() => {
    const id = currentTrackId;
    if (id && lastTrackId && id !== lastTrackId) {
      controller?.onTrackChange(player.state.current?.name);
    }
    lastTrackId = id;
  });

  onMount(() => {
    let observer: ResizeObserver | undefined;
    let cancelled = false;

    (async () => {
      try {
        if (!canvas) return;
        controller = await VisualizerController.create(canvas, {
          onError: (message) => banner.error(message),
          onNotice: (message) => {
            banner.notice(message);
            quarantined = new Set(controller?.quarantinedNames() ?? []);
          },
          onPreset: flashName,
          onCatalog: (entries, progress) => {
            presetList = entries;
            catalogProgress = progress;
          },
          isCancelled: () => cancelled,
        }, "lead");
        // The factory checks `isCancelled` too, but teardown can land in the
        // window between its last check and this assignment — the controller
        // owns a WebGL context and an AudioWorklet, so a leaked one keeps
        // rendering after the route is gone.
        if (!controller) return; // creation was cancelled
        if (cancelled) {
          controller.destroy();
          controller = null;
          return;
        }
        controller.setLocked(locked);
        // Mirror the controller's persisted state into reactive UI state.
        presetList = controller.presetEntries();
        favorites = new Set(controller.favoriteNames());
        blocked = new Set(controller.blockedNames());
        quarantined = new Set(controller.quarantinedNames());
        favoritesOnly = controller.favoritesOnly;
        remotePresets = controller.remotePresetsEnabled;
        sensitivity = controller.sensitivity;
        quality = controller.quality;
        // A cycle or blend picked while the controller was starting is newer
        // than the stored one it started from.
        if (controller.cycle !== cycle) controller.setCycle(cycle);
        if (controller.blend !== blend) controller.setBlend(blend);
        observer = new ResizeObserver(() => {
          if (canvas && controller) controller.setSize(canvas.clientWidth, canvas.clientHeight);
        });
        if (container) observer.observe(container);
      } catch (e) {
        banner.error(errorCause(e));
      }
    })();

    pokeOverlay();

    return () => {
      cancelled = true;
      clearTimeout(overlayTimer);
      clearTimeout(nameTimer);
      banner.dismiss();
      observer?.disconnect();
      controller?.destroy();
      controller = null;
    };
  });

  // Preset metadata comes from the packs as raw enum values; render them
  // through the message catalog rather than shipping English into the UI.
  function intensityLabel(level: EnergyLevel): string {
    return level === "calm"
      ? m.visualizer_intensity_calm()
      : level === "intense"
        ? m.visualizer_intensity_intense()
        : m.visualizer_intensity_medium();
  }

  function complexityLabel(level: PresetComplexity): string {
    return level === "light"
      ? m.visualizer_complexity_light()
      : level === "heavy"
        ? m.visualizer_complexity_heavy()
        : m.visualizer_complexity_medium();
  }

</script>

<div
  bind:this={container}
  class="on-dark relative h-full min-h-0 bg-black [container-type:size]"
  onmousemove={pokeOverlay}
  role="presentation"
  data-testid="visualizer"
  data-ready={ready ? "true" : undefined}
>
  <canvas bind:this={canvas} class="h-full w-full"></canvas>
  <VisualizerOverlays bind:this={overlays} settings={overlaySettings} />

  {#if banner.message}
    <button
      class="absolute inset-x-0 top-4 mx-auto w-fit rounded-md border border-red-900 bg-red-950/80 px-3 py-2 text-left text-sm text-red-300"
      data-testid={banner.isError ? "visualizer-error" : "visualizer-notice"}
      onclick={() => banner.dismiss()}
      title={m.dismiss()}
    >
      {m.error_generic({ message: banner.message })}
    </button>
  {/if}

  <!-- Preset name flash: visible for a few seconds on every switch, even
       when the control overlay is hidden. -->
  <p
    class="pointer-events-none absolute left-5 top-4 max-w-[70%] truncate rounded-md bg-black/60 px-3 py-1 text-xs text-ink/90 transition-opacity duration-500
      {nameVisible ? 'opacity-100' : 'opacity-0'}"
    title={presetName}
  >
    {presetName}
  </p>

  <div
    class="absolute inset-x-0 bottom-0 flex items-center justify-between gap-4 bg-gradient-to-t from-black/80 to-transparent px-5 pb-4 pt-10 transition-opacity duration-300
      {overlayVisible ? 'opacity-100' : 'pointer-events-none opacity-0'}"
  >
    <div class="flex min-w-0 items-center gap-3">
      <p class="truncate text-xs text-ink/70" title={presetName}>{presetName}</p>
      <div class="flex shrink-0 items-center gap-1" role="group" aria-label={m.visualizer_cycle()}>
        <span class="text-xs text-ink/50">{m.visualizer_cycle()}</span>
        {#each CYCLE_OPTIONS as option (option)}
          <button
            class="rounded-md px-2 py-0.5 text-xs font-semibold transition-colors
              {cycle === option ? 'bg-ink/20 text-ink' : 'text-ink/60 hover:text-ink'}"
            onclick={() => setCycle(option)}
          >
            {option === "auto"
              ? m.visualizer_cycle_auto()
              : option === 0
                ? m.visualizer_cycle_off()
                : `${option}s`}
          </button>
        {/each}
      </div>
      <div class="flex shrink-0 items-center gap-1" role="group" aria-label={m.visualizer_blend()}>
        <span class="text-xs text-ink/50">{m.visualizer_blend()}</span>
        {#each BLEND_OPTIONS as option (option)}
          <button
            class="rounded-md px-2 py-0.5 text-xs font-semibold transition-colors
              {blend === option ? 'bg-ink/20 text-ink' : 'text-ink/60 hover:text-ink'}"
            onclick={() => setBlend(option)}
          >
            {option === 0 ? m.visualizer_blend_cut() : `${option}s`}
          </button>
        {/each}
      </div>
    </div>
    <div class="flex shrink-0 items-center gap-1">
      <button
        class="rounded-md p-2 transition-colors {projectorPanelOpen ? 'text-accent' : 'text-ink/70 hover:text-ink'}"
        onclick={() => {
          projectorPanelOpen = !projectorPanelOpen;
          if (projectorPanelOpen) browserOpen = false;
        }}
        aria-label={m.visualizer_projector()}
        title={m.visualizer_projector()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor" aria-hidden="true"><path d="M6.75 22a.75.75 0 0 1-.1-1.5H8.5V18H4.25c-1.2 0-2.17-.92-2.24-2.1L2 15.76V5.25c0-1.2.93-2.17 2.1-2.24L4.25 3h15.5c1.19 0 2.16.93 2.24 2.1v10.65c0 1.2-.92 2.17-2.09 2.25h-4.4v2.5h1.75a.75.75 0 0 1 .1 1.5H6.75M14 18h-4v2.5h4zm5.75-13.5H4.25c-.38 0-.7.28-.74.65l-.01.1v10.5c0 .38.28.7.65.75h15.6c.38 0 .7-.28.74-.65V5.25c0-.38-.27-.7-.64-.74z"/></svg>
      </button>
      <button
        class="rounded-md p-2 transition-colors {browserOpen ? 'text-accent' : 'text-ink/70 hover:text-ink'}"
        onclick={() => {
          browserOpen = !browserOpen;
          if (browserOpen) projectorPanelOpen = false;
        }}
        aria-label={m.visualizer_presets()}
        title={m.visualizer_presets()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M2 5.75c0-.41.34-.75.75-.75h15.5a.75.75 0 0 1 0 1.5H2.75A.75.75 0 0 1 2 5.75m0 13c0-.41.34-.75.75-.75h10.5a.75.75 0 0 1 0 1.5H2.75a.75.75 0 0 1-.75-.75m.75-7.25a.75.75 0 0 0 0 1.5h18.5a.75.75 0 0 0 0-1.5z"/></svg>
      </button>
      <button
        class="rounded-md p-2 text-ink/70 transition-colors hover:text-ink"
        onclick={screenshot}
        aria-label={m.visualizer_screenshot()}
        title={m.visualizer_screenshot()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M13.92 2.5c.8 0 1.54.43 1.94 1.11l.82 1.4h2.07C20.55 5 22 6.45 22 8.24v9.5c0 1.8-1.46 3.25-3.25 3.25H5.25A3.25 3.25 0 0 1 2 17.75v-9.5C2 6.45 3.46 5 5.25 5h2.08l.88-1.42a2.3 2.3 0 0 1 1.91-1.08zm0 1.5h-3.8q-.34 0-.57.27l-.07.1-1.1 1.77a.8.8 0 0 1-.63.36h-2.5c-.97 0-1.75.78-1.75 1.75v9.5c0 .97.78 1.75 1.75 1.75h13.5c.97 0 1.75-.78 1.75-1.75v-9.5c0-.97-.78-1.75-1.75-1.75h-2.5a.8.8 0 0 1-.65-.37l-1.03-1.76a.8.8 0 0 0-.65-.37M12 8a4.5 4.5 0 1 1 0 9 4.5 4.5 0 0 1 0-9m0 1.5a3 3 0 1 0 0 6 3 3 0 0 0 0-6"/></svg>
      </button>
      <button
        class="rounded-md p-2 text-ink/70 transition-colors hover:text-ink"
        onclick={() => controller?.nextPreset()}
        aria-label={m.visualizer_next_preset()}
        title={m.visualizer_next_preset()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M3 4.75c0-1.4 1.58-2.24 2.74-1.44l10.5 7.2c1 .68 1.01 2.17 0 2.87l-10.5 7.3A1.75 1.75 0 0 1 3 19.25zm18-1a.75.75 0 0 0-1.5 0v16.5a.75.75 0 0 0 1.5 0z"/></svg>
      </button>
      <button
        class="rounded-md p-2 transition-colors {locked ? 'text-accent' : 'text-ink/70 hover:text-ink'}"
        onclick={toggleLock}
        aria-label={m.visualizer_lock()}
        title={m.visualizer_lock()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M12 1a5 5 0 0 1 5 5v2.01c1.68.13 3 1.53 3 3.24v7.5c0 1.8-1.46 3.25-3.25 3.25h-9.5A3.25 3.25 0 0 1 4 18.75v-7.5a3.25 3.25 0 0 1 3-3.24V6a5 5 0 0 1 5-5M7.25 9.5c-.97 0-1.75.78-1.75 1.75v7.5c0 .97.78 1.75 1.75 1.75h9.5c.97 0 1.75-.78 1.75-1.75v-7.5c0-.97-.78-1.75-1.75-1.75zM12 13.75a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5M12 2.5A3.5 3.5 0 0 0 8.5 6v2h7V6A3.5 3.5 0 0 0 12 2.5"/></svg>
      </button>
      <button
        class="rounded-md p-2 text-ink/70 transition-colors hover:text-ink"
        onclick={toggleFullscreen}
        aria-label={m.visualizer_fullscreen()}
        title={m.visualizer_fullscreen()}
      >
        <svg viewBox="0 0 24 24" class="h-4.5 w-4.5" fill="currentColor"><path d="M4.5 5.75c0-.69.56-1.25 1.25-1.25h2a.75.75 0 0 0 0-1.5h-2A2.75 2.75 0 0 0 3 5.75v2a.75.75 0 0 0 1.5 0zm0 12.5c0 .69.56 1.25 1.25 1.25h2a.75.75 0 0 1 0 1.5h-2A2.75 2.75 0 0 1 3 18.25v-2a.75.75 0 0 1 1.5 0zM18.25 4.5c.69 0 1.25.56 1.25 1.25v2a.75.75 0 0 0 1.5 0v-2A2.75 2.75 0 0 0 18.25 3h-2a.75.75 0 0 0 0 1.5zm1.25 13.75c0 .69-.56 1.25-1.25 1.25h-2a.75.75 0 0 0 0 1.5h2A2.75 2.75 0 0 0 21 18.25v-2a.75.75 0 0 0-1.5 0z"/></svg>
      </button>
    </div>
  </div>

  {#if projectorPanelOpen}
    <VisualizerProjectorPanel onclose={() => (projectorPanelOpen = false)} />
  {/if}

  {#if browserOpen}
    <aside class="absolute inset-y-0 right-0 z-10 flex w-80 max-w-[85vw] flex-col bg-black/85 backdrop-blur-sm">
      <div class="flex items-center justify-between px-4 py-3">
        <h2 class="text-sm font-semibold text-ink">{m.visualizer_presets()}</h2>
        <button
          class="flex h-7 w-7 items-center justify-center rounded-full text-ink/60 transition-colors hover:bg-ink/10 hover:text-ink"
          onclick={() => (browserOpen = false)}
          aria-label={m.dismiss()}
          title={m.dismiss()}
        >
          <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true"><path d="m4.4 4.55.07-.08a.75.75 0 0 1 .98-.07l.08.07L12 10.94l6.47-6.47a.75.75 0 1 1 1.06 1.06L13.06 12l6.47 6.47c.27.27.3.68.07.98l-.07.08a.75.75 0 0 1-.98.07l-.08-.07L12 13.06l-6.47 6.47a.75.75 0 0 1-1.06-1.06L10.94 12 4.47 5.53a.75.75 0 0 1-.07-.98l.07-.08z"/></svg>
        </button>
      </div>

      <div class="space-y-3 border-b border-edge px-4 pb-3">
        <div>
          <p class="mb-1 text-xs text-ink/50">{m.visualizer_quality()}</p>
          <div class="flex gap-1">
            {#each QUALITY_OPTIONS as q (q)}
              <button
                class="rounded-md px-2.5 py-0.5 text-xs font-semibold transition-colors
                  {quality === q ? 'bg-ink/20 text-ink' : 'text-ink/60 hover:text-ink'}"
                onclick={() => setQuality(q)}
              >
                {qualityLabel(q)}
              </button>
            {/each}
          </div>
        </div>
        <div>
          <p class="mb-1 text-xs text-ink/50">
            {m.visualizer_sensitivity()} · {sensitivity.toFixed(1)}×
          </p>
          <input
            type="range"
            min="0.5"
            max="3"
            step="0.1"
            value={sensitivity}
            oninput={(e) => setSensitivity(Number((e.currentTarget as HTMLInputElement).value))}
            class="w-full accent-accent"
          />
        </div>
        <label class="flex items-center gap-2 text-xs text-ink/80">
          <input
            type="checkbox"
            checked={favoritesOnly}
            onchange={(e) => setFavoritesOnly((e.currentTarget as HTMLInputElement).checked)}
            class="accent-accent"
          />
          {m.visualizer_favorites_only()}
        </label>
        <div>
          <label class="flex items-center gap-2 text-xs text-ink/80">
            <input
              type="checkbox"
              checked={remotePresets}
              onchange={(e) => setRemotePresets((e.currentTarget as HTMLInputElement).checked)}
              class="accent-accent"
              aria-describedby="visualizer-remote-presets-warning"
            />
            {m.visualizer_remote_presets()}
          </label>
          <p id="visualizer-remote-presets-warning" class="mt-1 pl-5 text-xs leading-snug text-ink/60">
            {m.visualizer_remote_presets_warning()}
          </p>
        </div>
        <div class="flex items-center justify-between text-xs text-ink/50">
          <span>{m.visualizer_catalog_count({ filtered: filteredPresets.length, total: availablePresets.length })}</span>
          <span>
            {catalogProgress.loadedPacks}/{catalogProgress.totalPacks} {m.visualizer_packs()}
          </span>
        </div>
        <input
          type="search"
          placeholder={m.visualizer_search_presets()}
          bind:value={presetSearch}
          class="w-full rounded-md bg-ink/10 px-3 py-1.5 text-xs text-ink outline-none placeholder:text-ink/40 focus:bg-ink/15"
        />
        <input
          type="search"
          placeholder={m.visualizer_search_author()}
          bind:value={authorSearch}
          class="w-full rounded-md bg-ink/10 px-3 py-1.5 text-xs text-ink outline-none placeholder:text-ink/40 focus:bg-ink/15"
        />
        <div class="grid grid-cols-2 gap-2">
          <select
            bind:value={packFilter}
            aria-label={m.visualizer_pack()}
            class="min-w-0 rounded-md bg-ink/10 px-2 py-1.5 text-xs text-ink outline-none"
          >
            <option value="all">{m.visualizer_all_packs()}</option>
            {#each packOptions as pack (pack)}
              <option value={pack}>{pack}</option>
            {/each}
          </select>
          <select
            bind:value={intensityFilter}
            aria-label={m.visualizer_energy()}
            class="min-w-0 rounded-md bg-ink/10 px-2 py-1.5 text-xs text-ink outline-none"
          >
            <option value="all">{m.visualizer_all_energy()}</option>
            <option value="calm">{m.visualizer_energy_calm()}</option>
            <option value="medium">{m.visualizer_energy_medium()}</option>
            <option value="intense">{m.visualizer_energy_intense()}</option>
          </select>
          <select
            bind:value={complexityFilter}
            aria-label={m.visualizer_complexity()}
            class="min-w-0 rounded-md bg-ink/10 px-2 py-1.5 text-xs text-ink outline-none"
          >
            <option value="all">{m.visualizer_all_complexity()}</option>
            <option value="light">{m.visualizer_complexity_light()}</option>
            <option value="medium">{m.visualizer_complexity_medium()}</option>
            <option value="heavy">{m.visualizer_complexity_heavy()}</option>
          </select>
          <div class="flex gap-1">
            <button
              class="flex-1 rounded-md bg-ink/10 px-2 py-1 text-xs text-ink/70 hover:bg-ink/15 hover:text-ink"
              onclick={exportPreferences}
              title={m.visualizer_backup_export()}
            >{m.visualizer_backup_export()}</button>
            <button
              class="flex-1 rounded-md bg-ink/10 px-2 py-1 text-xs text-ink/70 hover:bg-ink/15 hover:text-ink"
              onclick={() => backupInput?.click()}
              title={m.visualizer_backup_import()}
            >{m.visualizer_backup_import()}</button>
          </div>
        </div>
        <input
          bind:this={backupInput}
          class="hidden"
          type="file"
          accept="application/json,.json"
          onchange={importPreferences}
        />
        {#if quarantined.size > 0}
          <button
            class="text-left text-xs text-amber-300/80 hover:text-amber-200"
            onclick={clearQuarantine}
          >
            {(quarantined.size === 1
              ? m.visualizer_quarantine_clear_one
              : m.visualizer_quarantine_clear_many)({ count: quarantined.size })}
          </button>
        {/if}
        {#if catalogProgress.failedPacks.length > 0}
          <p class="text-xs text-amber-300/80">
            {m.visualizer_pack_failures({ packs: catalogProgress.failedPacks.join(", ") })}
          </p>
        {/if}
        {#if backupStatus}<p class="text-xs text-emerald-300/80">{backupStatus}</p>{/if}
      </div>

      <div class="min-h-0 flex-1 p-2">
        <VList
          data={filteredPresets}
          style="height: 100%;"
          getKey={(entry) => entry.name}
        >
          {#snippet children(entry)}
            <div
              class="group flex h-[50px] items-center gap-1 rounded-md pr-1
                {entry.name === presetName ? 'bg-ink/15' : 'hover:bg-ink/10'}
                {blocked.has(entry.name) ? 'opacity-40' : ''}"
            >
              <button
                class="min-w-0 flex-1 py-1 pl-2 text-left"
                onclick={() => selectPreset(entry.name)}
                title={entry.name}
              >
                <span class="block truncate text-xs text-ink">{entry.name}</span>
                <span class="block truncate text-xs text-ink/45">
                  {entry.pack} · {entry.author} · {intensityLabel(entry.intensity)} ·
                  {complexityLabel(entry.complexity)}
                </span>
              </button>
              <button
                class="rounded p-1 {favorites.has(entry.name) ? 'text-accent' : 'text-ink/40 hover:text-ink'}"
                onclick={() => toggleFavorite(entry.name)}
                aria-label={m.favorite_toggle()}
                title={m.favorite_toggle()}
              >
                <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor" aria-hidden="true"><path d="M10.79 3.1c.5-1 1.92-1 2.42 0l2.36 4.78 5.27.77c1.1.16 1.55 1.52.75 2.3l-3.82 3.72.9 5.25a1.35 1.35 0 0 1-1.96 1.42L12 18.86l-4.72 2.48a1.35 1.35 0 0 1-1.96-1.42l.9-5.25-3.81-3.72c-.8-.78-.36-2.14.75-2.3l5.27-.77z"/></svg>
              </button>
              <button
                class="rounded p-1 {blocked.has(entry.name) ? 'text-red-400' : 'text-ink/40 hover:text-ink'}"
                onclick={() => toggleBlocked(entry.name)}
                aria-label={m.visualizer_hide()}
                title={m.visualizer_hide()}
              >
                <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor" aria-hidden="true"><path d="M2.22 2.22a.75.75 0 0 0-.07.98l.07.08 4.03 4.03a10 10 0 0 0-3.95 5.75.75.75 0 0 0 1.45.37 8.5 8.5 0 0 1 3.58-5.04l1.81 1.81A3.99 3.99 0 0 0 12 17c1.09 0 2.08-.43 2.8-1.14l5.92 5.92a.75.75 0 0 0 1.13-.98l-.07-.08-6.11-6.11-1.2-1.2-2.87-2.87-2.88-2.88-1.13-1.13-4.31-4.31a.75.75 0 0 0-1.06 0m7.98 9.05 3.54 3.53A2.5 2.5 0 0 1 9.5 13c0-.67.27-1.28.7-1.73M12 5.5a10 10 0 0 0-2.89.42l1.24 1.24a8.5 8.5 0 0 1 9.9 6.27.75.75 0 0 0 1.45-.36A10 10 0 0 0 12 5.5m.2 3.5 3.8 3.81a4 4 0 0 0-3.8-3.8"/></svg>
              </button>
            </div>
          {/snippet}
        </VList>
      </div>
    </aside>
  {/if}
</div>
