<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";

  // Shown at the top of a scrolled list when the server library changed, so a
  // deep scroll position isn't yanked away — the user refreshes when ready.
  let { onrefresh }: { onrefresh: () => void } = $props();
</script>

<button
  class="fixed left-1/2 top-4 z-40 flex -translate-x-1/2 items-center gap-2 rounded-md bg-accent px-4 py-1.5 text-sm font-semibold text-(--color-on-accent) shadow-xl transition-transform hover:scale-105"
  onclick={onrefresh}
>
  <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
    <path d="M12 4.5a7.5 7.5 0 1 0 7.42 6.4c-.07-.46.26-.9.72-.9.37 0 .7.26.76.62q.1.67.1 1.38a9 9 0 1 1-3-6.7V4.24a.75.75 0 0 1 1.5 0v3c0 .41-.34.75-.75.75h-3a.75.75 0 0 1 0-1.5h1.35a7.5 7.5 0 0 0-5.1-2" />
  </svg>
  {m.new_music_available()}
</button>
