<script lang="ts">
  import { onMount, tick } from "svelte";
  import { VList } from "virtua/svelte";
  import { goto } from "$app/navigation";
  import { api, formatDuration } from "#lib/api.js";
  import { apiLibrary } from "#lib/api/library.js";
  import { errorMessage } from "#lib/appErrors.js";
  import { autoDjReasonLabel } from "#lib/autoDjReason.js";
  import { m } from "#lib/paraglide/messages.js";
  import { player } from "#lib/state/player.svelte.js";
  import { toast } from "#lib/state/toast.svelte.js";
  import { downloads } from "#lib/state/downloads.svelte.js";
  import { playlists } from "#lib/state/playlists.svelte.js";
  import { FLIP_ROW_LIMIT, listFlip, uniqueRowKeys } from "#lib/motion.js";
  import {
    currentPosition,
    playOrder,
    playOrderItemIds,
    stopsAfter,
    type QueueEntry,
  } from "#lib/queueOrder.js";
  import { contextMenuKey } from "#lib/menu.js";
  import Cover from "./Cover.svelte";
  import EmptyState from "./EmptyState.svelte";
  import ContextMenu, { type ContextMenuItem } from "./ContextMenu.svelte";
  import AddToPlaylistMenu from "./AddToPlaylistMenu.svelte";
  import SongInfo from "./SongInfo.svelte";
  import { startReorderDrag } from "#lib/dragReorder.js";
  import type { QueueTrack } from "#lib/types.js";

  const queue = $derived(player.queue);
  const totalDurationMs = $derived(queue.tracks.reduce((sum, track) => sum + track.durationMs, 0));
  // The list shows the queue as it plays — the shuffle order while shuffle is
  // on. An entry's `index` is its stored position (jump, remove); its position
  // in this list is what queue_move takes (play next, drag & drop).
  const entries = $derived(playOrder(queue));
  const currentPos = $derived(currentPosition(queue, entries));

  // A queue past the FLIP limit (a played smart view runs to thousands of
  // tracks) renders only the rows in view: building every row with its cover
  // takes seconds there, and so does each track change that touches them all.
  // A shorter queue stays a plain list, whose reorders animate — past the
  // limit listFlip does not animate anyway.
  const virtual = $derived(entries.length > FLIP_ROW_LIMIT);
  let vlist = $state<VList<QueueEntry> | null>(null);
  /** How far (in rows) the long list still scrolls smoothly to the playing
   *  track; farther, it jumps. A few panel heights. */
  const SMOOTH_SCROLL_ROWS = 50;

  // Scrolling to what is playing. The row is found in the DOM rather than
  // bound: only one row at a time is the current one, and which row that is
  // changes with every track. The long list keeps it mounted wherever it is
  // scrolled (see `pinnedRows`).
  let listEl = $state<HTMLElement | null>(null);
  let currentOffscreen = $state(false);
  const currentRow = () => listEl?.querySelector<HTMLElement>('[data-current="true"]') ?? null;

  /** Put the playing entry in the middle of the panel. Instant when the panel
   *  just opened — an animation out of nowhere reads as the list moving by
   *  itself — and smooth when someone asked for it and can follow the motion.
   *  Only the list scrolls: scrollIntoView would scroll every container above
   *  it too, the app shell included. */
  function revealCurrent(behavior: ScrollBehavior) {
    if (virtual) {
      if (currentPos < 0 || !vlist) return;
      // Smooth only over a short way: a long smooth scroll mounts every row
      // it passes, the very cost the long list exists to avoid.
      const first = vlist.findItemIndex(vlist.getScrollOffset());
      const near = Math.abs(currentPos - first) <= SMOOTH_SCROLL_ROWS;
      vlist.scrollToIndex(currentPos, { align: "center", smooth: behavior === "smooth" && near });
      return;
    }
    const list = listEl;
    const row = currentRow();
    if (!list || !row) return;
    const listTop = list.getBoundingClientRect().top + list.clientTop;
    const box = row.getBoundingClientRect();
    const top = list.scrollTop + box.top - listTop - (list.clientHeight - box.height) / 2;
    list.scrollTo({ top, behavior });
  }

  onMount(() => revealCurrent("instant"));

  // Is the playing entry in view? Decides whether the pill shows, and whether
  // the list follows the music: while it is on screen the next track scrolls
  // into place, and while the user is reading somewhere else it does not.
  $effect(() => {
    queue.index;
    entries.length;
    const root = listEl;
    const row = currentRow();
    if (!root || !row) {
      currentOffscreen = false;
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => (currentOffscreen = !entry.isIntersecting),
      { root, threshold: 0.6 },
    );
    observer.observe(row);
    return () => observer.disconnect();
  });

  let followedIndex = player.queue.index;
  $effect(() => {
    const index = queue.index;
    if (index === followedIndex) return;
    const follow = !currentOffscreen;
    followedIndex = index;
    // The row for the new index exists only after this update is applied.
    if (follow) void tick().then(() => revealCurrent("smooth"));
  });

  // Growing past the limit (Auto-DJ appending, say) or shrinking back swaps
  // the list for the other kind, which starts at the top: a playing row that
  // was in view goes back into view.
  let shownVirtual: boolean | null = null;
  $effect(() => {
    const mode = virtual;
    if (shownVirtual === null || mode === shownVirtual) {
      shownVirtual = mode;
      return;
    }
    shownVirtual = mode;
    if (!currentOffscreen) void tick().then(() => revealCurrent("instant"));
  });

  // "Jump to the playing track" from the palette or the shortcut. The panel
  // may have been opened by that same request, and then `onMount` has already
  // put the row in place — hence the counter: only a change means jump.
  let lastReveal = player.revealCurrent;
  $effect(() => {
    const token = player.revealCurrent;
    if (token === lastReveal) return;
    lastReveal = token;
    revealCurrent("smooth");
  });

  // A square in a circle: the sign for "and then it is quiet".
  const ICON_STOP =
    "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17M2 12a10 10 0 1 1 20 0 10 10 0 0 1-20 0m6-2.5C8 8.67 8.67 8 9.5 8h5c.83 0 1.5.67 1.5 1.5v5c0 .83-.67 1.5-1.5 1.5h-5A1.5 1.5 0 0 1 8 14.5z";

  let menu = $state<{ x: number; y: number; items: ContextMenuItem[]; label?: string; trigger?: HTMLElement } | null>(null);
  let addTo = $state<{ x: number; y: number; trackIds: string[] } | null>(null);
  let info = $state<{ itemId: string; name: string } | null>(null);

  // The stop, read once for the whole list: the player state is replaced on
  // every 400 ms tick, and a row reading it would re-run with each one. Plain
  // values, so a row re-runs only when the stop itself changes.
  const armedStop = $derived(player.state.stopAfter);
  const armedStopEntry = $derived(player.state.stopAfterEntry);
  const armedStopItem = $derived(player.state.stopAfterItem);
  const armedStopTitle = $derived(
    player.state.stopAfter === "album" ? m.queue_stop_after_album() : m.queue_stop_after_track(),
  );

  // Inline "save queue as playlist" naming state.
  let naming = $state(false);
  let playlistName = $state("");

  async function saveAsPlaylist() {
    const name = playlistName.trim();
    // As the list shows it: under shuffle, the shuffled and rearranged order.
    const trackIds = playOrderItemIds(player.queue);
    naming = false;
    playlistName = "";
    if (!name || trackIds.length === 0) return;
    try {
      await apiLibrary.createPlaylist(name, trackIds);
      playlists.refresh();
      toast.show(m.playlist_created());
    } catch (e) {
      player.error = errorMessage(e);
    }
  }

  function openQueueMenu(event: MouseEvent) {
    const trigger = event.currentTarget as HTMLElement;
    // The button toggles its menu: a press on it does not count as outside.
    if (menu?.trigger === trigger) {
      menu = null;
      return;
    }
    const rect = trigger.getBoundingClientRect();
    menu = {
      x: rect.left,
      y: rect.bottom + 4,
      trigger,
      label: m.queue_more_actions(),
      items: [
        {
          label: m.queue_remove_played({ count: queue.playedCount }),
          icon: "M12 4.5a7.5 7.5 0 1 1-7.42 6.4c.07-.46-.26-.9-.72-.9-.37 0-.7.26-.76.62Q3 11.3 3 12a9 9 0 1 0 3-6.7V4.24a.75.75 0 0 0-1.5 0v3c0 .41.34.75.75.75h3a.75.75 0 0 0 0-1.5H6.9a7.5 7.5 0 0 1 5.1-2",
          disabled: queue.playedCount === 0,
          action: () => player.run(player.removePlayed()),
        },
        {
          label: m.queue_remove_duplicates({ count: queue.duplicateCount }),
          icon: "M8.5 8.5H5.25c-.97 0-1.75.78-1.75 1.75v8.5c0 .97.78 1.75 1.75 1.75h6c.97 0 1.75-.78 1.75-1.75V18h1.5v.75c0 1.8-1.46 3.25-3.25 3.25h-6A3.25 3.25 0 0 1 2 18.75v-8.5C2 8.45 3.46 7 5.25 7H8.5zM18.75 2C20.55 2 22 3.46 22 5.25v8.5c0 1.8-1.46 3.25-3.25 3.25h-6a3.25 3.25 0 0 1-3.25-3.25v-8.5C9.5 3.45 10.96 2 12.75 2zm-6 1.5c-.97 0-1.75.78-1.75 1.75v8.5c0 .97.78 1.75 1.75 1.75h6c.97 0 1.75-.78 1.75-1.75v-8.5c0-.97-.78-1.75-1.75-1.75z",
          disabled: queue.duplicateCount === 0,
          action: () => player.run(player.removeDuplicates()),
        },
        {
          label: m.queue_clear(),
          icon: "M14 5a2 2 0 1 0-4 0zM8.5 5a3.5 3.5 0 1 1 7 0h5.75a.75.75 0 0 1 0 1.5h-1.32l-.5 5.2q-.7-.36-1.46-.53l.45-4.67H5.58l1.15 11.97a2.25 2.25 0 0 0 2.24 2.03h1.76q.44.83 1.08 1.5H8.97a3.75 3.75 0 0 1-3.73-3.39L4.07 6.5H2.75a.75.75 0 0 1 0-1.5zM22 17.5a5.5 5.5 0 1 1-11 0 5.5 5.5 0 0 1 11 0m-7.15-2.35a.5.5 0 0 0-.7.7l1.64 1.65-1.64 1.65a.5.5 0 0 0 .7.7l1.65-1.64 1.65 1.64a.5.5 0 0 0 .7-.7l-1.64-1.65 1.64-1.65a.5.5 0 0 0-.7-.7l-1.65 1.64z",
          action: () => player.run(player.clearQueue()),
        },
      ],
    };
  }

  function onRowContextMenu(event: MouseEvent, track: QueueTrack, index: number) {
    event.preventDefault();
    // For display/disabling only — the actions below re-resolve against the
    // live queue at click time (the current track can advance while the menu
    // is open, and rows can shift).
    const position = entries.findIndex((entry) => entry.index === index);
    const playNextSlot = position > currentPos ? currentPos + 1 : currentPos;
    // The row the user right-clicked, by entry identity, at click time. The
    // per-entry id tells two copies of the same track apart (an item id would
    // hit the other copy); an entry restored from an older build has none and
    // only still matches where it was.
    const liveIndex = () => {
      const tracks = player.queue.tracks;
      if (!track.entryId) return tracks[index]?.itemId === track.itemId ? index : -1;
      return tracks[index]?.entryId === track.entryId
        ? index
        : tracks.findIndex((t) => t.entryId === track.entryId);
    };
    menu = {
      x: event.clientX,
      y: event.clientY,
      items: [
        {
          // Armed on this row already? Then the entry takes it back off —
          // otherwise there would be no way to undo it from here.
          label:
            player.state.stopAfter === "track" && stopsAfter(player.state, track)
              ? m.queue_stop_after_track_off()
              : m.queue_stop_after_track(),
          icon: ICON_STOP,
          action: () =>
            player.run(
              api.playerSetStopAfter(
                player.state.stopAfter === "track" && stopsAfter(player.state, track)
                  ? "off"
                  : "track",
                track.itemId,
                track.entryId,
              ),
            ),
        },
        {
          label:
            player.state.stopAfter === "album" && stopsAfter(player.state, track)
              ? m.queue_stop_after_album_off()
              : m.queue_stop_after_album(),
          icon: ICON_STOP,
          disabled: !track.albumId,
          action: () =>
            player.run(
              api.playerSetStopAfter(
                player.state.stopAfter === "album" && stopsAfter(player.state, track)
                  ? "off"
                  : "album",
                track.itemId,
                track.entryId,
              ),
            ),
        },
        {
          label: m.queue_play_now(),
          icon: "M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z",
          disabled: index === queue.index,
          action: () => {
            const i = liveIndex();
            if (i >= 0) player.run(api.queueJump(i));
          },
        },
        {
          label: m.album_play_next(),
          icon: "M17.75 16a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5zM2.72 9.22a.75.75 0 0 1 .98-.07l.08.07 2 2c.27.27.3.68.07.98l-.07.08-2 2a.75.75 0 0 1-1.13-.98l.07-.08 1.47-1.47-1.47-1.47a.75.75 0 0 1 0-1.06M20.75 11a.75.75 0 0 1 0 1.5h-12a.75.75 0 0 1 0-1.5zm-3-5a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5z",
          disabled: index === queue.index || playNextSlot === position,
          action: () => {
            const i = liveIndex();
            const q = player.queue;
            const live = playOrder(q);
            const from = live.findIndex((entry) => entry.index === i);
            const current = currentPosition(q, live);
            // queue_move removes then inserts: moving from before the current
            // track shifts its position down by one first.
            const slot = from > current ? current + 1 : current;
            if (i >= 0 && from >= 0 && i !== q.index && from !== slot) {
              player.run(api.queueMove(from, slot));
            }
          },
        },
        {
          label: m.queue_remove(),
          icon: "m4.4 4.55.07-.08a.75.75 0 0 1 .98-.07l.08.07L12 10.94l6.47-6.47a.75.75 0 1 1 1.06 1.06L13.06 12l6.47 6.47c.27.27.3.68.07.98l-.07.08a.75.75 0 0 1-.98.07l-.08-.07L12 13.06l-6.47 6.47a.75.75 0 0 1-1.06-1.06L10.94 12 4.47 5.53a.75.75 0 0 1-.07-.98l.07-.08z",
          action: () => {
            const i = liveIndex();
            if (i >= 0) player.run(api.queueRemove(i, track.itemId, track.entryId));
          },
        },
        {
          label: m.add_to_playlist(),
          icon: "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75",
          action: () => (addTo = { x: event.clientX, y: event.clientY, trackIds: [track.itemId] }),
        },
        {
          label: m.ctx_instant_mix(),
          icon: "M19.28 4.72a.75.75 0 1 0-1.06 1.06L19.44 7h-.19c-3.92 0-6.42 2.3-8.7 4.39l-.06.06C8.15 13.6 6.04 15.5 2.75 15.5a.75.75 0 0 0 0 1.5c3.92 0 6.42-2.3 8.7-4.39l.06-.06c2.34-2.15 4.45-4.05 7.74-4.05h.19l-1.22 1.22a.75.75 0 1 0 1.06 1.06l2.5-2.5a.75.75 0 0 0 0-1.06zM2.75 7c3.25 0 5.52 1.58 7.5 3.31l-.3.28-.13.12-.68.62C7.28 9.73 5.4 8.5 2.75 8.5a.75.75 0 1 1 0-1.5m16.5 10c-3.25 0-5.52-1.58-7.5-3.31l.3-.28.13-.12.68-.62c1.86 1.6 3.74 2.83 6.39 2.83h.19l-1.22-1.22a.75.75 0 0 1 1.06-1.06l2.5 2.5a.75.75 0 0 1 0 1.06l-2.5 2.5a.75.75 0 1 1-1.06-1.06L19.44 17z",
          action: () => player.run(api.playInstantMix(track.itemId)),
        },
        ...track.artists.map((a) => ({
          label: track.artists.length === 1 ? m.ctx_go_to_artist() : `${m.ctx_go_to_artist()}: ${a.name}`,
          icon: "M17.75 14C19 14 20 15 20 16.25v.57c0 .9-.32 1.76-.9 2.44Q16.74 22.01 12 22q-4.74.01-7.1-2.74a3.8 3.8 0 0 1-.9-2.43v-.58C4 15 5.01 14 6.25 14zm0 1.5H6.25a.75.75 0 0 0-.75.75v.58c0 .53.2 1.05.54 1.46C7.3 19.76 9.26 20.5 12 20.5q4.09 0 5.96-2.21c.35-.41.54-.93.54-1.47v-.57a.75.75 0 0 0-.75-.75M12 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10m0 1.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7",
          action: () => goto(`/artist/${a.id}`),
        })),
        {
          label: m.ctx_info(),
          icon: "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20m0 1.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17m0 7c.41 0 .75.34.75.75v5a.75.75 0 0 1-1.5 0v-5c0-.41.34-.75.75-.75M12 9a1 1 0 1 0 0-2 1 1 0 0 0 0 2",
          action: () => (info = { itemId: track.itemId, name: track.name }),
        },
        {
          label: m.ctx_download(),
          icon: "M18.25 20.5a.75.75 0 1 1 0 1.5h-13a.75.75 0 1 1 0-1.5zm-6.6-18.49h.1c.38 0 .7.28.74.64l.01.1v13.7l3.72-3.73a.75.75 0 0 1 .98-.07l.08.07c.27.27.3.68.07.98l-.07.08-5 5a.75.75 0 0 1-.97.07l-.09-.07-5-5a.75.75 0 0 1 .98-1.13l.08.07L11 16.43V2.76c0-.38.28-.7.65-.75h.1z",
          action: () =>
            downloads
              .enqueue([{ itemId: track.itemId, name: track.name }])
              .then(() => toast.show(m.download_queued_one(), { kind: "info" }))
              .catch((e) => (player.error = errorMessage(e))),
        },
      ],
    };
  }

  // Native HTML5 drag & drop reorder, in list (= play-order) positions.
  // `dropAt` is the slot the dragged track would land in (insert-before
  // semantics; length = append at the end).
  let dragFrom = $state<number | null>(null);
  let dropAt = $state<number | null>(null);

  // Rows the long list keeps mounted off screen: the playing one, which the
  // pill and the follow-the-music logic watch, and the one being dragged — a
  // drag ends on its source row, and dragging scrolls the list.
  const pinnedRows = $derived([currentPos, dragFrom ?? -1].filter((position) => position >= 0));

  function onDrop() {
    if (dragFrom !== null && dropAt !== null) {
      // queue_move uses remove-then-insert semantics: dropping below the
      // origin shifts the target up by one.
      const to = dropAt > dragFrom ? dropAt - 1 : dropAt;
      if (to !== dragFrom) {
        player.run(api.queueMove(dragFrom, to));
      }
    }
    dragFrom = null;
    dropAt = null;
  }

  function onDragOver(event: DragEvent, index: number) {
    // Only a row of this queue: a link or file dragged in must not look
    // droppable here.
    if (dragFrom === null) return;
    event.preventDefault();
    // Measure the row itself, not the whole entry: the "up next" heading sits
    // in the same entry and would shift the midpoint.
    const item = event.currentTarget as HTMLElement;
    const row = (item.lastElementChild as HTMLElement | null) ?? item;
    const rect = row.getBoundingClientRect();
    dropAt = event.clientY < rect.top + rect.height / 2 ? index : index + 1;
  }

  // Queue entries carry a per-entry id, which survives moves — the stable
  // key FLIP and the long list's rows need. Entries from older builds may
  // lack it.
  const rowKeys = $derived(uniqueRowKeys(entries.map((entry) => entry.track.entryId)));
</script>

<aside class="surface relative flex w-80 shrink-0 flex-col rounded-panel bg-panel">
  <div class="flex items-center justify-between gap-2 px-4 py-3">
    {#if naming}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="w-full rounded-md border border-edge bg-panel-2 px-3 py-1 text-xs outline-none focus:border-accent"
        placeholder={m.palette_playlist_name()}
        bind:value={playlistName}
        autofocus
        onblur={() => (naming = false)}
        onkeydown={(e) => {
          // Claimed, so the view behind the panel does not act on the key
          // too (now playing closes on an Escape nobody took).
          if (e.key === "Enter") {
            e.preventDefault();
            saveAsPlaylist();
          } else if (e.key === "Escape") {
            e.preventDefault();
            naming = false;
          }
        }}
      />
    {:else}
      <div class="min-w-0">
        <h2 class="text-sm font-semibold">{m.queue_title()}</h2>
        <p class="truncate text-xs text-ink-muted tabular-nums">
          {queue.tracks.length === 1
            ? m.queue_summary_one({ duration: formatDuration(totalDurationMs) })
            : m.queue_summary_many({
                count: queue.tracks.length,
                duration: formatDuration(totalDurationMs),
              })}
        </p>
      </div>
      <div class="flex items-center gap-1">
        {#if queue.tracks.length > 0}
          <button
            class="rounded-md p-1 text-ink-muted transition-colors hover:bg-panel-2 hover:text-ink"
            onclick={() => {
              naming = true;
              playlistName = "";
            }}
            aria-label={m.queue_save_playlist()}
            title={m.queue_save_playlist()}
          >
            <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
              <path d="M3 5.75A2.75 2.75 0 0 1 5.75 3h9.96c.87 0 1.7.34 2.3.95L20.05 6c.6.6.95 1.43.95 2.3v9.96A2.75 2.75 0 0 1 18.25 21H5.75A2.75 2.75 0 0 1 3 18.25zM5.75 4.5c-.69 0-1.25.56-1.25 1.25v12.5c0 .69.56 1.25 1.25 1.25H6v-5.25C6 13.01 7 12 8.25 12h7.5c1.24 0 2.25 1 2.25 2.25v5.25h.25c.69 0 1.25-.56 1.25-1.25V8.29c0-.47-.18-.91-.51-1.24L16.95 5q-.4-.4-.95-.49v2.73c0 1.24-1 2.25-2.25 2.25h-4.5C8.01 9.5 7 8.5 7 7.25V4.5zm10.75 15v-5.25a.75.75 0 0 0-.75-.75h-7.5a.75.75 0 0 0-.75.75v5.25zm-8-15v2.75c0 .41.34.75.75.75h4.5c.41 0 .75-.34.75-.75V4.5z" />
            </svg>
          </button>
        {/if}
        {#if queue.canUndo}
          <button
            class="rounded-md p-1 text-accent transition-colors hover:bg-panel-2 hover:text-accent-hover"
            onclick={() => player.run(player.undoQueue())}
            aria-label={m.queue_undo()}
            title={m.queue_undo()}
          >
            <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
              <path d="M4.75 2c.38 0 .7.28.74.65l.01.1v5.69l4.57-4.56a6.4 6.4 0 0 1 8.88-.18l.19.18a6.4 6.4 0 0 1 0 9.06l-8.85 8.84a.75.75 0 0 1-1.06-1.06l8.85-8.84a4.9 4.9 0 0 0-6.77-7.1l-.18.16L6.56 9.5h5.69c.38 0 .7.28.74.65l.01.1c0 .38-.28.7-.65.74l-.1.01h-7.5a.75.75 0 0 1-.74-.65l-.01-.1v-7.5c0-.41.34-.75.75-.75" />
            </svg>
          </button>
        {/if}
        {#if queue.tracks.length > 0}
          <button
            class="rounded-md p-1 text-ink-muted transition-colors hover:bg-panel-2 hover:text-ink"
            onclick={openQueueMenu}
            aria-haspopup="menu"
            aria-label={m.queue_more_actions()}
            title={m.queue_more_actions()}
          >
            <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor" aria-hidden="true">
              <path d="M12 7.75a1.75 1.75 0 1 1 0-3.5 1.75 1.75 0 0 1 0 3.5m0 6a1.75 1.75 0 1 1 0-3.5 1.75 1.75 0 0 1 0 3.5M10.25 18a1.75 1.75 0 1 0 3.5 0 1.75 1.75 0 0 0-3.5 0" />
            </svg>
          </button>
        {/if}
      </div>
    {/if}
  </div>

  <!-- One entry of the list, in either kind of list. `i` is its play-order
       position, `index` its stored one. -->
  {#snippet row({ track, index }: QueueEntry, i: number)}
    <div
      role="listitem"
      oncontextmenu={(e) => onRowContextMenu(e, track, index)}
      {@attach contextMenuKey}
      draggable="true"
      ondragstart={(e) => {
        dragFrom = i;
        startReorderDrag(e);
      }}
      ondragenter={(e) => {
        // Taken like `dragover`, or a drop while the list scrolls under the
        // pointer is lost (see PlaylistTrackList.svelte).
        if (dragFrom !== null) e.preventDefault();
      }}
      ondragover={(e) => onDragOver(e, i)}
      ondrop={onDrop}
      ondragend={() => {
        dragFrom = null;
        dropAt = null;
      }}
    >
      {#if i === currentPos + 1}
        <p class="px-2 pt-3 pb-1 text-xs font-semibold text-ink-muted">
          {m.queue_up_next()}
        </p>
      {/if}
      <div
        data-current={index === queue.index}
        class="group relative flex items-center gap-2 rounded-md px-2 py-1.5
          {index === queue.index ? 'bg-panel-2' : 'hover:bg-panel-2/60'}
          {dragFrom === i ? 'opacity-40' : ''}"
      >
      {#if dropAt === i && dragFrom !== null}
        <div class="pointer-events-none absolute inset-x-1 top-0 h-0.5 rounded bg-accent"></div>
      {/if}
      {#if dropAt === i + 1 && dragFrom !== null}
        <div class="pointer-events-none absolute inset-x-1 bottom-0 h-0.5 rounded bg-accent"></div>
      {/if}
      <button
        class="flex min-w-0 flex-1 items-center gap-2 text-left"
        onclick={() => player.run(api.queueJump(index))}
      >
        <div class="w-9 shrink-0">
          <Cover itemId={track.imageItemId} tag={track.imageTag} size={96} alt="" blurhash={track.imageBlurHash} />
        </div>
        <div class="min-w-0 flex-1">
          <p class="truncate text-sm {index === queue.index ? 'text-accent' : ''}">
            {track.name}
          </p>
          <p class="truncate text-xs text-ink-muted">{track.artist}</p>
          {#if track.autoDjReason}
            <p class="truncate text-xs text-accent">{autoDjReasonLabel(track.autoDjReason)}</p>
          {/if}
        </div>
      </button>
      {#if stopsAfter({ stopAfter: armedStop, stopAfterEntry: armedStopEntry, stopAfterItem: armedStopItem }, track)}
        <!-- The armed stop belongs on the row it was armed on: nothing
             else in the list says where the music will end. -->
        <span
          class="shrink-0 text-accent"
          title={armedStopTitle}
          aria-label={m.queue_stop_after_armed()}
        >
          <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor" aria-hidden="true">
            <path d={ICON_STOP} />
          </svg>
        </span>
      {/if}
      <span class="text-xs text-ink-muted tabular-nums">
        {formatDuration(track.durationMs)}
      </span>
      <button
        class="invisible rounded p-1 text-ink-muted hover:text-ink group-hover:visible"
        onclick={() => player.run(api.queueRemove(index, track.itemId, track.entryId))}
        aria-label={m.queue_remove()}
        title={m.queue_remove()}
      >
        <svg viewBox="0 0 24 24" class="h-4 w-4" fill="currentColor">
          <path d="m4.4 4.55.07-.08a.75.75 0 0 1 .98-.07l.08.07L12 10.94l6.47-6.47a.75.75 0 1 1 1.06 1.06L13.06 12l6.47 6.47c.27.27.3.68.07.98l-.07.08a.75.75 0 0 1-.98.07l-.08-.07L12 13.06l-6.47 6.47a.75.75 0 0 1-1.06-1.06L10.94 12 4.47 5.53a.75.75 0 0 1-.07-.98l.07-.08z"/>
        </svg>
      </button>
      </div>
    </div>
  {/snippet}

  {#if queue.tracks.length === 0}
    <EmptyState
      icon="playlist"
      title={m.queue_empty()}
      action={{ label: m.nav_discover(), href: "/discover" }}
      compact
    />
  {:else if virtual}
    <div
      bind:this={listEl}
      class="min-h-0 flex-1 py-2"
      class:dragging={dragFrom !== null}
      role="list"
      ondragleave={() => (dropAt = null)}
    >
      <VList
        bind:this={vlist}
        data={entries}
        getKey={(_, i) => rowKeys[i]}
        keepMounted={pinnedRows}
        class="px-2"
        style="height: 100%;"
      >
        {#snippet children(entry, i)}
          {@render row(entry, i)}
        {/snippet}
      </VList>
    </div>
  {:else}
    <div
      bind:this={listEl}
      class="min-h-0 flex-1 overflow-y-auto p-2"
      role="list"
      ondragleave={() => (dropAt = null)}
    >
      {#each entries as entry, i (rowKeys[i])}
        <!-- A wrapper for the animation alone: an animated element has to be
             the only child of its {#each}. -->
        <div animate:listFlip={{ rows: entries.length }}>
          {@render row(entry, i)}
        </div>
      {/each}
    </div>
  {/if}

  <!-- Only while the playing entry is scrolled out of sight: it is an offer to
       go back to it, not a permanent control. -->
  {#if currentOffscreen}
    <button
      class="absolute bottom-3 left-1/2 z-10 flex -translate-x-1/2 items-center gap-1.5 whitespace-nowrap rounded-md bg-accent px-3 py-1.5 text-xs font-semibold text-(--color-on-accent) shadow-xl transition-transform hover:scale-105"
      onclick={() => revealCurrent("smooth")}
    >
      <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="currentColor" aria-hidden="true">
        <path
          d="M12 2c.38 0 .7.28.74.65l.01.1v1.79a7.5 7.5 0 0 1 6.71 6.71h1.79a.75.75 0 0 1 .1 1.5h-1.89a7.5 7.5 0 0 1-6.71 6.71v1.79a.75.75 0 0 1-1.5.1v-1.89a7.5 7.5 0 0 1-6.71-6.71H2.75a.75.75 0 0 1-.1-1.5h1.89a7.5 7.5 0 0 1 6.71-6.71V2.75c0-.41.34-.75.75-.75m0 4a6 6 0 1 0 0 12 6 6 0 0 0 0-12m0 2a4 4 0 1 1 0 8 4 4 0 0 1 0-8"
        />
      </svg>
      {m.queue_jump_to_current()}
    </button>
  {/if}
</aside>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} label={menu.label} trigger={menu.trigger} onclose={() => (menu = null)} />
{/if}
{#if addTo}
  <AddToPlaylistMenu x={addTo.x} y={addTo.y} trackIds={addTo.trackIds} onclose={() => (addTo = null)} />
{/if}
{#if info}
  <SongInfo itemId={info.itemId} name={info.name} onclose={() => (info = null)} />
{/if}

<style>
  /* The long list's rows box (VList's viewport > virtua's container). virtua
     takes pointer events off it while the list scrolls, until 150 ms after the
     last scroll — and a drag scrolls the list when it nears an edge. A row
     that cannot be hit cannot take the drop, so while a drag runs, the rows
     stay targets. */
  .dragging > :global(div) > :global(div) {
    pointer-events: auto !important;
  }
</style>
