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
album, save as a playlist. On the desktop: tray icon, close and start to the
tray, one instance, media keys.

## Not there yet

- Visualizer and projector window (planned: a WebView window just for these)
- Mini player
- Windows: taskbar preview, installer, updater
- Downloads, metadata editor, deleting items
- Discover, smart views, recently added, history, year in review, stats
- Sonic similarity, track info, command palette, configurable shortcuts
- Playlist editing (rename, reorder, remove, duplicates), drag onto playlists,
  multi-select, auto-scroll while dragging in the queue
- Accent colors, Mica and light appearance, layout settings
- Translated player and server errors (they show the backend's English text)
- Sleep timer, playback speed, equalizer presets, audio profiles settings
- Taking over the WebView app's data at the cutover
