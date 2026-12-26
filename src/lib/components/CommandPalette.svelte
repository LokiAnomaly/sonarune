<script lang="ts">
  import { goto } from "$app/navigation";
  import { api } from "#lib/api.js";
  import { apiLibrary } from "#lib/api/library.js";
  import { errorMessage } from "#lib/appErrors.js";
  import { m } from "#lib/paraglide/messages.js";
  import Cover from "./Cover.svelte";
  import { playInAlbum } from "#lib/playInAlbum.js";
  import { palette } from "#lib/state/palette.svelte.js";
  import { player } from "#lib/state/player.svelte.js";
  import { playOrderItemIds } from "#lib/queueOrder.js";
  import { playlists } from "#lib/state/playlists.svelte.js";
  import { toast } from "#lib/state/toast.svelte.js";
  import type { SearchResults, TrackDto } from "#lib/types.js";

  interface Entry {
    id: string;
    group: "commands" | "results";
    label: string;
    sub?: string;
    icon?: string;
    cover?: { itemId: string | null; tag: string | null; blurhash: string | null; round?: boolean };
    disabled?: boolean;
    run: () => void;
  }

  const I = {
    play: "M5 5.27c0-1.7 1.83-2.79 3.33-1.97l12.36 6.72a2.25 2.25 0 0 1 0 3.96L8.33 20.7A2.25 2.25 0 0 1 5 18.73z",
    next: "M3 4.75c0-1.4 1.58-2.24 2.74-1.44l10.5 7.2c1 .68 1.01 2.17 0 2.87l-10.5 7.3A1.75 1.75 0 0 1 3 19.25zm18-1a.75.75 0 0 0-1.5 0v16.5a.75.75 0 0 0 1.5 0z",
    prev: "M3 3.75a.75.75 0 0 1 1.5 0v16.5a.75.75 0 0 1-1.5 0zm18 1c0-1.4-1.58-2.24-2.74-1.44l-10.5 7.2a1.75 1.75 0 0 0 0 2.87l10.5 7.3c1.15.81 2.74-.02 2.74-1.43z",
    queue: "M3.25 17.5a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5zm-3.5-7a1.25 1.25 0 1 1 0 2.5 1.25 1.25 0 0 1 0-2.5m3.5.5h14.5a.75.75 0 0 1 .1 1.5H6.75a.75.75 0 0 1-.1-1.5zh14.5z",
    mic: "M18.25 11c.38 0 .7.28.74.65l.01.1v.5a6.75 6.75 0 0 1-6.25 6.73v2.27a.75.75 0 0 1-1.5.1v-2.37A6.75 6.75 0 0 1 5 12.48v-.73a.75.75 0 0 1 1.5-.1v.6a5.25 5.25 0 0 0 5.03 5.25h.72a5.25 5.25 0 0 0 5.25-5.03v-.72c0-.41.34-.75.75-.75M12 2a4 4 0 0 1 4 4v6a4 4 0 0 1-8 0V6a4 4 0 0 1 4-4m0 1.5A2.5 2.5 0 0 0 9.5 6v6a2.5 2.5 0 0 0 5 0V6A2.5 2.5 0 0 0 12 3.5",
    bars: "M5.75 3C6.99 3 8 4 8 5.25v13.5a2.25 2.25 0 1 1-4.5 0V5.25C3.5 4 4.5 3 5.75 3m6.5 4c1.24 0 2.25 1 2.25 2.25v9.5a2.25 2.25 0 1 1-4.5 0v-9.5C10 8 11 7 12.25 7m6.5 4c1.24 0 2.25 1 2.25 2.25v5.5a2.25 2.25 0 1 1-4.5 0v-5.5c0-1.24 1-2.25 2.25-2.25m-13-6.5a.75.75 0 0 0-.75.75v13.5a.75.75 0 0 0 1.5 0V5.25a.75.75 0 0 0-.75-.75m6.5 4a.75.75 0 0 0-.75.75v9.5a.75.75 0 0 0 1.5 0v-9.5a.75.75 0 0 0-.75-.75m6.5 4a.75.75 0 0 0-.75.75v5.5a.75.75 0 0 0 1.5 0v-5.5a.75.75 0 0 0-.75-.75",
    expand: "M4.5 5.75c0-.69.56-1.25 1.25-1.25h2a.75.75 0 0 0 0-1.5h-2A2.75 2.75 0 0 0 3 5.75v2a.75.75 0 0 0 1.5 0zm0 12.5c0 .69.56 1.25 1.25 1.25h2a.75.75 0 0 1 0 1.5h-2A2.75 2.75 0 0 1 3 18.25v-2a.75.75 0 0 1 1.5 0zM18.25 4.5c.69 0 1.25.56 1.25 1.25v2a.75.75 0 0 0 1.5 0v-2A2.75 2.75 0 0 0 18.25 3h-2a.75.75 0 0 0 0 1.5zm1.25 13.75c0 .69-.56 1.25-1.25 1.25h-2a.75.75 0 0 0 0 1.5h2A2.75 2.75 0 0 0 21 18.25v-2a.75.75 0 0 0-1.5 0z",
    home: "M10.55 2.53c.84-.7 2.06-.7 2.9 0l6.75 5.7c.5.42.8 1.05.8 1.71v9.31c0 .97-.78 1.75-1.75 1.75h-3.5c-.97 0-1.75-.78-1.75-1.75v-5a.25.25 0 0 0-.25-.25h-3.5a.25.25 0 0 0-.25.25v5c0 .97-.78 1.75-1.75 1.75h-3.5C3.78 21 3 20.22 3 19.25v-9.3c0-.67.3-1.3.8-1.73zm1.93 1.15a.75.75 0 0 0-.96 0l-6.75 5.7a.8.8 0 0 0-.27.56v9.31c0 .14.11.25.25.25h3.5q.23-.01.25-.25v-5c0-.97.78-1.75 1.75-1.75h3.5c.97 0 1.75.78 1.75 1.75v5q.02.23.25.25h3.5q.23-.01.25-.25v-9.3q0-.36-.27-.58z",
    grid: "M8.75 13C9.99 13 11 14 11 15.25v3.5C11 19.99 10 21 8.75 21h-3.5C4.01 21 3 20 3 18.75v-3.5C3 14.01 4 13 5.25 13zm10 0c1.24 0 2.25 1 2.25 2.25v3.5c0 1.24-1 2.25-2.25 2.25h-3.5C14.01 21 13 20 13 18.75v-3.5c0-1.24 1-2.25 2.25-2.25zm-10 1.5h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75m10 0h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75M8.75 3C9.99 3 11 4 11 5.25v3.5C11 9.99 10 11 8.75 11h-3.5C4.01 11 3 10 3 8.75v-3.5C3 4.01 4 3 5.25 3zm10 0C19.99 3 21 4 21 5.25v3.5C21 9.99 20 11 18.75 11h-3.5C14.01 11 13 10 13 8.75v-3.5C13 4.01 14 3 15.25 3zm-10 1.5h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75m10 0h-3.5a.75.75 0 0 0-.75.75v3.5c0 .41.34.75.75.75h3.5c.41 0 .75-.34.75-.75v-3.5a.75.75 0 0 0-.75-.75",
    person: "M17.75 14C19 14 20 15 20 16.25v.57c0 .9-.32 1.76-.9 2.44Q16.74 22.01 12 22q-4.74.01-7.1-2.74a3.8 3.8 0 0 1-.9-2.43v-.58C4 15 5.01 14 6.25 14zm0 1.5H6.25a.75.75 0 0 0-.75.75v.58c0 .53.2 1.05.54 1.46C7.3 19.76 9.26 20.5 12 20.5q4.09 0 5.96-2.21c.35-.41.54-.93.54-1.47v-.57a.75.75 0 0 0-.75-.75M12 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10m0 1.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7",
    note: "M19.7 2.15q.3.23.3.6V16.5a3.5 3.5 0 1 1-1.5-2.87V7.76L10 10.3v8.19a3.5 3.5 0 1 1-1.5-2.87V5.75c0-.33.22-.62.53-.72l10-3a.8.8 0 0 1 .67.12M10 8.75l8.5-2.56V3.76L10 6.3zM6.5 16.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4m8 0a2 2 0 1 0 4 0 2 2 0 0 0-4 0",
    playlist: "M5.25 3C4.01 3 3 4 3 5.25v11c0 1.24 1 2.25 2.25 2.25h11c1.24 0 2.25-1 2.25-2.25v-11c0-1.24-1-2.25-2.25-2.25zM4.5 5.25c0-.41.34-.75.75-.75h11c.41 0 .75.34.75.75v11c0 .41-.34.75-.75.75h-11a.75.75 0 0 1-.75-.75zM7.75 21c-.98 0-1.81-.63-2.12-1.5h10.62c1.8 0 3.25-1.46 3.25-3.25V5.63c.87.3 1.5 1.14 1.5 2.12v8.5A4.75 4.75 0 0 1 16.25 21zm3-14.5c.41 0 .75.34.75.75V10h2.75a.75.75 0 0 1 0 1.5H11.5v2.75a.75.75 0 0 1-1.5 0V11.5H7.25a.75.75 0 0 1 0-1.5H10V7.25c0-.41.34-.75.75-.75",
    search: "M16.1 17.16a8 8 0 1 1 1.06-1.06l4.62 4.62a.75.75 0 1 1-1.06 1.06zM17.5 11a6.5 6.5 0 1 0-13 0 6.5 6.5 0 0 0 13 0",
    sliders: "M12.01 2.25q1.11.01 2.18.25c.32.07.55.33.59.65l.17 1.53a1.38 1.38 0 0 0 1.92 1.11l1.4-.61c.3-.13.64-.06.85.17a10 10 0 0 1 2.2 3.8c.1.3 0 .63-.26.82l-1.25.92a1.38 1.38 0 0 0 0 2.22l1.25.92c.26.19.36.52.27.82a10 10 0 0 1-2.2 3.8.75.75 0 0 1-.85.17l-1.4-.62a1.38 1.38 0 0 0-1.93 1.12l-.17 1.52a.75.75 0 0 1-.58.65 9.5 9.5 0 0 1-4.4 0 .75.75 0 0 1-.57-.65l-.17-1.52a1.38 1.38 0 0 0-1.93-1.11l-1.4.62a.75.75 0 0 1-.85-.18 10 10 0 0 1-2.2-3.8c-.1-.3 0-.63.26-.82l1.25-.92a1.38 1.38 0 0 0 0-2.22l-1.24-.92a.75.75 0 0 1-.28-.82 10 10 0 0 1 2.2-3.8c.23-.23.57-.3.86-.17l1.4.62c.4.17.86.15 1.25-.08.38-.22.63-.6.68-1.04l.17-1.53a.75.75 0 0 1 .58-.65q1.08-.24 2.2-.25m0 1.5q-.67 0-1.35.12l-.11.97a2.9 2.9 0 0 1-4.03 2.33l-.9-.4A8 8 0 0 0 4.29 9.1l.8.59a2.88 2.88 0 0 1 0 4.64l-.8.59a8 8 0 0 0 1.35 2.32l.9-.4a2.88 2.88 0 0 1 4.02 2.32l.1.99q1.35.22 2.7 0l.1-.99a2.88 2.88 0 0 1 4.02-2.32l.9.4a8 8 0 0 0 1.35-2.32l-.8-.59a2.88 2.88 0 0 1 0-4.64l.8-.59a8 8 0 0 0-1.35-2.32l-.9.4q-.55.24-1.15.24c-1.47 0-2.7-1.1-2.86-2.57l-.11-.97q-.68-.11-1.34-.12M12 8.25a3.75 3.75 0 1 1 0 7.5 3.75 3.75 0 0 1 0-7.5m0 1.5a2.25 2.25 0 1 0 0 4.5 2.25 2.25 0 0 0 0-4.5",
    save: "M3 5.75A2.75 2.75 0 0 1 5.75 3h9.96c.87 0 1.7.34 2.3.95L20.05 6c.6.6.95 1.43.95 2.3v9.96A2.75 2.75 0 0 1 18.25 21H5.75A2.75 2.75 0 0 1 3 18.25zM5.75 4.5c-.69 0-1.25.56-1.25 1.25v12.5c0 .69.56 1.25 1.25 1.25H6v-5.25C6 13.01 7 12 8.25 12h7.5c1.24 0 2.25 1 2.25 2.25v5.25h.25c.69 0 1.25-.56 1.25-1.25V8.29c0-.47-.18-.91-.51-1.24L16.95 5q-.4-.4-.95-.49v2.73c0 1.24-1 2.25-2.25 2.25h-4.5C8.01 9.5 7 8.5 7 7.25V4.5zm10.75 15v-5.25a.75.75 0 0 0-.75-.75h-7.5a.75.75 0 0 0-.75.75v5.25zm-8-15v2.75c0 .41.34.75.75.75h4.5c.41 0 .75-.34.75-.75V4.5z",
    moon: "M20.03 17a10 10 0 0 1-16.9.68.75.75 0 0 1 .36-1.13c3.77-1.35 5.79-2.91 6.96-5.15 1.23-2.35 1.55-4.93.69-8.46A.75.75 0 0 1 11.9 2 10 10 0 0 1 20.03 17m-8.25-4.9c-1.25 2.39-3.31 4.1-6.82 5.5a8.5 8.5 0 0 0 13.77-1.35 8.5 8.5 0 0 0-5.9-12.63c.64 3.39.22 6.05-1.05 8.48",
    mix: "M19.28 4.72a.75.75 0 1 0-1.06 1.06L19.44 7h-.19c-3.92 0-6.42 2.3-8.7 4.39l-.06.06C8.15 13.6 6.04 15.5 2.75 15.5a.75.75 0 0 0 0 1.5c3.92 0 6.42-2.3 8.7-4.39l.06-.06c2.34-2.15 4.45-4.05 7.74-4.05h.19l-1.22 1.22a.75.75 0 1 0 1.06 1.06l2.5-2.5a.75.75 0 0 0 0-1.06zM2.75 7c3.25 0 5.52 1.58 7.5 3.31l-.3.28-.13.12-.68.62C7.28 9.73 5.4 8.5 2.75 8.5a.75.75 0 1 1 0-1.5m16.5 10c-3.25 0-5.52-1.58-7.5-3.31l.3-.28.13-.12.68-.62c1.86 1.6 3.74 2.83 6.39 2.83h.19l-1.22-1.22a.75.75 0 0 1 1.06-1.06l2.5 2.5a.75.75 0 0 1 0 1.06l-2.5 2.5a.75.75 0 1 1-1.06-1.06L19.44 17z",
    target:
      "M12 2c.38 0 .7.28.74.65l.01.1v1.79a7.5 7.5 0 0 1 6.71 6.71h1.79a.75.75 0 0 1 .1 1.5h-1.89a7.5 7.5 0 0 1-6.71 6.71v1.79a.75.75 0 0 1-1.5.1v-1.89a7.5 7.5 0 0 1-6.71-6.71H2.75a.75.75 0 0 1-.1-1.5h1.89a7.5 7.5 0 0 1 6.71-6.71V2.75c0-.41.34-.75.75-.75m0 4a6 6 0 1 0 0 12 6 6 0 0 0 0-12m0 2a4 4 0 1 1 0 8 4 4 0 0 1 0-8",
  };

  let query = $state("");
  let activeIndex = $state(0);
  let results = $state<SearchResults | null>(null);
  /** Inline "save queue as playlist" mode. */
  let naming = $state(false);
  let playlistName = $state("");
  let listEl = $state<HTMLElement | null>(null);

  let timer: ReturnType<typeof setTimeout> | undefined;
  let requestId = 0;

  function close() {
    palette.close();
  }

  function go(path: string) {
    close();
    goto(path);
  }

  /** Play a searched track in its album context (same as the search page). */
  function playTrack(track: TrackDto) {
    player.run(playInAlbum(track.id, track.albumId));
  }

  /** Same as "Save queue as playlist" in the queue panel. */
  async function savePlaylist() {
    const name = playlistName.trim();
    // In play order, as the queue panel shows it (shuffle included).
    const trackIds = playOrderItemIds(player.queue);
    if (!name || trackIds.length === 0) return;
    close();
    try {
      await apiLibrary.createPlaylist(name, trackIds);
      // The sidebar lists playlists from this store, which nothing polls.
      playlists.refresh();
      toast.show(m.playlist_created());
    } catch (e) {
      player.error = errorMessage(e);
    }
  }

  function sleep(minutes: number | null, endOfTrack: boolean) {
    close();
    player.run(api.setSleepTimer(minutes, endOfTrack));
  }

  const commands = $derived.by((): Entry[] => {
    const queueEmpty = player.queue.tracks.length === 0;
    const current = player.state.current;
    const sleepLabel = (detail: string) => `${m.sleep_timer()}: ${detail}`;
    return [
      { label: m.cmd_play_pause(), icon: I.play, run: () => { close(); player.run(player.toggle()); } },
      { label: m.cmd_next(), icon: I.next, run: () => { close(); player.run(player.next()); } },
      { label: m.cmd_prev(), icon: I.prev, run: () => { close(); player.run(player.prev()); } },
      { label: m.cmd_toggle_queue(), icon: I.queue, run: () => { close(); player.toggleQueuePanel(); } },
      { label: m.cmd_toggle_lyrics(), icon: I.mic, run: () => { close(); player.toggleLyricsPanel(); } },
      { label: m.cmd_open_visualizer(), icon: I.bars, run: () => go("/visualizer") },
      { label: m.cmd_open_fullscreen(), icon: I.expand, run: () => go("/now-playing") },
      { label: m.cmd_go_home(), icon: I.home, run: () => go("/home") },
      { label: m.cmd_go_albums(), icon: I.grid, run: () => go("/") },
      { label: m.cmd_go_artists(), icon: I.person, run: () => go("/artists") },
      { label: m.cmd_go_songs(), icon: I.note, run: () => go("/songs") },
      { label: m.cmd_go_playlists(), icon: I.playlist, run: () => go("/playlists") },
      { label: m.cmd_go_search(), icon: I.search, run: () => go("/search") },
      { label: m.cmd_go_settings(), icon: I.sliders, run: () => go("/settings") },
      {
        label: m.queue_save_playlist(),
        icon: I.save,
        disabled: queueEmpty,
        run: () => {
          naming = true;
          playlistName = "";
        },
      },
      { label: sleepLabel(m.sleep_end_of_track()), icon: I.moon, run: () => sleep(null, true) },
      { label: sleepLabel(m.sleep_minutes({ minutes: 15 })), icon: I.moon, run: () => sleep(15, false) },
      { label: sleepLabel(m.sleep_minutes({ minutes: 30 })), icon: I.moon, run: () => sleep(30, false) },
      { label: sleepLabel(m.sleep_minutes({ minutes: 60 })), icon: I.moon, run: () => sleep(60, false) },
      { label: sleepLabel(m.sleep_off()), icon: I.moon, run: () => sleep(null, false) },
      {
        label: m.queue_jump_to_current(),
        icon: I.target,
        disabled: !current,
        run: () => {
          close();
          player.jumpToCurrent();
        },
      },
      {
        label: m.cmd_instant_mix_current(),
        icon: I.mix,
        disabled: !current,
        run: () => {
          const itemId = current?.itemId;
          close();
          if (itemId) player.run(api.playInstantMix(itemId));
        },
      },
    ].map((c, i) => ({ ...c, id: `cmd-${i}`, group: "commands" as const }));
  });

  /** Every whitespace-separated query word must appear in the label. */
  function matches(label: string, terms: string[]): boolean {
    const lower = label.toLowerCase();
    return terms.every((t) => lower.includes(t));
  }

  const entries = $derived.by((): Entry[] => {
    const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const cmds = terms.length === 0 ? commands : commands.filter((c) => matches(c.label, terms));
    const out = [...cmds];
    if (results && terms.length > 0) {
      for (const album of results.albums.slice(0, 4)) {
        out.push({
          id: `album-${album.id}`,
          group: "results",
          label: album.name,
          sub: album.artist,
          cover: { itemId: album.id, tag: album.imageTag, blurhash: album.imageBlurHash },
          run: () => go(`/album/${album.id}`),
        });
      }
      for (const track of results.tracks.slice(0, 4)) {
        out.push({
          id: `track-${track.id}`,
          group: "results",
          label: track.name,
          sub: track.album ? `${track.artist} · ${track.album}` : track.artist,
          cover: { itemId: track.imageItemId, tag: track.imageTag, blurhash: track.imageBlurHash },
          run: () => {
            close();
            playTrack(track);
          },
        });
      }
      for (const artist of results.artists.slice(0, 3)) {
        out.push({
          id: `artist-${artist.id}`,
          group: "results",
          label: artist.name,
          sub: m.artist_eyebrow(),
          cover: { itemId: artist.id, tag: artist.imageTag, blurhash: artist.imageBlurHash, round: true },
          run: () => go(`/artist/${artist.id}`),
        });
      }
    }
    return out;
  });

  // Debounced search (250 ms) with a stale-response guard.
  $effect(() => {
    const term = query.trim();
    clearTimeout(timer);
    const id = ++requestId;
    if (!term) {
      results = null;
      return;
    }
    timer = setTimeout(async () => {
      try {
        const r = await api.search(term);
        if (id === requestId) results = r;
      } catch {
        if (id === requestId) results = null;
      }
    }, 250);
    return () => clearTimeout(timer);
  });

  // Reset the highlight when the query or search results change. Not keyed on
  // `entries` — that recomputes on every 400 ms player tick and would keep
  // snapping the selection back to the top.
  $effect(() => {
    void query;
    void results;
    activeIndex = 0;
  });

  $effect(() => {
    const el = listEl?.querySelector(`[data-index="${activeIndex}"]`);
    el?.scrollIntoView({ block: "nearest" });
  });

  function move(delta: number) {
    if (entries.length === 0) return;
    let next = activeIndex;
    for (let step = 0; step < entries.length; step++) {
      next = (next + delta + entries.length) % entries.length;
      if (!entries[next].disabled) break;
    }
    activeIndex = next;
  }

  function onKeydown(event: KeyboardEvent) {
    // A key an overlay on top already handled (a confirmation's Escape).
    if (event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (naming) naming = false;
      else close();
      return;
    }
    if (naming) {
      if (event.key === "Enter") {
        event.preventDefault();
        savePlaylist();
      }
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      move(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      move(-1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const entry = entries[activeIndex];
      if (entry && !entry.disabled) entry.run();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="fixed inset-0 z-40 flex justify-center bg-black/75 pt-[14vh]"
  onclick={(e) => {
    if (e.target === e.currentTarget) close();
  }}
>
  <div
    class="overlay flex h-fit max-h-[62vh] w-full max-w-xl flex-col overflow-hidden rounded-overlay"
    role="dialog"
    aria-modal="true"
  >
    {#if naming}
      <div class="flex items-center gap-3 px-4 py-3">
        <svg viewBox="0 0 24 24" class="h-5 w-5 shrink-0 text-ink-muted" fill="currentColor" aria-hidden="true">
          <path d={I.save} />
        </svg>
        <input
          type="text"
          bind:value={playlistName}
          placeholder={m.palette_playlist_name()}
          class="w-full bg-transparent text-md outline-none placeholder:text-ink-muted"
          {@attach (node: HTMLInputElement) => node.focus()}
        />
      </div>
      <p class="border-t border-edge px-4 py-2.5 text-xs text-ink-muted">
        {m.queue_save_playlist()} · {m.palette_key_enter()} ↵
      </p>
    {:else}
      <div class="flex items-center gap-3 px-4 py-3">
        <svg viewBox="0 0 24 24" class="h-5 w-5 shrink-0 text-ink-muted" fill="currentColor" aria-hidden="true">
          <path d={I.search} />
        </svg>
        <input
          type="text"
          bind:value={query}
          placeholder={m.palette_placeholder()}
          class="w-full bg-transparent text-md outline-none placeholder:text-ink-muted"
          {@attach (node: HTMLInputElement) => node.focus()}
        />
      </div>

      <div bind:this={listEl} class="min-h-0 overflow-y-auto border-t border-edge p-1.5">
        {#if entries.length === 0}
          <p class="px-3 py-4 text-sm text-ink-muted">{m.palette_no_results()}</p>
        {/if}
        {#each entries as entry, i (entry.id)}
          {#if i === 0 && entry.group === "commands"}
            <p class="px-3 pb-1 pt-2 text-xs font-semibold text-ink-muted ">
              {m.palette_commands()}
            </p>
          {/if}
          {#if entry.group === "results" && (i === 0 || entries[i - 1].group === "commands")}
            <p class="px-3 pb-1 pt-2 text-xs font-semibold text-ink-muted ">
              {m.palette_results()}
            </p>
          {/if}
          <button
            class="flex w-full items-center gap-3 rounded-md px-3 py-2 text-left text-sm transition-colors
              {i === activeIndex ? 'bg-ink/10' : ''}
              {entry.disabled ? 'opacity-40' : ''}"
            data-index={i}
            disabled={entry.disabled}
            onmousemove={() => {
              if (!entry.disabled) activeIndex = i;
            }}
            onclick={() => {
              if (!entry.disabled) entry.run();
            }}
          >
            {#if entry.cover}
              <div class="w-9 shrink-0">
                <Cover
                  itemId={entry.cover.itemId}
                  tag={entry.cover.tag}
                  size={96}
                  alt=""
                  blurhash={entry.cover.blurhash}
                  round={entry.cover.round ?? false}
                />
              </div>
            {:else if entry.icon}
              <svg viewBox="0 0 24 24" class="h-4.5 w-4.5 shrink-0 text-ink-muted" fill="currentColor" aria-hidden="true">
                <path d={entry.icon} />
              </svg>
            {/if}
            <span class="min-w-0 flex-1">
              <span class="block truncate">{entry.label}</span>
              {#if entry.sub}
                <span class="block truncate text-xs text-ink-muted">{entry.sub}</span>
              {/if}
            </span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>
