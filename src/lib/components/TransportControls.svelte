<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { hasNext } from "#lib/queueOrder.js";
  import { player } from "#lib/state/player.svelte.js";

  interface Props {
    /** "lg" is the now-playing view's larger transport. */
    size?: "sm" | "lg";
  }

  let { size = "sm" }: Props = $props();

  const s = $derived(player.state);
  const playing = $derived(player.playing);
  // Walks the play order, so it follows the queue and the repeat mode only,
  // not every state tick.
  const repeat = $derived(player.state.repeat);
  const canGoNext = $derived(hasNext(player.queue, repeat));
  const lg = $derived(size === "lg");
  const icon = $derived(lg ? "h-6 w-6" : "h-5 w-5");
  const smallIcon = $derived(lg ? "h-5 w-5" : "h-4.5 w-4.5");

  const shuffleLabel = $derived(
    s.shuffleMode === "albums"
      ? m.player_shuffle_albums()
      : s.shuffleMode === "tracks"
        ? m.player_shuffle_tracks()
        : m.player_shuffle_off(),
  );
  const repeatTitle = $derived(
    s.repeat === "one"
      ? m.player_repeat_one()
      : s.repeat === "all"
        ? m.player_repeat_all()
        : m.player_repeat_off(),
  );
</script>

<div class="flex items-center {lg ? 'gap-5' : 'gap-2'}">
  <button
    class="rounded-md p-2 transition-colors disabled:opacity-40 {s.shuffle
      ? 'text-accent hover:text-accent-hover'
      : 'text-ink-muted hover:text-ink'}"
    onclick={() => player.run(player.toggleShuffle())}
    disabled={s.queueLen === 0}
    aria-label={shuffleLabel}
    title={shuffleLabel}
  >
    <svg viewBox="0 0 24 24" class={smallIcon} fill="currentColor" aria-hidden="true"><path d="M19.28 4.72a.75.75 0 1 0-1.06 1.06L19.44 7h-.19c-3.92 0-6.42 2.3-8.7 4.39l-.06.06C8.15 13.6 6.04 15.5 2.75 15.5a.75.75 0 0 0 0 1.5c3.92 0 6.42-2.3 8.7-4.39l.06-.06c2.34-2.15 4.45-4.05 7.74-4.05h.19l-1.22 1.22a.75.75 0 1 0 1.06 1.06l2.5-2.5a.75.75 0 0 0 0-1.06zM2.75 7c3.25 0 5.52 1.58 7.5 3.31l-.3.28-.13.12-.68.62C7.28 9.73 5.4 8.5 2.75 8.5a.75.75 0 1 1 0-1.5m16.5 10c-3.25 0-5.52-1.58-7.5-3.31l.3-.28.13-.12.68-.62c1.86 1.6 3.74 2.83 6.39 2.83h.19l-1.22-1.22a.75.75 0 0 1 1.06-1.06l2.5 2.5a.75.75 0 0 1 0 1.06l-2.5 2.5a.75.75 0 1 1-1.06-1.06L19.44 17z"/></svg>
    {#if s.shuffleMode === "albums"}
      <span class="-ml-1 rounded bg-accent px-1 text-[8px] font-black leading-3 text-(--color-on-accent)" aria-hidden="true">A</span>
    {/if}
  </button>
  <button
    class="rounded-md p-2 text-ink-muted transition-colors hover:text-ink disabled:opacity-40"
    onclick={() => player.run(player.prev())}
    disabled={!s.current}
    aria-label={m.player_previous()}
    title={m.player_previous()}
  >
    <svg viewBox="0 0 24 24" class={icon} fill="currentColor" aria-hidden="true"><path d="M3 3.75a.75.75 0 0 1 1.5 0v16.5a.75.75 0 0 1-1.5 0zm18 1c0-1.4-1.58-2.24-2.74-1.44l-10.5 7.2a1.75 1.75 0 0 0 0 2.87l10.5 7.3c1.15.81 2.74-.02 2.74-1.43z"/></svg>
  </button>
  <button
    class="flex items-center justify-center rounded-full bg-ink text-(--color-base) transition-transform hover:scale-105 disabled:opacity-40
      {lg ? 'h-14 w-14' : 'h-9 w-9'}"
    onclick={() => player.run(player.toggle())}
    disabled={!s.current && s.queueLen === 0}
    aria-label={playing ? m.player_pause() : m.player_play()}
  >
    {#if playing}
      <svg viewBox="0 0 24 24" class={lg ? "h-7 w-7" : "h-4.5 w-4.5"} fill="currentColor" aria-hidden="true"><path d="M5.75 3C4.78 3 4 3.78 4 4.75v14.5c0 .97.78 1.75 1.75 1.75h3.5c.96 0 1.75-.78 1.75-1.75V4.75C11 3.78 10.2 3 9.25 3zm9 0C13.78 3 13 3.78 13 4.75v14.5c0 .97.78 1.75 1.75 1.75h3.5c.96 0 1.75-.78 1.75-1.75V4.75C20 3.78 19.2 3 18.25 3z"/></svg>
    {:else}
      <svg viewBox="0 0 24 24" class={lg ? "h-7 w-7" : "h-4.5 w-4.5"} fill="currentColor" aria-hidden="true"><path d="M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z"/></svg>
    {/if}
  </button>
  <button
    class="rounded-md p-2 text-ink-muted transition-colors hover:text-ink disabled:opacity-40"
    onclick={() => player.run(player.next())}
    disabled={!s.current || !canGoNext}
    aria-label={m.player_next()}
    title={m.player_next()}
  >
    <svg viewBox="0 0 24 24" class={icon} fill="currentColor" aria-hidden="true"><path d="M3 4.75c0-1.4 1.58-2.24 2.74-1.44l10.5 7.2c1 .68 1.01 2.17 0 2.87l-10.5 7.3A1.75 1.75 0 0 1 3 19.25zm18-1a.75.75 0 0 0-1.5 0v16.5a.75.75 0 0 0 1.5 0z"/></svg>
  </button>
  <button
    class="relative rounded-md p-2 transition-colors disabled:opacity-40 {s.repeat !== 'off'
      ? 'text-accent hover:text-accent-hover'
      : 'text-ink-muted hover:text-ink'}"
    onclick={() => player.run(player.cycleRepeat())}
    disabled={s.queueLen === 0}
    aria-label={m.player_repeat()}
    title={repeatTitle}
  >
    <svg viewBox="0 0 24 24" class={smallIcon} fill="currentColor" aria-hidden="true"><path d="m14.61 2.47-.08-.07a.75.75 0 0 0-.98.07l-.07.08c-.22.3-.2.72.07.98l1.97 1.98H8.27a6.51 6.51 0 0 0-4.58 10.92l.07.06q.2.18.49.18a.75.75 0 0 0 .6-1.2l-.2-.24A5 5 0 0 1 8.5 7.02h6.88l-1.83 1.84-.07.07c-.22.3-.2.72.07 1 .3.29.77.29 1.06 0l3.18-3.2.07-.08c.22-.3.2-.72-.07-.99zm5.62 5.1a.75.75 0 0 0-1.05 1.07 5.01 5.01 0 0 1-3.68 8.41H8.56l1.9-1.9.08-.1c.2-.26.2-.63 0-.9l-.08-.07-.08-.08a.75.75 0 0 0-.9.01l-.08.07-3.18 3.2-.07.08c-.2.26-.2.63 0 .9l.07.08 3.18 3.19.09.07c.29.22.7.2.97-.07s.3-.7.07-.99l-.07-.07-1.9-1.91h7.17A6.51 6.51 0 0 0 20.3 7.63z"/></svg>
    {#if s.repeat === "one"}
      <span class="absolute right-1 bottom-1 text-[9px] font-bold leading-none" aria-hidden="true">1</span>
    {/if}
  </button>
</div>
