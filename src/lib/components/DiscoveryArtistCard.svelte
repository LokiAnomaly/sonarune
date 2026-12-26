<script lang="ts">
  import { api } from "#lib/api.js";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import { player } from "#lib/state/player.svelte.js";
  import type { ArtistDto } from "#lib/types.js";

  let { artist }: { artist: ArtistDto } = $props();
</script>

<a
  href="/artist/{artist.id}"
  class="group block min-w-0 rounded-lg bg-card p-3 text-center transition-colors duration-200 hover:bg-panel-2"
>
  <div class="relative overflow-hidden rounded-full shadow-lg">
    <Cover
      itemId={artist.id}
      tag={artist.imageTag}
      size={360}
      alt={artist.name}
      blurhash={artist.imageBlurHash}
      round
    />
    <button
      class="absolute right-2 bottom-2 flex h-10 w-10 translate-y-2 items-center justify-center rounded-full bg-accent text-(--color-on-accent) opacity-0 shadow-xl transition-all group-hover:translate-y-0 group-hover:opacity-100 focus-visible:translate-y-0 focus-visible:opacity-100"
      onclick={(event) => {
        event.preventDefault();
        event.stopPropagation();
        player.run(api.playInstantMix(artist.id));
      }}
      aria-label={m.album_instant_mix()}
      title={m.album_instant_mix()}
    >
      <svg viewBox="0 0 24 24" class="h-5 w-5" fill="currentColor" aria-hidden="true">
        <path d="M19.28 4.72a.75.75 0 1 0-1.06 1.06L19.44 7h-.19c-3.92 0-6.42 2.3-8.7 4.39l-.06.06C8.15 13.6 6.04 15.5 2.75 15.5a.75.75 0 0 0 0 1.5c3.92 0 6.42-2.3 8.7-4.39l.06-.06c2.34-2.15 4.45-4.05 7.74-4.05h.19l-1.22 1.22a.75.75 0 1 0 1.06 1.06l2.5-2.5a.75.75 0 0 0 0-1.06zM2.75 7c3.25 0 5.52 1.58 7.5 3.31l-.3.28-.13.12-.68.62C7.28 9.73 5.4 8.5 2.75 8.5a.75.75 0 1 1 0-1.5m16.5 10c-3.25 0-5.52-1.58-7.5-3.31l.3-.28.13-.12.68-.62c1.86 1.6 3.74 2.83 6.39 2.83h.19l-1.22-1.22a.75.75 0 0 1 1.06-1.06l2.5 2.5a.75.75 0 0 1 0 1.06l-2.5 2.5a.75.75 0 1 1-1.06-1.06L19.44 17z" />
      </svg>
    </button>
  </div>
  <p class="mt-3 truncate text-sm font-semibold">{artist.name}</p>
  <p class="mt-0.5 text-xs font-medium text-ink-muted">{m.artist_eyebrow()}</p>
</a>
