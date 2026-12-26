<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { apiLibrary } from "#lib/api/library.js";
  import { errorCause, errorMessage } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import ContextMenu, { type ContextMenuItem } from "#lib/components/ContextMenu.svelte";
  import { contextMenuKey } from "#lib/menu.js";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import { onLibraryChange } from "#lib/state/library.svelte.js";
  import { player } from "#lib/state/player.svelte.js";
  // Aliased: this file has its own `playlists` — the list it renders.
  import { playlists as playlistStore } from "#lib/state/playlists.svelte.js";
  import { toast } from "#lib/state/toast.svelte.js";
  import { confirm } from "#lib/state/confirm.svelte.js";
  import type { PlaylistDto } from "#lib/types.js";

  let playlists = $state<PlaylistDto[] | null>(null);
  /** Why the list could not be loaded. It takes the grid's place, so a
   *  failed action goes to the banner instead. */
  let error = $state<string | null>(null);
  /** Discards a load that a newer one overtook. */
  let loadSeq = 0;
  let creating = $state(false);
  let newName = $state("");
  let menu = $state<{ x: number; y: number; items: ContextMenuItem[] } | null>(null);

  function openMenu(e: MouseEvent, playlist: PlaylistDto) {
    e.preventDefault();
    menu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        {
          label: m.album_play_now(),
          icon: "M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z",
          action: () => player.run(apiLibrary.playPlaylist(playlist.id, 0)),
        },
        {
          label: m.playlist_delete(),
          icon: "M10 5h4a2 2 0 1 0-4 0M8.5 5a3.5 3.5 0 1 1 7 0h5.75a.75.75 0 0 1 0 1.5h-1.32l-1.17 12.11A3.75 3.75 0 0 1 15.03 22H8.97a3.75 3.75 0 0 1-3.73-3.39L4.07 6.5H2.75a.75.75 0 0 1 0-1.5zm2 4.75a.75.75 0 0 0-1.5 0v7.5a.75.75 0 0 0 1.5 0zM14.25 9c.41 0 .75.34.75.75v7.5a.75.75 0 0 1-1.5 0v-7.5c0-.41.34-.75.75-.75m-7.52 9.47a2.25 2.25 0 0 0 2.24 2.03h6.06c1.15 0 2.12-.88 2.24-2.03L18.42 6.5H5.58z",
          action: async () => {
            const ok = await confirm.ask({
              title: m.delete_confirm_title(),
              body: m.playlist_delete_confirm({ name: playlist.name }),
              confirmLabel: m.playlist_delete(),
              danger: true,
            });
            if (!ok) return;
            apiLibrary
              .deletePlaylist(playlist.id)
              .then(() => playlistStore.refresh())
              .then(() => {
                toast.show(m.playlist_deleted());
                load();
              })
              .catch((err) => (player.error = errorMessage(err)));
          },
        },
      ],
    };
  }

  function load() {
    const seq = ++loadSeq;
    apiLibrary
      .getPlaylists()
      .then((p) => {
        if (seq !== loadSeq) return;
        playlists = p;
        error = null;
      })
      .catch((e) => {
        // A failed refetch leaves the grid that is up standing.
        if (seq === loadSeq && !playlists) error = errorCause(e);
      });
  }

  onMount(load);

  // Refetch when the server library changes (a playlist may have been
  // created/removed server-side).
  onLibraryChange(load);

  async function createPlaylist() {
    const name = newName.trim();
    if (!name) return;
    creating = false;
    newName = "";
    try {
      const id = await apiLibrary.createPlaylist(name, []);
      playlistStore.refresh();
      toast.show(m.playlist_created());
      goto(`/playlist/${id}`);
    } catch (e) {
      player.error = errorMessage(e);
    }
  }
</script>

<div class="p-6">
  <div class="mb-5 flex items-center justify-between gap-4">
    <h1 class="text-2xl font-semibold tracking-tight">{m.nav_playlists()}</h1>
    {#if creating}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="w-56 rounded-md border border-edge bg-panel-2 px-4 py-1.5 text-sm outline-none focus:border-accent"
        placeholder={m.palette_playlist_name()}
        bind:value={newName}
        autofocus
        onblur={() => (creating = false)}
        onkeydown={(e) => {
          if (e.key === "Enter") createPlaylist();
          else if (e.key === "Escape") creating = false;
        }}
      />
    {:else}
      <button
        class="shrink-0 rounded-md bg-accent px-4 py-1.5 text-sm font-semibold text-(--color-on-accent) transition-colors hover:bg-accent-hover"
        onclick={() => (creating = true)}
      >
        {m.playlist_new()}
      </button>
    {/if}
  </div>

  {#if error}
    <p class="mb-4 rounded-md border border-red-900 bg-red-950/50 px-3 py-2 text-sm text-red-300">
      {m.error_generic({ message: error })}
    </p>
  {:else if playlists?.length === 0}
    <EmptyState
      icon="playlist"
      title={m.playlists_empty()}
      action={{ label: m.playlist_new(), onclick: () => (creating = true) }}
    />
  {:else if playlists}
    <div data-card-grid class="grid grid-cols-[repeat(auto-fill,minmax(170px,1fr))] gap-4">
      {#each playlists as playlist (playlist.id)}
        <a
          href="/playlist/{playlist.id}"
          oncontextmenu={(e) => openMenu(e, playlist)}
          {@attach contextMenuKey}
          class="group rounded-lg bg-card p-3 transition-colors duration-200 hover:bg-panel-2"
        >
          <div class="overflow-hidden rounded-md shadow-lg">
            <Cover
              itemId={playlist.id}
              tag={playlist.imageTag}
              size={360}
              alt={playlist.name}
              blurhash={playlist.imageBlurHash}
            />
          </div>
          <p class="mt-3 truncate text-sm font-semibold">{playlist.name}</p>
          <p class="mt-0.5 truncate text-xs font-medium text-ink-muted">
            {(playlist.trackCount === 1 ? m.playlist_tracks_one : m.playlist_tracks_many)({
              count: playlist.trackCount,
            })}
          </p>
        </a>
      {/each}
    </div>
  {/if}
</div>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onclose={() => (menu = null)} />
{/if}
