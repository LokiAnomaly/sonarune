<script lang="ts">
  import { fly } from "svelte/transition";
  import { m } from "#lib/paraglide/messages.js";
  import { toast, type ToastKind } from "#lib/state/toast.svelte.js";

  // 24x24 paths: check, info circle, warning triangle.
  const ICONS: Record<ToastKind, string> = {
    success: "M4.53 12.97a.75.75 0 0 0-1.06 1.06l4.5 4.5c.3.3.77.3 1.06 0l11-11a.75.75 0 0 0-1.06-1.06L8.5 16.94z",
    info: "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20m0 1.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17m0 7c.41 0 .75.34.75.75v5a.75.75 0 0 1-1.5 0v-5c0-.41.34-.75.75-.75M12 9a1 1 0 1 0 0-2 1 1 0 0 0 0 2",
    error: "M9.14 3.7a3.25 3.25 0 0 1 5.72 0l6.74 12.5a3.25 3.25 0 0 1-2.86 4.8H5.25a3.25 3.25 0 0 1-2.86-4.8zm4.4.72a1.75 1.75 0 0 0-3.08 0L3.7 16.92a1.75 1.75 0 0 0 1.54 2.58h13.5a1.75 1.75 0 0 0 1.53-2.58zM12 15a1 1 0 1 1 0 2 1 1 0 0 1 0-2m0-7.5c.41 0 .75.34.75.75v4.5a.75.75 0 0 1-1.5 0v-4.5c0-.41.34-.75.75-.75",
  };
  const TONE: Record<ToastKind, string> = {
    success: "text-accent",
    info: "text-ink-muted",
    error: "text-red-400",
  };
</script>

<!-- Always mounted: a live region has to exist before text lands in it, or
     screen readers never announce the first toast. -->
<div
  class="pointer-events-none fixed bottom-28 left-1/2 z-50 flex -translate-x-1/2 flex-col items-center gap-2"
  role="status"
  aria-live="polite"
>
  {#each toast.toasts as t (t.id)}
    <button
      class="overlay pointer-events-auto flex items-center gap-2 rounded-lg py-2 pr-4 pl-3 text-sm font-medium
        {t.kind === 'error' ? 'border border-red-500/40' : ''}"
      onclick={() => toast.dismiss(t.id)}
      title={m.dismiss()}
      transition:fly={{ y: 14, duration: 240 }}
    >
      <svg viewBox="0 0 24 24" class="h-4 w-4 shrink-0 {TONE[t.kind]}" fill="currentColor" aria-hidden="true">
        <path d={ICONS[t.kind]} />
      </svg>
      <span>{t.message}</span>
    </button>
  {/each}
</div>
