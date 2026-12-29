# sonarune-slint

A native Slint interface on `sonarune-core`, built next to the WebView app
until it can replace it.

```sh
cargo run -p sonarune-slint          # from src-tauri/
node scripts/devserver/server.mjs    # a stand-in server, any user and password
```

It keeps its own data directory and credentials (`io.sonarune.app.slint`), so
it can run next to an installed Sonarune. `SONARUNE_SLINT_DATA=<dir>` moves the
data elsewhere. Texts come from `messages/{en,de}.json`: write `Tr.<key>` in a
`.slint` file and `build.rs` does the rest.

## There

Sign-in (password, Quick Connect, certificate confirmation), Home, Albums,
Artists, Songs, Playlists, Collections, Genres, Favorites, Search, their detail
pages, player bar, queue, lyrics, track menu, and the main settings. In the
queue: drag to reorder, undo, remove played or duplicates, stop after a track or
album, save as a playlist. Playlists: create, rename, duplicate, delete, remove,
reorder, clean up duplicates, copy or move tracks; Ctrl/Shift selection and
dragging tracks onto a playlist in the sidebar. Listening:
waveform seek bar, playback speed, sleep timer, equalizer presets, track info,
a full-window lyrics view with per-track timing correction, and a blurred cover
behind album and artist pages. Discovery:
recently added, Discover with decades and long-not-heard albums, smart views,
recent searches, Auto DJ with its mix seeds, sonic radio and sonic path. On the desktop: tray icon, close and start to the
tray, one instance, media keys. History and library care: the play history by
day, year in review, listening stats, downloads, editing metadata (one track or
many) and deleting tracks or albums from the server.

## Not there yet

- Visualizer and projector window (planned: a WebView window just for these)
- Mini player
- Windows: taskbar preview, installer, updater
- Command palette, configurable shortcuts
- Dragging album tiles onto playlists (use their right-click menu), filtering
  inside a playlist, auto-scroll while dragging
- Accent colors, Mica and light appearance, layout settings
- Translated player and server errors (they show the backend's English text)
- Audio profiles settings
- Turning off the extra confirmation before deleting (it is always asked)
- Word-by-word lyrics, automatic accent color from the cover
- Taking over the WebView app's data at the cutover
