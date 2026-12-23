import { deleteAcknowledgement } from "#lib/deleteConfirm.js";
import { goto } from "$app/navigation";
import { api } from "#lib/api.js";
import { apiLibrary } from "#lib/api/library.js";
import { errorMessage } from "#lib/appErrors.js";
import { m } from "#lib/paraglide/messages.js";
import { sonicPathEntries } from "#lib/sonicPathMenu.js";
import { confirm } from "#lib/state/confirm.svelte.js";
import { downloads } from "#lib/state/downloads.svelte.js";
import { player } from "#lib/state/player.svelte.js";
import { session } from "#lib/state/session.svelte.js";
import { sonic } from "#lib/state/sonic.svelte.js";
import { toast } from "#lib/state/toast.svelte.js";
import type { ContextMenuItem } from "#lib/components/ContextMenu.svelte";
import type { TrackDto } from "#lib/types.js";

export const TRACK_ICON = {
  play: "M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z",
  playNext: "M17.75 16a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5zM2.72 9.22a.75.75 0 0 1 .98-.07l.08.07 2 2c.27.27.3.68.07.98l-.07.08-2 2a.75.75 0 0 1-1.13-.98l.07-.08 1.47-1.47-1.47-1.47a.75.75 0 0 1 0-1.06M20.75 11a.75.75 0 0 1 0 1.5h-12a.75.75 0 0 1 0-1.5zm-3-5a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5z",
  addQueue: "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75",
  addPlaylist: "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75",
  sonic: "M12 3c.38 0 .7.28.74.65l.01.1v16.5a.75.75 0 0 1-1.5.1V3.75c0-.41.34-.75.75-.75M8.25 6c.38 0 .7.28.75.65v10.6a.75.75 0 0 1-1.49.1V6.75c0-.41.33-.75.74-.75m7.5 0c.37 0 .69.28.74.65v10.6a.75.75 0 0 1-1.49.1V6.75c0-.41.33-.75.74-.75m-11 3c.38 0 .7.28.74.65l.01.1v4.5a.75.75 0 0 1-1.5.1v-4.6c0-.41.34-.75.75-.75m14.5 0c.38 0 .7.28.75.65v4.6a.75.75 0 0 1-1.5.1v-4.6c0-.41.34-.75.75-.75",
  path: "M11 5.5a3.5 3.5 0 0 1-3 3.46v2.54h6.25c1.24 0 2.25-1 2.25-2.25v-.4a3.5 3.5 0 1 1 1.5.11v.29A3.75 3.75 0 0 1 14.25 13H8v2.04a3.5 3.5 0 1 1-1.5.1V8.86A3.5 3.5 0 1 1 11 5.5m-3.5 2a2 2 0 1 0 0-4 2 2 0 0 0 0 4m10 0a2 2 0 1 0 0-4 2 2 0 0 0 0 4m-8 11a2 2 0 1 0-4 0 2 2 0 0 0 4 0",
  mix: "M19.28 4.72a.75.75 0 1 0-1.06 1.06L19.44 7h-.19c-3.92 0-6.42 2.3-8.7 4.39l-.06.06C8.15 13.6 6.04 15.5 2.75 15.5a.75.75 0 0 0 0 1.5c3.92 0 6.42-2.3 8.7-4.39l.06-.06c2.34-2.15 4.45-4.05 7.74-4.05h.19l-1.22 1.22a.75.75 0 1 0 1.06 1.06l2.5-2.5a.75.75 0 0 0 0-1.06zM2.75 7c3.25 0 5.52 1.58 7.5 3.31l-.3.28-.13.12-.68.62C7.28 9.73 5.4 8.5 2.75 8.5a.75.75 0 1 1 0-1.5m16.5 10c-3.25 0-5.52-1.58-7.5-3.31l.3-.28.13-.12.68-.62c1.86 1.6 3.74 2.83 6.39 2.83h.19l-1.22-1.22a.75.75 0 0 1 1.06-1.06l2.5 2.5a.75.75 0 0 1 0 1.06l-2.5 2.5a.75.75 0 1 1-1.06-1.06L19.44 17z",
  album:
    "M12 18a6 6 0 1 0 0-12 6 6 0 0 0 0 12m0-16a10 10 0 1 0 0 20 10 10 0 0 0 0-20M3.5 12a8.5 8.5 0 1 1 17 0 8.5 8.5 0 0 1-17 0",
  person: "M17.75 14C19 14 20 15 20 16.25v.57c0 .9-.32 1.76-.9 2.44Q16.74 22.01 12 22q-4.74.01-7.1-2.74a3.8 3.8 0 0 1-.9-2.43v-.58C4 15 5.01 14 6.25 14zm0 1.5H6.25a.75.75 0 0 0-.75.75v.58c0 .53.2 1.05.54 1.46C7.3 19.76 9.26 20.5 12 20.5q4.09 0 5.96-2.21c.35-.41.54-.93.54-1.47v-.57a.75.75 0 0 0-.75-.75M12 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10m0 1.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7",
  info: "M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20m0 1.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17m0 7c.41 0 .75.34.75.75v5a.75.75 0 0 1-1.5 0v-5c0-.41.34-.75.75-.75M12 9a1 1 0 1 0 0-2 1 1 0 0 0 0 2",
  download: "M18.25 20.5a.75.75 0 1 1 0 1.5h-13a.75.75 0 1 1 0-1.5zm-6.6-18.49h.1c.38 0 .7.28.74.64l.01.1v13.7l3.72-3.73a.75.75 0 0 1 .98-.07l.08.07c.27.27.3.68.07.98l-.07.08-5 5a.75.75 0 0 1-.97.07l-.09-.07-5-5a.75.75 0 0 1 .98-1.13l.08.07L11 16.43V2.76c0-.38.28-.7.65-.75h.1z",
  edit: "M20.95 3.05a3.6 3.6 0 0 0-5.06 0L3.94 15c-.4.4-.7.92-.82 1.48l-1.1 4.6a.75.75 0 0 0 .9.9l4.6-1.1A3 3 0 0 0 9 20.07L20.95 8.11a3.6 3.6 0 0 0 0-5.06m-4 1.06a2.08 2.08 0 1 1 2.94 2.94l-.89.89L16.06 5zM15 6.06 17.94 9l-10 10a1.6 1.6 0 0 1-.76.43l-3.42.8.82-3.4q.1-.45.42-.77z",
  trash: "M10 5h4a2 2 0 1 0-4 0M8.5 5a3.5 3.5 0 1 1 7 0h5.75a.75.75 0 0 1 0 1.5h-1.32l-1.17 12.11A3.75 3.75 0 0 1 15.03 22H8.97a3.75 3.75 0 0 1-3.73-3.39L4.07 6.5H2.75a.75.75 0 0 1 0-1.5zm2 4.75a.75.75 0 0 0-1.5 0v7.5a.75.75 0 0 0 1.5 0zM14.25 9c.41 0 .75.34.75.75v7.5a.75.75 0 0 1-1.5 0v-7.5c0-.41.34-.75.75-.75m-7.52 9.47a2.25 2.25 0 0 0 2.24 2.03h6.06c1.15 0 2.12-.88 2.24-2.03L18.42 6.5H5.58z",
  heart:
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6",
};

/** Queue the given tracks for download and say so. Identical everywhere a
 *  track can be right-clicked, which is why it lives here. */
export async function downloadTracks(tracks: TrackDto[]) {
  if (tracks.length === 0) return;
  try {
    await downloads.enqueue(tracks.map((track) => ({ itemId: track.id, name: track.name })));
    toast.show(tracks.length === 1 ? m.download_queued_one() : m.download_queued_many({ count: tracks.length }));
  } catch (e) {
    player.error = errorMessage(e);
  }
}

/**
 * Ask, then delete the tracks from the server for good. `onRemoved` gets the
 * ids so the list they came from can drop them — the server is not asked
 * again, and a row that is gone must not sit there looking playable.
 */
export async function deleteTracks(tracks: TrackDto[], onRemoved: (ids: string[]) => void) {
  const ids = tracks.map((track) => track.id);
  if (ids.length === 0) return;
  const ok = await confirm.ask({
    title: m.delete_confirm_title(),
    body:
      ids.length === 1
        ? m.delete_track_confirm({ name: tracks[0].name })
        : m.delete_tracks_confirm({ count: ids.length }),
    confirmLabel: m.delete_action(),
    danger: true,
    acknowledge: deleteAcknowledgement(ids.length),
  });
  if (!ok) return;
  try {
    await apiLibrary.deleteItems(ids);
    onRemoved(ids);
    toast.show(m.delete_done());
  } catch (e) {
    player.error = errorMessage(e);
  }
}

/** One entry per artist; the name is only spelled out when there are several. */
function artistEntries(track: TrackDto): ContextMenuItem[] {
  return track.artists.map((artist) => ({
    label: track.artists.length === 1 ? m.ctx_go_to_artist() : `${m.ctx_go_to_artist()}: ${artist.name}`,
    icon: TRACK_ICON.person,
    action: () => goto(`/artist/${artist.id}`),
  }));
}

export interface TrackMenuHooks {
  /**
   * Play the track in the context the list stands for — its album, the
   * playlist, the search result. Left out where there is none: a "play" that
   * quietly queues a single track and nothing else is a lie about what the
   * list does. Where only this one row lacks the context (a track without an
   * album, or one its album no longer lists), the track plays on its own and
   * the entry stays enabled; `playInAlbum` does both. `disabled` keeps the
   * entry visible but inert for a row the list cannot play at all, which says
   * more than an entry that is simply not there.
   */
  play?: { run: () => void; disabled?: boolean };
  /** Open the playlist picker for these tracks (the caller knows where). */
  addToPlaylist: (tracks: TrackDto[]) => void;
  /** Open the info panel for one track. */
  info?: (track: TrackDto) => void;
  /** Open the metadata editor. Only offered when the account may edit. */
  edit?: (track: TrackDto) => void;
  /** Open the editor for a whole selection. Only offered when the account may
   *  edit and the list can select several rows. */
  editMany?: (tracks: TrackDto[]) => void;
  /** Drop the ids from the list after a server-side delete. Without it the
   *  delete entry is not offered — a deletion the list does not notice looks
   *  like a failure. */
  onRemoved?: (ids: string[]) => void;
  /** Entries only this list has, such as "remove from this playlist". They sit
   *  after the shared ones and before the destructive ones. */
  extra?: (tracks: TrackDto[]) => ContextMenuItem[];
}

/**
 * The right-click menu of a track row, shared by every list that has one.
 *
 * `tracks` is the selection the menu was opened for, in list order: one row,
 * or the rows a multi-select covers. A selection of several gets the entries
 * that make sense in bulk and nothing that names a single track.
 */
export function trackMenuItems(tracks: TrackDto[], hooks: TrackMenuHooks): ContextMenuItem[] {
  if (tracks.length === 0) return [];
  const ids = tracks.map((track) => track.id);
  const many = tracks.length > 1;
  const track = tracks[0];

  const items: ContextMenuItem[] = [];
  if (!many && hooks.play) {
    const play = hooks.play;
    items.push({
      label: m.album_play(),
      icon: TRACK_ICON.play,
      disabled: play.disabled,
      action: () => play.run(),
    });
  }
  items.push(
    {
      label: m.album_play_next(),
      icon: TRACK_ICON.playNext,
      action: () => player.run(api.enqueueTracks(ids, true)),
    },
    {
      label: m.album_add_to_queue(),
      icon: TRACK_ICON.addQueue,
      action: () => player.run(api.enqueueTracks(ids, false)),
    },
    {
      label: m.add_to_playlist(),
      icon: TRACK_ICON.addPlaylist,
      group: true,
      action: () => hooks.addToPlaylist(tracks),
    },
  );

  if (!many) {
    items.push({
      label: m.ctx_instant_mix(),
      icon: TRACK_ICON.mix,
      action: () => player.run(api.playInstantMix(track.id)),
    });
    items.push({
      label: m.ctx_sonic_radio(),
      icon: TRACK_ICON.sonic,
      action: () => void sonic.radio(track.id),
    });
    items.push(...sonicPathEntries(track, TRACK_ICON.path));
    items.push({
      label: m.ctx_go_to_album(),
      group: true,
      icon: TRACK_ICON.album,
      disabled: !track.albumId,
      action: () => goto(`/album/${track.albumId}`),
    });
    items.push(...artistEntries(track));
    if (hooks.info) {
      items.push({
        label: m.ctx_info(),
        icon: TRACK_ICON.info,
        action: () => hooks.info?.(track),
      });
    }
    if (hooks.edit && session.info?.canEdit) {
      items.push({
        label: m.ctx_edit(),
        icon: TRACK_ICON.edit,
        action: () => hooks.edit?.(track),
      });
    }
  }

  if (many && hooks.editMany && session.info?.canEdit) {
    items.push({
      label: m.edit_bulk_menu({ count: tracks.length }),
      icon: TRACK_ICON.edit,
      action: () => hooks.editMany?.(tracks),
    });
  }

  // The list's own entries and Download form a group; deleting stands apart.
  const extra = hooks.extra?.(tracks) ?? [];
  items.push(...extra.map((item, i) => (i === 0 ? { ...item, group: true } : item)));
  items.push({
    group: extra.length === 0,
    label: m.ctx_download(),
    icon: TRACK_ICON.download,
    action: () => void downloadTracks(tracks),
  });
  if (hooks.onRemoved && session.info?.canDelete) {
    const onRemoved = hooks.onRemoved;
    items.push({
      label: m.delete_from_server(),
      icon: TRACK_ICON.trash,
      danger: true,
      group: true,
      action: () => void deleteTracks(tracks, onRemoved),
    });
  }
  return items;
}
