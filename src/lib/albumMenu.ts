import { api } from "#lib/api.js";
import { m } from "#lib/paraglide/messages.js";
import { player } from "#lib/state/player.svelte.js";
import type { ContextMenuItem } from "#lib/components/ContextMenu.svelte";
import type { AlbumDto } from "#lib/types.js";

const ICON = {
  play: "M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z",
  playNext: "M17.75 16a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5zM2.72 9.22a.75.75 0 0 1 .98-.07l.08.07 2 2c.27.27.3.68.07.98l-.07.08-2 2a.75.75 0 0 1-1.13-.98l.07-.08 1.47-1.47-1.47-1.47a.75.75 0 0 1 0-1.06M20.75 11a.75.75 0 0 1 0 1.5h-12a.75.75 0 0 1 0-1.5zm-3-5a.75.75 0 0 1 0 1.5h-9a.75.75 0 0 1 0-1.5z",
  addQueue: "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75",
  addPlaylist: "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75",
  heart:
    "M12.82 5.58 12 6.4l-.82-.82a5.37 5.37 0 1 0-7.6 7.6l7.89 7.9c.3.29.77.29 1.06 0l7.9-7.9a5.38 5.38 0 1 0-7.61-7.6",
};

/**
 * Right-click menu items for an album card, shared by every album grid.
 * `onAddToPlaylist` opens the playlist picker (the caller fetches the album's
 * track ids); `onFavorite` toggles the favorite (the caller mutates local
 * state so the heart updates immediately).
 */
export function albumMenuItems(
  album: AlbumDto,
  onAddToPlaylist: () => void,
  onFavorite: () => void,
): ContextMenuItem[] {
  return [
    { label: m.album_play(), icon: ICON.play, action: () => player.run(api.playAlbum(album.id, 0)) },
    {
      label: m.album_play_next(),
      icon: ICON.playNext,
      action: () => player.run(api.enqueueAlbum(album.id, true)),
    },
    {
      label: m.album_add_to_queue(),
      icon: ICON.addQueue,
      action: () => player.run(api.enqueueAlbum(album.id, false)),
    },
    { label: m.add_to_playlist(), icon: ICON.addPlaylist, action: onAddToPlaylist, group: true },
    {
      label: album.isFavorite ? m.favorite_remove() : m.favorite_add(),
      icon: ICON.heart,
      action: onFavorite,
    },
  ];
}
