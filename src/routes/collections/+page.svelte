<script lang="ts">
  import { onMount } from "svelte";
  import { apiDiscovery, type CollectionDto } from "#lib/api/discovery.js";
  import { errorCause } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "#lib/components/Cover.svelte";
  import CardSkeleton from "#lib/components/CardSkeleton.svelte";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import { onLibraryChange } from "#lib/state/library.svelte.js";
  import { appendPage } from "#lib/paging.js";
  import { player } from "#lib/state/player.svelte.js";
  import { swrGet, swrSet } from "#lib/swr.js";
  import type { Page } from "#lib/types.js";

  const PAGE_SIZE = 100;
  const cached = swrGet<Page<CollectionDto>>("collections");
  let collections = $state<CollectionDto[]>(cached?.items ?? []);
  let total = $state<number | null>(cached?.total ?? null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let generation = 0;

  const hasMore = $derived(total === null || collections.length < total);

  async function loadMore(reset = false) {
    if (loading && !reset) return;
    const seq = reset ? ++generation : generation;
    loading = true;
    if (reset) error = null;
    try {
      const result = await apiDiscovery.getCollections(reset ? 0 : collections.length, PAGE_SIZE);
      if (seq !== generation) return;
      if (reset) {
        collections = result.items;
        total = result.total;
        swrSet("collections", result);
      } else {
        // A page that adds nothing ends paging; otherwise "Load more" stays
        // and asks for the same offset again on every click.
        const merged = appendPage(collections, result.items, result.total, (collection) => collection.id);
        collections = merged.items;
        total = merged.total;
      }
    } catch (cause) {
      if (seq === generation && (!reset || collections.length === 0)) error = errorCause(cause);
    } finally {
      if (seq === generation) loading = false;
    }
  }

  onMount(() => loadMore(true));
  onLibraryChange(() => loadMore(true));
</script>

<div class="p-6">
  <div class="mb-5">
    <div class="flex items-center gap-3">
      <h1 class="text-2xl font-semibold tracking-tight">{m.nav_collections()}</h1>
      <span class="rounded-md bg-panel-2 px-2 py-0.5 text-xs font-semibold text-ink-muted">
        {m.collection_read_only()}
      </span>
    </div>
    <p class="mt-1 max-w-2xl text-sm text-ink-muted">{m.collections_subtitle()}</p>
  </div>

  {#if error}
    <div class="mb-4 flex items-center gap-3 rounded-md border border-red-900 bg-red-950/50 px-3 py-2 text-sm text-red-300">
      <span>{m.error_generic({ message: error })}</span>
      <button class="ml-auto font-semibold underline" onclick={() => loadMore(collections.length === 0)}>
        {m.discover_retry()}
      </button>
    </div>
  {/if}

  {#if collections.length > 0}
    <div data-card-grid class="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-4">
      {#each collections as collection (collection.id)}
        <article class="group min-w-0 rounded-lg bg-card p-3 transition-colors duration-200 hover:bg-panel-2">
          <div class="relative">
            <a href="/collection/{collection.id}" class="block overflow-hidden rounded-md shadow-lg">
                <Cover
                  itemId={collection.id}
                  tag={collection.imageTag ?? null}
                  size={360}
                  alt={collection.name}
                  blurhash={collection.imageBlurHash ?? null}
                />
            </a>
            <div class="absolute right-2 bottom-2 flex translate-y-2 gap-1.5 opacity-0 transition-all group-hover:translate-y-0 group-hover:opacity-100 group-focus-within:translate-y-0 group-focus-within:opacity-100">
              <button
                class="flex h-10 w-10 items-center justify-center rounded-full bg-panel-2/95 text-ink shadow-xl hover:text-accent"
                onclick={(event) => {
                  event.preventDefault();
                  event.stopPropagation();
                  player.run(apiDiscovery.playCollection(collection.id, true));
                }}
                aria-label={m.discover_shuffle()}
                title={m.discover_shuffle()}
              >
                <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
                  <path d="M19.28 4.72a.75.75 0 1 0-1.06 1.06L19.44 7h-.19c-3.92 0-6.42 2.3-8.7 4.39l-.06.06C8.15 13.6 6.04 15.5 2.75 15.5a.75.75 0 0 0 0 1.5c3.92 0 6.42-2.3 8.7-4.39l.06-.06c2.34-2.15 4.45-4.05 7.74-4.05h.19l-1.22 1.22a.75.75 0 1 0 1.06 1.06l2.5-2.5a.75.75 0 0 0 0-1.06zM2.75 7c3.25 0 5.52 1.58 7.5 3.31l-.3.28-.13.12-.68.62C7.28 9.73 5.4 8.5 2.75 8.5a.75.75 0 1 1 0-1.5m16.5 10c-3.25 0-5.52-1.58-7.5-3.31l.3-.28.13-.12.68-.62c1.86 1.6 3.74 2.83 6.39 2.83h.19l-1.22-1.22a.75.75 0 0 1 1.06-1.06l2.5 2.5a.75.75 0 0 1 0 1.06l-2.5 2.5a.75.75 0 1 1-1.06-1.06L19.44 17z" />
                </svg>
              </button>
              <button
                class="flex h-10 w-10 items-center justify-center rounded-full bg-accent text-(--color-on-accent) shadow-xl hover:bg-accent-hover"
                onclick={(event) => {
                  event.preventDefault();
                  event.stopPropagation();
                  player.run(apiDiscovery.playCollection(collection.id, false));
                }}
                aria-label={m.album_play()}
                title={m.album_play()}
              >
                <svg viewBox="0 0 24 24" class="h-5 w-5" fill="currentColor" aria-hidden="true">
                  <path d="M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z" />
                </svg>
              </button>
            </div>
          </div>
          <a href="/collection/{collection.id}" class="mt-3 block truncate text-sm font-semibold hover:underline">
            {collection.name}
          </a>
          <p class="mt-0.5 truncate text-xs font-medium text-ink-muted">
            {(collection.albumCount === 1 ? m.collections_album_one : m.collections_album_many)({
              count: collection.albumCount,
            })}
          </p>
        </article>
      {/each}
    </div>
  {:else if loading}
    <div data-card-grid class="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-4">
      {#each Array(8) as _, index (index)}<CardSkeleton />{/each}
    </div>
  {:else if !error}
    <EmptyState icon="collection" title={m.collections_empty()} hint={m.collections_empty_hint()} />
  {/if}

  {#if hasMore && collections.length > 0}
    <div class="mt-6 flex justify-center">
      <button
        class="rounded-md border border-edge px-5 py-2 text-sm font-semibold text-ink-muted transition-colors hover:border-ink-muted hover:text-ink disabled:opacity-40"
        onclick={() => loadMore(false)}
        disabled={loading}
      >
        {loading ? m.discover_loading() : m.discover_load_more()}
      </button>
    </div>
  {/if}
</div>
