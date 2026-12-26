<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { m } from "#lib/paraglide/messages.js";
  import BrandMark from "#lib/components/BrandMark.svelte";
  import { brand } from "#lib/state/brand.svelte.js";

  const win = getCurrentWindow();

  /** Windows swaps the maximize button for a restore button; mirror that. */
  let maximized = $state(false);

  /** On Windows 11 a native overlay sits on the maximize button for the snap
   *  layout flyout (shell.rs). It takes the mouse, so it reports the hover. */
  let snapHover = $state(false);

  $effect(() => {
    let unlisten: (() => void) | null = null;
    let gone = false;
    void listen<boolean>("snap:hover", (event) => (snapHover = event.payload)).then((fn) => {
      if (gone) fn();
      else unlisten = fn;
    });
    return () => {
      gone = true;
      unlisten?.();
    };
  });

  $effect(() => {
    let unlisten: (() => void) | null = null;
    let gone = false;
    const sync = () =>
      void win.isMaximized().then((v) => {
        maximized = v;
        document.documentElement.toggleAttribute("data-maximized", v);
      });
    sync();
    void win.onResized(sync).then((fn) => {
      // The listener may only arrive after the component is already gone.
      if (gone) fn();
      else unlisten = fn;
    });
    return () => {
      gone = true;
      unlisten?.();
    };
  });
</script>

<!-- Custom title bar for the frameless window. The whole strip is the drag
     region; the window controls sit on the right, as on Windows. -->
<div class="tb flex h-8 shrink-0 items-center justify-end" data-tauri-drag-region>
  {#if brand.inTitleBar}
    <!-- No pointer events: a press on it has to drag the window. -->
    <div class="pointer-events-none mr-auto flex min-w-0 items-center gap-2 pl-4">
      <div class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-accent">
        <BrandMark class="h-2.5 w-2.5 text-(--color-on-accent)" />
      </div>
      <span class="truncate text-xs">{m.app_name()}</span>
    </div>
  {/if}
  <button
    class="ctl"
    onclick={() => win.minimize()}
    aria-label={m.window_minimize()}
    title={m.window_minimize()}
  >
    <svg viewBox="0 0 10 10" class="glyph" aria-hidden="true">
      <path d="M0 5h10" />
    </svg>
  </button>
  <button
    class={['ctl', { hover: snapHover }]}
    onclick={() => win.toggleMaximize()}
    aria-label={maximized ? m.window_restore() : m.window_maximize()}
    title={maximized ? m.window_restore() : m.window_maximize()}
  >
    <svg viewBox="0 0 10 10" class="glyph" aria-hidden="true">
      {#if maximized}
        <path d="M2.6 2.6V1.4a.9.9 0 0 1 .9-.9h5.1a.9.9 0 0 1 .9.9v5.1a.9.9 0 0 1-.9.9H7.4" />
        <rect x="0.5" y="2.6" width="6.9" height="6.9" rx="0.9" />
      {:else}
        <rect x="0.5" y="0.5" width="9" height="9" rx="0.9" />
      {/if}
    </svg>
  </button>
  <button
    class="ctl ctl-close"
    onclick={() => win.close()}
    aria-label={m.window_close()}
    title={m.window_close()}
  >
    <svg viewBox="0 0 10 10" class="glyph" aria-hidden="true">
      <path d="M0.5 0.5l9 9M9.5 0.5l-9 9" />
    </svg>
  </button>
</div>

<style>
  .tb {
    -webkit-app-region: drag;
  }
  /* 46x32 is the Windows hit area. The app-root's rounded corner clips the
     close button's hover, which is what every rounded Windows window does. */
  .ctl {
    -webkit-app-region: no-drag;
    display: grid;
    place-items: center;
    width: 46px;
    height: 32px;
    color: var(--color-ink-muted);
    transition:
      background-color 0.12s ease,
      color 0.12s ease;
  }
  .ctl:hover,
  .ctl.hover {
    background-color: var(--color-panel-2);
    color: var(--color-ink);
  }
  .ctl-close:hover {
    background-color: var(--color-window-close);
    color: var(--color-ink);
  }
  .glyph {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
  }
</style>
