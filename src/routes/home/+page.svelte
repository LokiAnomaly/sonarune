<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "#lib/api.js";
  import { apiLibrary } from "#lib/api/library.js";
  import { errorCause } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import AlbumContextMenu from "#lib/components/AlbumContextMenu.svelte";
  import CardSkeleton from "#lib/components/CardSkeleton.svelte";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import { player } from "#lib/state/player.svelte.js";
  import { onLibraryChange } from "#lib/state/library.svelte.js";
  import { createAlbumMenu } from "#lib/state/albumMenu.svelte.js";
  import { HOME_ROWS, homeRows, type HomeRowId } from "#lib/state/homeRows.svelte.js";
  import { startDrag } from "#lib/dragToPlaylist.js";
  import { contextMenuKey } from "#lib/menu.js";
  import { swrGet, swrSet } from "#lib/swr.js";
  import type { AlbumDto, HomeData } from "#lib/types.js";

  const am = createAlbumMenu();

  // Show the cached rows instantly on revisit, then refresh in the background.
  let home = $state<HomeData | null>(swrGet<HomeData>("home") ?? null);
  let error = $state<string | null>(null);

  // Guards against an older response overwriting a newer one: `load()` runs on
  // mount and again on every library revision, so two fetches can be in
  // flight and finish out of order.
  let requestId = 0;

  function load() {
    const id = ++requestId;
    apiLibrary
      .getHome()
      .then((d) => {
        if (id !== requestId) return;
        swrSet("home", d);
        home = d;
        error = null;
      })
      .catch((e) => {
        if (id !== requestId) return;
        if (!home) error = errorCause(e);
      });
  }

  onMount(load);

  // Refetch when the server library changes (new music adds a "recently
  // added" entry).
  onLibraryChange(load);

  // The headings, by the field each row reads. The order and which of them
  // show at all is the user's (homeRows); a row the server has nothing for
  // still drops out, because an empty row is noise, not a setting.
  const ROW_TITLE: Record<HomeRowId, () => string> = {
    recentlyPlayed: m.home_recently_played,
    recentlyAdded: m.home_recently_added,
    mostPlayed: m.home_most_played,
    forgottenFavorites: m.home_forgotten_favorites,
  };

  const rows = $derived.by(() => {
    const data = home;
    if (!data) return [];
    return homeRows.visible
      .map((id) => ({ id, title: ROW_TITLE[id](), albums: data[id] }))
      .filter((row) => row.albums.length > 0);
  });

  /** The rows the page draws, for the arrows: they swap with what is seen. */
  const shownIds = $derived(rows.map((row) => row.id));

  // An empty page because of the user's own choice: rows that have something
  // are hidden, or every row is. Saying "play something" then is wrong, and
  // the hide buttons that would explain it went away with the rows.
  const rowsHidden = $derived(
    homeRows.visible.length === 0 ||
      HOME_ROWS.some((id) => homeRows.isHidden(id) && (home?.[id].length ?? 0) > 0),
  );
</script>

{#snippet albumCard(album: AlbumDto)}
  <a
    href="/album/{album.id}"
    draggable="true"
    ondragstart={(e) => startDrag(e, { albumId: album.id, label: album.name })}
    oncontextmenu={(e) => am.open(e, album)}
    {@attach contextMenuKey}
    class="group w-44 shrink-0 rounded-lg bg-card p-3 transition-colors duration-200 hover:bg-panel-2"
  >
    <div class="relative">
      <div class="overflow-hidden rounded-md shadow-lg">
        <Cover itemId={album.id} tag={album.imageTag} size={360} alt={album.name} blurhash={album.imageBlurHash} />
      </div>
      <button
        class="absolute right-2 bottom-2 flex h-11 w-11 translate-y-2 items-center justify-center rounded-full bg-accent text-(--color-on-accent) opacity-0 shadow-xl transition-all duration-200 group-hover:translate-y-0 group-hover:opacity-100 hover:scale-105 hover:bg-accent-hover"
        onclick={(e) => {
          e.preventDefault();
          e.stopPropagation();
          player.run(api.playAlbum(album.id, 0));
        }}
        aria-label={m.album_play()}
        title={m.album_play()}
      >
        <svg viewBox="0 0 24 24" class="h-5 w-5" fill="currentColor" aria-hidden="true">
          <path d="M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z" />
        </svg>
      </button>
    </div>
    <p class="mt-3 truncate text-sm font-semibold">{album.name}</p>
    <p class="mt-0.5 truncate text-xs font-medium text-ink-muted">
      {album.artist}{album.year ? ` · ${album.year}` : ""}
    </p>
  </a>
{/snippet}

<div class="p-6">
  <h1 class="mb-5 text-2xl font-semibold tracking-tight">{m.nav_home()}</h1>

  {#if error}
    <p class="mb-4 rounded-md border border-red-900 bg-red-950/50 px-3 py-2 text-sm text-red-300">
      {m.error_generic({ message: error })}
    </p>
  {:else if home && rows.length === 0 && rowsHidden}
    <EmptyState
      icon="home"
      title={m.home_rows_hidden()}
      hint={m.home_rows_hidden_hint()}
      action={{ label: m.home_rows_show_all(), onclick: () => homeRows.showAll() }}
    />
  {:else if home && rows.length === 0}
    <EmptyState
      icon="home"
      title={m.home_empty()}
      action={{ label: m.nav_discover(), href: "/discover" }}
    />
  {:else if !home}
    {#each [0, 1] as section (section)}
      <section class="mb-8">
        <div class="skeleton mb-3 h-5 w-40 rounded"></div>
        <div class="flex gap-4 overflow-hidden pb-2">
          {#each Array(6) as _, i (i)}
            <div class="w-44 shrink-0"><CardSkeleton /></div>
          {/each}
        </div>
      </section>
    {/each}
  {/if}

  {#each rows as row, position (row.id)}
    <section class="group/row mb-8">
      <div class="mb-3 flex items-center gap-1">
        <h2 class="text-lg font-semibold tracking-tight">{row.title}</h2>
        <!-- Arranging the page is a rare act, so the controls stay out of the
             way until the row is under the pointer or holds the focus. -->
        <span
          class="flex items-center gap-0.5 opacity-0 transition-opacity focus-within:opacity-100 group-hover/row:opacity-100"
        >
          <button
            class="rounded p-1 text-ink-muted transition-colors hover:bg-panel-2 hover:text-ink disabled:opacity-30 disabled:hover:bg-transparent"
            disabled={position === 0}
            onclick={() => homeRows.moveAmong(row.id, -1, shownIds)}
            aria-label={m.home_row_move_up()}
            title={m.home_row_move_up()}
          >
            <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
              <path d="M6.1 16.98a1.25 1.25 0 0 1-.94-2.07l5.52-6.31c.7-.8 1.94-.8 2.64 0l5.52 6.3c.7.82.13 2.08-.94 2.08z" />
            </svg>
          </button>
          <button
            class="rounded p-1 text-ink-muted transition-colors hover:bg-panel-2 hover:text-ink disabled:opacity-30 disabled:hover:bg-transparent"
            disabled={position === rows.length - 1}
            onclick={() => homeRows.moveAmong(row.id, 1, shownIds)}
            aria-label={m.home_row_move_down()}
            title={m.home_row_move_down()}
          >
            <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
              <path d="M6.1 8a1.25 1.25 0 0 0-.94 2.07l5.52 6.31c.7.8 1.94.8 2.64 0l5.52-6.3c.7-.82.13-2.08-.94-2.08z" />
            </svg>
          </button>
          <button
            class="rounded p-1 text-ink-muted transition-colors hover:bg-panel-2 hover:text-ink"
            onclick={() => homeRows.toggle(row.id)}
            aria-label={m.home_row_hide()}
            title={m.home_row_hide_hint()}
          >
            <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
              <path
                d="M12 9a4 4 0 1 1 0 8 4 4 0 0 1 0-8m0 1.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5m0-5a10 10 0 0 1 9.7 7.56.75.75 0 1 1-1.45.37 8.5 8.5 0 0 0-16.5 0 .75.75 0 0 1-1.45-.36A10 10 0 0 1 12 5.5"
              />
            </svg>
          </button>
        </span>
      </div>
      <div data-card-row class="flex gap-4 overflow-x-auto pb-2">
        {#each row.albums as album (album.id)}
          {@render albumCard(album)}
        {/each}
      </div>
    </section>
  {/each}
</div>

<AlbumContextMenu menu={am} />
