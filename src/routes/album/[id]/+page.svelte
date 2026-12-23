<script lang="ts">
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { api, formatDuration } from "#lib/api.js";
  import { apiLibrary } from "#lib/api/library.js";
  import { errorCause, errorMessage, isNotFound } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import CoverBackdrop from "#lib/components/CoverBackdrop.svelte";
  import ArtistLinks from "#lib/components/ArtistLinks.svelte";
  import AddToPlaylistMenu from "#lib/components/AddToPlaylistMenu.svelte";
  import ContextMenu, { type ContextMenuItem } from "#lib/components/ContextMenu.svelte";
  import SongInfo from "#lib/components/SongInfo.svelte";
  import { contextMenuKey, menuPoint } from "#lib/menu.js";
  import { activatesRow } from "#lib/rowKeys.js";
  import { deleteAcknowledgement } from "#lib/deleteConfirm.js";
  import { deleteTracks, trackMenuItems } from "#lib/trackMenu.js";
  import { startDrag } from "#lib/dragToPlaylist.js";
  import MetadataEditor from "#lib/components/MetadataEditor.svelte";
  import { player } from "#lib/state/player.svelte.js";
  import { session } from "#lib/state/session.svelte.js";
  import { confirm } from "#lib/state/confirm.svelte.js";
  import { toast } from "#lib/state/toast.svelte.js";
  import { library } from "#lib/state/library.svelte.js";
  import { swrGet, swrSet, swrDelete } from "#lib/swr.js";
  import type { AlbumDetail, TrackDto } from "#lib/types.js";

  let detail = $state<AlbumDetail | null>(null);
  let error = $state<string | null>(null);
  let addTo = $state<{ x: number; y: number; trackIds: string[]; trigger?: HTMLElement } | null>(null);
  let edit = $state<{ itemId: string; name: string } | null>(null);
  let menu = $state<{ x: number; y: number; items: ContextMenuItem[] } | null>(null);
  let info = $state<{ itemId: string; name: string; playCount: number } | null>(null);

  const albumId = $derived(page.params.id!);
  const currentTrackId = $derived(player.state.current?.itemId);

  // Re-fetch after a metadata edit so the album/track rows reflect the change.
  function reloadAlbum() {
    const id = albumId;
    api
      .getAlbum(id)
      .then((d) => {
        swrSet(`album:${id}`, d);
        if (id === page.params.id) detail = d;
      })
      .catch(() => {});
  }

  $effect(() => {
    const id = albumId;
    const key = `album:${id}`;
    // Show the cached album immediately, then revalidate in the background.
    detail = swrGet<AlbumDetail>(key) ?? null;
    error = null;
    api
      .getAlbum(id)
      .then((d) => {
        swrSet(key, d);
        if (id === page.params.id) detail = d;
      })
      .catch((e) => {
        if (id !== page.params.id) return;
        const msg = errorCause(e);
        // Removed on the server: drop the cached ghost so its Play button
        // doesn't linger. Otherwise (offline/transient) keep the stale copy.
        if (isNotFound(e)) {
          swrDelete(key);
          detail = null;
          error = msg;
        } else if (!detail) {
          error = msg;
        }
      });
  });

  // Nothing to show after a failed load (server down, album not cached): try
  // again when the library is poked — the offline banner's Retry and the
  // recovery after an outage do that (net.svelte.ts).
  $effect(() => {
    void library.revision;
    untrack(() => {
      if (!error || detail) return;
      const id = albumId;
      api
        .getAlbum(id)
        .then((d) => {
          swrSet(`album:${id}`, d);
          if (id !== page.params.id) return;
          detail = d;
          error = null;
        })
        .catch(() => {});
    });
  });

  const trackCount = $derived(detail?.tracks.length ?? 0);

  type TrackRow =
    | { kind: "disc"; disc: number }
    | { kind: "track"; track: TrackDto; index: number };

  // Group tracks under "Disc N" headers when the album spans multiple discs.
  // Tracks keep their global index so play/enqueue stay correct.
  const trackRows = $derived.by((): TrackRow[] => {
    const tracks = detail?.tracks ?? [];
    const multiDisc = new Set(tracks.map((t) => t.discNumber ?? 1)).size > 1;
    const rows: TrackRow[] = [];
    let lastDisc: number | null = null;
    tracks.forEach((track, index) => {
      const disc = track.discNumber ?? 1;
      if (multiDisc && disc !== lastDisc) {
        rows.push({ kind: "disc", disc });
        lastDisc = disc;
      }
      rows.push({ kind: "track", track, index });
    });
    return rows;
  });

  // Heart-shaped SVG paths (filled / outline).
  const HEART_ON =
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6";
  const HEART_OFF =
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6m6.55 6.54L12 19.48l-7.36-7.36a3.87 3.87 0 1 1 5.48-5.48L11.47 8c.3.3.79.29 1.08-.02l1.33-1.34a3.88 3.88 0 0 1 5.49 5.48";

  // Optimistic favorite toggles: flip locally, revert if the server refuses.
  function toggleAlbumFavorite() {
    const d = detail;
    if (!d) return;
    const next = !d.album.isFavorite;
    d.album.isFavorite = next;
    apiLibrary.setFavorite(d.album.id, next).catch(() => {
      d.album.isFavorite = !next;
    });
  }

  // A track's heart goes through the player store, so the player bar shows
  // the same state for it — and a heart set there shows here.
  function toggleTrackFavorite(track: TrackDto) {
    const next = !player.isFavorite(track.id, track.isFavorite);
    track.isFavorite = next;
    player.setFavorite(track.id, next).catch(() => {
      track.isFavorite = !next;
    });
  }

  const TRASH =
    "M10 5h4a2 2 0 1 0-4 0M8.5 5a3.5 3.5 0 1 1 7 0h5.75a.75.75 0 0 1 0 1.5h-1.32l-1.17 12.11A3.75 3.75 0 0 1 15.03 22H8.97a3.75 3.75 0 0 1-3.73-3.39L4.07 6.5H2.75a.75.75 0 0 1 0-1.5zm2 4.75a.75.75 0 0 0-1.5 0v7.5a.75.75 0 0 0 1.5 0zM14.25 9c.41 0 .75.34.75.75v7.5a.75.75 0 0 1-1.5 0v-7.5c0-.41.34-.75.75-.75m-7.52 9.47a2.25 2.25 0 0 0 2.24 2.03h6.06c1.15 0 2.12-.88 2.24-2.03L18.42 6.5H5.58z";

  const PLAY_NEXT =
    "M7.75 9.25a1 1 0 1 0 0-2 1 1 0 0 0 0 2m3.5-1.75a.75.75 0 0 0 0 1.5h5.5a.75.75 0 0 0 0-1.5zm0 3.75a.75.75 0 1 0 0 1.5h5.5a.75.75 0 1 0 0-1.5zm-.75 4.5c0-.41.34-.75.75-.75h5.5a.75.75 0 1 1 0 1.5h-5.5a.75.75 0 0 1-.75-.75M8.75 12a1 1 0 1 1-2 0 1 1 0 0 1 2 0m-1 4.75a1 1 0 1 0 0-2 1 1 0 0 0 0 2M6.25 3A3.25 3.25 0 0 0 3 6.25v11.5C3 19.55 4.46 21 6.25 21h11.5c1.8 0 3.25-1.46 3.25-3.25V6.25C21 4.45 19.54 3 17.75 3zM4.5 6.25c0-.97.78-1.75 1.75-1.75h11.5c.97 0 1.75.78 1.75 1.75v11.5c0 .97-.78 1.75-1.75 1.75H6.25c-.97 0-1.75-.78-1.75-1.75z";
  const QUEUE_ADD =
    "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75";
  const PLAYLIST_ADD =
    "M3.75 5.5a.75.75 0 0 0 0 1.5h12.5a.75.75 0 0 0 0-1.5zm0 5a.75.75 0 0 0 0 1.5h12.5a.75.75 0 0 0 0-1.5zm0 5a.75.75 0 0 0 0 1.5h6.5a.75.75 0 0 0 0-1.5zM17.5 14a.75.75 0 0 1 .75.75v2h2a.75.75 0 0 1 0 1.5h-2v2a.75.75 0 0 1-1.5 0v-2h-2a.75.75 0 0 1 0-1.5h2v-2a.75.75 0 0 1 .75-.75";

  // Delete the whole album (its folder/files) from the server, then leave.
  async function deleteAlbum() {
    const d = detail;
    if (!d) return;
    const ok = await confirm.ask({
      title: m.delete_confirm_title(),
      body: m.delete_album_confirm({ name: d.album.name }),
      confirmLabel: m.delete_action(),
      danger: true,
      acknowledge: deleteAcknowledgement(d.tracks.length),
    });
    if (!ok) return;
    try {
      await apiLibrary.deleteItems([d.album.id]);
      swrDelete(`album:${d.album.id}`);
      toast.show(m.delete_done());
      library.poke(); // other views drop the album on their next revalidate
      goto("/");
    } catch (e) {
      player.error = errorMessage(e);
    }
  }

  // Delete a single track's file from the server; drop it from the view.
  /** Drop rows the server no longer has, without fetching the album again. */
  function dropTracks(ids: string[]) {
    const removed = new Set(ids);
    if (detail) detail.tracks = detail.tracks.filter((track) => !removed.has(track.id));
  }

  /** The playlist picker of an "Add to playlist" button; the button's next
   *  click closes it again (a press on it does not count as outside). */
  function toggleAddTo(event: MouseEvent, trackIds: string[]) {
    const trigger = event.currentTarget as HTMLElement;
    addTo = addTo?.trigger === trigger ? null : { ...menuPoint(event), trackIds, trigger };
  }

  function onRowContextMenu(event: MouseEvent, track: TrackDto, index: number) {
    event.preventDefault();
    const { x, y } = menuPoint(event);
    menu = {
      x,
      y,
      items: trackMenuItems([track], {
        // Playing a row here means playing the album from it, which is what
        // clicking the row does too.
        play: { run: () => player.run(api.playAlbum(albumId, index)) },
        addToPlaylist: (tracks) => (addTo = { x, y, trackIds: tracks.map((t) => t.id) }),
        info: (t) => (info = { itemId: t.id, name: t.name, playCount: t.playCount }),
        edit: (t) => (edit = { itemId: t.id, name: t.name }),
        onRemoved: dropTracks,
      }),
    };
  }
</script>

<div>
  {#if error}
    <p class="m-6 rounded-md border border-red-900 bg-red-950/50 px-3 py-2 text-sm text-red-300">
      {m.error_generic({ message: error })}
    </p>
  {:else if detail}
    <header
      class="relative isolate flex items-end gap-6 overflow-hidden bg-gradient-to-b from-panel-2 to-panel p-6 pt-10"
    >
      <CoverBackdrop itemId={detail.album.id} tag={detail.album.imageTag} />
      <div class="w-48 shrink-0 shadow-2xl">
        <Cover
          itemId={detail.album.id}
          tag={detail.album.imageTag}
          size={480}
          alt={detail.album.name}
          blurhash={detail.album.imageBlurHash}
        />
      </div>
      <div class="min-w-0">
        <p class="text-xs font-semibold">{m.album_eyebrow()}</p>
        <h1
          class="mt-2 line-clamp-2 text-5xl leading-snug font-black tracking-tight break-words"
          title={detail.album.name}
        >
          {detail.album.name}
        </h1>
        <p class="mt-4 text-sm font-medium text-ink-muted">
          <ArtistLinks
            artists={detail.album.artists}
            fallback={detail.album.artist}
            class="font-semibold text-ink"
          />{detail.album.year ? ` · ${detail.album.year}` : ""}
          · {(trackCount === 1 ? m.album_tracks_one : m.album_tracks_many)({ count: trackCount })}
        </p>
      </div>
    </header>

    <!-- Labels need room: below 56rem the actions are icons (the label stays
         as the accessible name and tooltip). -->
    <div class="@container px-6 py-4">
    <div class="flex flex-wrap items-center gap-2 @4xl:gap-4">
      <button
        class="flex h-13 w-13 shrink-0 items-center justify-center rounded-full bg-accent text-(--color-on-accent) shadow-lg transition-all hover:scale-105 hover:bg-accent-hover"
        onclick={() => player.run(api.playAlbum(albumId, 0))}
        aria-label={m.album_play()}
        title={m.album_play()}
      >
        <svg viewBox="0 0 24 24" class="h-6 w-6" fill="currentColor" aria-hidden="true">
          <path d="M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z" />
        </svg>
      </button>
      <button
        class="rounded-md p-1.5 transition-colors {detail.album.isFavorite
          ? 'text-accent hover:text-accent-hover'
          : 'text-ink-muted hover:text-ink'}"
        onclick={toggleAlbumFavorite}
        aria-pressed={detail.album.isFavorite}
        aria-label={detail.album.isFavorite ? m.favorite_remove() : m.favorite_add()}
        title={detail.album.isFavorite ? m.favorite_remove() : m.favorite_add()}
      >
        <svg viewBox="0 0 24 24" class="h-7 w-7" fill="currentColor" aria-hidden="true">
          <path d={detail.album.isFavorite ? HEART_ON : HEART_OFF} />
        </svg>
      </button>
      <button
        class="flex h-9 min-w-9 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border px-2.5 text-sm font-semibold transition-colors @4xl:px-4 border-ink-muted/50 text-ink-muted hover:border-ink hover:text-ink"
        onclick={() => player.run(api.enqueueAlbum(albumId, true))}
        title={m.album_play_next()}
      >
        <svg viewBox="0 0 24 24" class="h-4 w-4 shrink-0" fill="currentColor" aria-hidden="true">
          <path d={PLAY_NEXT} />
        </svg>
        <span class="sr-only @4xl:not-sr-only">{m.album_play_next()}</span>
      </button>
      <button
        class="flex h-9 min-w-9 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border px-2.5 text-sm font-semibold transition-colors @4xl:px-4 border-ink-muted/50 text-ink-muted hover:border-ink hover:text-ink"
        onclick={() => player.run(api.enqueueAlbum(albumId, false))}
        title={m.album_add_to_queue()}
      >
        <svg viewBox="0 0 24 24" class="h-4 w-4 shrink-0" fill="currentColor" aria-hidden="true">
          <path d={QUEUE_ADD} />
        </svg>
        <span class="sr-only @4xl:not-sr-only">{m.album_add_to_queue()}</span>
      </button>
      <button
        class="flex h-9 min-w-9 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border px-2.5 text-sm font-semibold transition-colors @4xl:px-4 border-ink-muted/50 text-ink-muted hover:border-ink hover:text-ink"
        aria-haspopup="menu"
        onclick={(e) => detail && toggleAddTo(e, detail.tracks.map((t) => t.id))}
        title={m.add_to_playlist()}
      >
        <svg viewBox="0 0 24 24" class="h-4 w-4 shrink-0" fill="currentColor" aria-hidden="true">
          <path d={PLAYLIST_ADD} />
        </svg>
        <span class="sr-only @4xl:not-sr-only">{m.add_to_playlist()}</span>
      </button>
      {#if session.info?.canEdit || session.info?.canDelete}
        <div class="ml-auto flex items-center gap-2">
          {#if session.info?.canEdit}
            <button
              class="flex h-9 min-w-9 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border px-2.5 text-sm font-semibold transition-colors @4xl:px-4 border-ink-muted/50 text-ink-muted hover:border-ink hover:text-ink"
              onclick={() => detail && (edit = { itemId: detail.album.id, name: detail.album.name })}
              title={m.edit_title()}
            >
              <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
                <path d="M20.95 3.05a3.6 3.6 0 0 0-5.06 0L3.94 15c-.4.4-.7.92-.82 1.48l-1.1 4.6a.75.75 0 0 0 .9.9l4.6-1.1A3 3 0 0 0 9 20.07L20.95 8.11a3.6 3.6 0 0 0 0-5.06m-4 1.06a2.08 2.08 0 1 1 2.94 2.94l-.89.89L16.06 5zM15 6.06 17.94 9l-10 10a1.6 1.6 0 0 1-.76.43l-3.42.8.82-3.4q.1-.45.42-.77z" />
              </svg>
              <span class="sr-only @4xl:not-sr-only">{m.edit_title()}</span>
            </button>
          {/if}
          {#if session.info?.canDelete}
            <button
              class="flex h-9 min-w-9 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md border px-2.5 text-sm font-semibold transition-colors @4xl:px-4 border-red-500/40 text-red-400 hover:border-red-500 hover:bg-red-500/10"
              onclick={deleteAlbum}
              title={m.delete_album()}
            >
              <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
                <path d={TRASH} />
              </svg>
              <span class="sr-only @4xl:not-sr-only">{m.delete_album()}</span>
            </button>
          {/if}
        </div>
      {/if}
    </div>
    </div>
    <div class="px-6 pb-6">
      <table class="w-full border-collapse text-sm">
        <tbody>
          {#each trackRows as row (row.kind === "disc" ? `disc-${row.disc}` : row.track.id)}
            {#if row.kind === "disc"}
            <tr>
              <td colspan="4" class="px-2 pt-5 pb-1 text-xs font-semibold text-ink-muted">
                {m.album_disc({ number: row.disc })}
              </td>
            </tr>
            {:else}
            {const track = $derived(row.track)}
            {const i = $derived(row.index)}
            {const favorite = $derived(player.isFavorite(track.id, track.isFavorite))}
            <tr
              class="group cursor-pointer outline-none transition-colors hover:bg-ink/10 focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-accent
                {track.id === currentTrackId ? 'text-accent' : ''}"
              tabindex="0"
              role="button"
              aria-label={track.name}
              draggable="true"
              ondragstart={(e) => startDrag(e, { trackIds: [track.id], label: track.name })}
              oncontextmenu={(e) => onRowContextMenu(e, track, i)}
              {@attach contextMenuKey}
              onclick={() => player.run(api.playAlbum(albumId, i))}
              onkeydown={(e) => {
                if (activatesRow(e)) {
                  e.preventDefault();
                  player.run(api.playAlbum(albumId, i));
                }
              }}
            >
              <td class="w-10 rounded-l-md px-2 py-2 text-right text-ink-muted tabular-nums">
                {track.indexNumber ?? i + 1}
              </td>
              <td class="px-3 py-2">
                <p class="font-medium {track.id === currentTrackId ? '' : 'text-ink'}">{track.name}</p>
                <p class="text-xs text-ink-muted">
                  <ArtistLinks artists={track.artists} fallback={track.artist} />
                </p>
              </td>
              <td class="w-40 px-1 py-2">
                <span class="flex items-center justify-end gap-1">
                  <button
                    class="rounded p-1 {favorite
                      ? 'text-accent hover:text-accent-hover'
                      : 'invisible text-ink-muted group-hover:visible hover:text-ink'}"
                    onclick={(e) => {
                      e.stopPropagation();
                      toggleTrackFavorite(track);
                    }}
                    aria-pressed={favorite}
                    aria-label={favorite ? m.favorite_remove() : m.favorite_add()}
                    title={favorite ? m.favorite_remove() : m.favorite_add()}
                  >
                    <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
                      <path d={favorite ? HEART_ON : HEART_OFF} />
                    </svg>
                  </button>
                  <button
                    class="invisible rounded p-1 text-ink-muted group-hover:visible hover:text-ink"
                    onclick={(e) => {
                      e.stopPropagation();
                      player.run(api.enqueueTracks([track.id], true));
                    }}
                    aria-label={m.album_play_next()}
                    title={m.album_play_next()}
                  >
                    <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor">
                      <path d={PLAY_NEXT}/>
                    </svg>
                  </button>
                  <button
                    class="invisible rounded p-1 text-ink-muted group-hover:visible hover:text-ink"
                    onclick={(e) => {
                      e.stopPropagation();
                      player.run(api.enqueueTracks([track.id], false));
                    }}
                    aria-label={m.album_add_to_queue()}
                    title={m.album_add_to_queue()}
                  >
                    <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor">
                      <path d={QUEUE_ADD}/>
                    </svg>
                  </button>
                  <button
                    class="invisible rounded p-1 text-ink-muted group-hover:visible hover:text-ink"
                    onclick={(e) => {
                      e.stopPropagation();
                      toggleAddTo(e, [track.id]);
                    }}
                    aria-haspopup="menu"
                    aria-label={m.add_to_playlist()}
                    title={m.add_to_playlist()}
                  >
                    <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor">
                      <path d="M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75"/>
                    </svg>
                  </button>
                  {#if session.info?.canEdit}
                    <button
                      class="invisible rounded p-1 text-ink-muted group-hover:visible hover:text-ink"
                      onclick={(e) => {
                        e.stopPropagation();
                        edit = { itemId: track.id, name: track.name };
                      }}
                      aria-label={m.ctx_edit()}
                      title={m.ctx_edit()}
                    >
                      <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor">
                        <path d="M20.95 3.05a3.6 3.6 0 0 0-5.06 0L3.94 15c-.4.4-.7.92-.82 1.48l-1.1 4.6a.75.75 0 0 0 .9.9l4.6-1.1A3 3 0 0 0 9 20.07L20.95 8.11a3.6 3.6 0 0 0 0-5.06m-4 1.06a2.08 2.08 0 1 1 2.94 2.94l-.89.89L16.06 5zM15 6.06 17.94 9l-10 10a1.6 1.6 0 0 1-.76.43l-3.42.8.82-3.4q.1-.45.42-.77z" />
                      </svg>
                    </button>
                  {/if}
                  {#if session.info?.canDelete}
                    <button
                      class="invisible rounded p-1 text-ink-muted group-hover:visible hover:text-red-400"
                      onclick={(e) => {
                        e.stopPropagation();
                        void deleteTracks([track], dropTracks);
                      }}
                      aria-label={m.delete_from_server()}
                      title={m.delete_from_server()}
                    >
                      <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor">
                        <path d={TRASH} />
                      </svg>
                    </button>
                  {/if}
                </span>
              </td>
              <td class="w-16 rounded-r-md px-2 py-2 text-right text-ink-muted tabular-nums">
                {formatDuration(track.durationMs)}
              </td>
            </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <div class="p-6">
      <div class="flex items-end gap-6">
        <div class="skeleton h-48 w-48 shrink-0 rounded-xl"></div>
        <div class="flex-1 space-y-3 pb-2">
          <div class="skeleton h-3 w-16 rounded"></div>
          <div class="skeleton h-10 w-2/3 rounded-lg"></div>
          <div class="skeleton h-4 w-40 rounded"></div>
        </div>
      </div>
      <div class="mt-8 space-y-2">
        {#each Array(8) as _, i (i)}
          <div class="skeleton h-10 w-full rounded-lg"></div>
        {/each}
      </div>
    </div>
  {/if}
</div>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onclose={() => (menu = null)} />
{/if}
{#if info}
  <SongInfo itemId={info.itemId} name={info.name} playCount={info.playCount} onclose={() => (info = null)} />
{/if}
{#if addTo}
  <AddToPlaylistMenu x={addTo.x} y={addTo.y} trackIds={addTo.trackIds} trigger={addTo.trigger} onclose={() => (addTo = null)} />
{/if}
{#if edit}
  <MetadataEditor itemId={edit.itemId} displayName={edit.name} onclose={() => (edit = null)} onsaved={reloadAlbum} />
{/if}
