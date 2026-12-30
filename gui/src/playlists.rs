//! Playlists: making and changing them, the track menu, and dragging rows.

use slint::Model;
use sonarune_core::api::types::TrackDto;
use sonarune_core::commands;
use sonarune_core::commands_library as library;

use crate::backend::core;
use crate::care;
use crate::i18n::{t, tf};
use crate::overlay::{entry, item, separated};
use crate::pages::Route;
use crate::ui::{run, spawn, Ui};
use crate::MenuEntry;

/// Height of a track row and of a sidebar playlist, as drawn.
const SIDEBAR_ROW: f32 = 30.0;

/// A drag of track rows in progress.
pub struct Drag {
    rows: Vec<(usize, usize)>,
    from: usize,
    start_y: f32,
    over_playlist: Option<usize>,
    move_to: Option<usize>,
}

fn counted(base: &str, count: usize, args: &[(&str, &str)]) -> String {
    let key = if count == 1 {
        format!("{base}_one")
    } else {
        format!("{base}_many")
    };
    let count = count.to_string();
    let mut args = args.to_vec();
    args.push(("count", &count));
    tf(&key, &args)
}

/// Entry ids more than one row carries. Jellyfin 10.11 hands out the track's id
/// for them, so removing or moving such an entry hits every copy or the first.
pub fn shares_entries(entries: &[String]) -> bool {
    let mut seen = std::collections::HashSet::new();
    !entries.iter().all(|id| seen.insert(id))
}

impl Ui {
    pub fn playlist_names(&self) -> Vec<(String, String)> {
        self.playlists
            .iter()
            .map(|card| (card.id.to_string(), card.title.to_string()))
            .collect()
    }

    /// The sidebar, and the page when it shows playlists.
    fn playlists_changed(&self) {
        self.load_playlists();
        if self.route() == Route::Playlists {
            self.load();
        }
    }

    pub fn new_playlist(&self, track_ids: Vec<String>) {
        self.prompt(
            t("playlist_new"),
            String::new(),
            t("settings_save"),
            |_, name| {
                spawn(
                    library::create_playlist(&core().state, name, track_ids),
                    |ui, result| match result {
                        Ok(_) => {
                            ui.toast(&t("playlist_created"));
                            ui.playlists_changed();
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            },
        );
    }

    fn rename_playlist(&self, id: String, name: String) {
        self.prompt(t("playlist_rename"), name, t("settings_save"), |_, name| {
            spawn(
                library::rename_playlist(&core().state, id.clone(), name),
                move |ui, result| match result {
                    Ok(()) => {
                        ui.playlists_changed();
                        if ui.route() == Route::Playlist(id) {
                            ui.load();
                        }
                    }
                    Err(e) => ui.fail(&e),
                },
            );
        });
    }

    fn duplicate_playlist(&self, id: String, name: String) {
        let copy = tf("playlist_duplicate_default_name", &[("name", &name)]);
        self.prompt(
            t("playlist_duplicate_title"),
            copy,
            t("playlist_duplicate_confirm"),
            |_, name| {
                let done = tf("playlist_duplicate_done", &[("name", &name)]);
                spawn(
                    library::duplicate_playlist(&core().state, id, name),
                    move |ui, result| match result {
                        Ok(_) => {
                            ui.toast(&done);
                            ui.playlists_changed();
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            },
        );
    }

    fn delete_playlist(&self, id: String, name: String) {
        self.confirm(
            t("playlist_delete"),
            tf("playlist_delete_confirm", &[("name", &name)]),
            t("playlist_delete"),
            |_| {
                spawn(
                    library::delete_playlist(&core().state, id.clone()),
                    move |ui, result| match result {
                        Ok(()) => {
                            ui.toast(&t("playlist_deleted"));
                            ui.playlists_changed();
                            if ui.route() == Route::Playlist(id) {
                                ui.navigate(Route::Playlists);
                            }
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            },
        );
    }

    fn clean_playlist(&self, id: String) {
        let mut seen = std::collections::HashSet::new();
        let later = self
            .page_tracks
            .borrow()
            .iter()
            .flatten()
            .filter(|track| !seen.insert(track.id.clone()))
            .count();
        if later == 0 {
            return self.toast(&t("playlist_duplicates_none"));
        }
        self.confirm(
            t("playlist_duplicates_title"),
            counted("playlist_duplicates_preview", later, &[]),
            tf(
                "playlist_duplicates_confirm",
                &[("count", &later.to_string())],
            ),
            |_| {
                spawn(
                    library::remove_playlist_duplicates(&core().state, id.clone()),
                    move |ui, result| match result {
                        Ok(cleanup) => {
                            ui.toast(&if cleanup.hidden > 0 {
                                counted("playlist_duplicates_hidden", cleanup.hidden, &[])
                            } else {
                                counted("playlist_duplicates_cleaned", cleanup.removed, &[])
                            });
                            ui.load_playlists();
                            if ui.route() == Route::Playlist(id) {
                                ui.load();
                            }
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            },
        );
    }

    /// The header buttons and card menu of one playlist.
    pub fn playlist_command(&self, what: &str, id: String, name: String) {
        match what {
            "rename" => self.rename_playlist(id, name),
            "duplicate" => self.duplicate_playlist(id, name),
            "delete" => self.delete_playlist(id, name),
            "cleanup" => self.clean_playlist(id),
            _ => {}
        }
    }

    pub fn add_to_playlist(&self, playlist: String, ids: Vec<String>) {
        let name = self
            .playlist_names()
            .into_iter()
            .find(|(id, _)| *id == playlist)
            .map(|(_, name)| name)
            .unwrap_or_default();
        let many = ids.len() > 1;
        spawn(
            library::playlist_add(&core().state, playlist, ids),
            move |ui, result| match result {
                Ok(Some(0)) => {
                    let key = if many {
                        "playlist_already_has_many"
                    } else {
                        "playlist_already_has_one"
                    };
                    ui.toast(&tf(key, &[("name", &name)]));
                }
                Ok(_) => {
                    ui.toast(&format!("✓ {name}"));
                    ui.load_playlists();
                }
                Err(e) => ui.fail(&e),
            },
        );
    }

    /// "Add to playlist ›": the playlists, and a new one.
    pub fn pick_playlist(&self, ids: Vec<String>) {
        let mut entries = vec![item("new", "playlist_new")];
        for (i, (id, name)) in self.playlist_names().into_iter().enumerate() {
            let line = entry(id, name);
            entries.push(if i == 0 { separated(line) } else { line });
        }
        let (x, y) = self.menu_point();
        self.popup(x, y, entries, move |ui, choice| match choice {
            "new" => ui.new_playlist(ids.clone()),
            playlist => ui.add_to_playlist(playlist.to_string(), ids.clone()),
        });
    }

    fn transfer(&self, source: String, entry_ids: Vec<String>, move_entries: bool) {
        let mut targets = self.playlist_names();
        targets.retain(|(id, _)| *id != source);
        if targets.is_empty() {
            return self.toast(&t("playlist_transfer_no_targets"));
        }
        let entries = targets
            .iter()
            .map(|(id, name)| entry(id.clone(), name.clone()))
            .collect();
        let (x, y) = self.menu_point();
        self.popup(x, y, entries, move |_, target| {
            let name = targets
                .iter()
                .find(|(id, _)| id == target)
                .map(|(_, name)| name.clone())
                .unwrap_or_default();
            let count = entry_ids.len();
            let source = source.clone();
            spawn(
                library::transfer_playlist_entries(
                    &core().state,
                    source.clone(),
                    target.to_string(),
                    entry_ids.clone(),
                    move_entries,
                ),
                move |ui, result| match result {
                    Ok(done) => {
                        if let Some(error) = done.remove_error {
                            let message = format!("{error:?}");
                            ui.toast(&tf(
                                "playlist_transfer_move_partial",
                                &[("name", &name), ("message", &message)],
                            ));
                        } else {
                            let base = if move_entries {
                                "playlist_transfer_done_move"
                            } else {
                                "playlist_transfer_done_copy"
                            };
                            ui.toast(&counted(base, count, &[("name", &name)]));
                        }
                        ui.load_playlists();
                        if move_entries && ui.route() == Route::Playlist(source) {
                            ui.load();
                        }
                    }
                    Err(e) => ui.fail(&e),
                },
            );
        });
    }

    /// Take rows out of the open playlist, in place.
    fn remove_from_playlist(&self, playlist: String, rows: Vec<usize>) {
        let entries = self.entries.borrow().clone();
        let ids: Vec<String> = rows
            .iter()
            .filter_map(|&r| entries.get(r).cloned())
            .collect();
        // Every row that goes: the server removes all copies of a shared id.
        let gone: Vec<usize> = (0..entries.len())
            .filter(|&i| ids.contains(&entries[i]))
            .collect();
        let rows_gone = gone.len();
        let remove = move |ui: &Ui| {
            ui.clear_selection();
            for &row in gone.iter().rev() {
                ui.tracks.remove(row);
                ui.entries.borrow_mut().remove(row);
                if let Some(list) = ui.page_tracks.borrow_mut().first_mut() {
                    list.remove(row);
                }
            }
            let playlist = playlist.clone();
            spawn(
                library::playlist_remove(&core().state, playlist.clone(), ids.clone()),
                move |ui, result| {
                    ui.load_playlists();
                    if let Err(e) = result {
                        ui.fail(&e);
                        if ui.route() == Route::Playlist(playlist) {
                            ui.load();
                        }
                    }
                },
            );
        };
        // More rows go than were picked: copies share their entry id.
        if rows_gone > rows.len() {
            self.confirm_copies(rows_gone, move |ui| remove(ui));
        } else {
            remove(self);
        }
    }

    fn confirm_copies(&self, count: usize, done: impl FnOnce(&Ui) + 'static) {
        let count = count.to_string();
        self.confirm(
            t("playlist_remove_track"),
            tf("playlist_remove_repeated", &[("count", &count)]),
            tf("playlist_remove_repeated_confirm", &[("count", &count)]),
            done,
        );
    }

    fn move_in_playlist(&self, playlist: String, from: usize, to: usize) {
        let Some(entry_id) = self.entries.borrow().get(from).cloned() else {
            return;
        };
        self.clear_selection();
        let Some(row) = self.tracks.row_data(from) else {
            return;
        };
        self.tracks.remove(from);
        self.tracks.insert(to, row);
        {
            let mut entries = self.entries.borrow_mut();
            let id = entries.remove(from);
            entries.insert(to, id);
            if let Some(list) = self.page_tracks.borrow_mut().first_mut() {
                let track = list.remove(from);
                list.insert(to, track);
            }
        }
        spawn(
            library::playlist_move(&core().state, playlist.clone(), entry_id, to),
            move |ui, result| {
                if let Err(e) = result {
                    ui.fail(&e);
                    if ui.route() == Route::Playlist(playlist) {
                        ui.load();
                    }
                }
            },
        );
    }

    /// The menu of a track row, or of the selection it belongs to.
    pub fn track_menu(&self, section: usize, row: usize, x: f32, y: f32) {
        let targets = self.targets(section, row);
        let tracks = self.tracks_at(&targets);
        let Some(first) = tracks.first().cloned() else {
            return;
        };
        let entries = self.track_entries(&targets, &tracks);
        self.popup(x, y, entries, move |ui, choice| {
            ui.track_chosen(choice, &targets, &tracks, &first);
        });
    }

    fn track_entries(&self, targets: &[(usize, usize)], tracks: &[TrackDto]) -> Vec<MenuEntry> {
        let single = tracks.len() == 1;
        let mut list = vec![
            item("play-next", "album_play_next"),
            item("play-last", "album_add_to_queue"),
        ];
        if single {
            list.push(item("mix", "ctx_instant_mix"));
            list.push(item("info", "ctx_info"));
            list.push(item("sonic-radio", "ctx_sonic_radio"));
            match self.path_from.borrow().as_ref() {
                Some((_, name)) => {
                    let label = tf("ctx_sonic_path_to", &[("name", name)]);
                    list.push(entry("sonic-to", label));
                    list.push(item("sonic-cancel", "ctx_sonic_path_cancel"));
                }
                None => list.push(item("sonic-from", "ctx_sonic_path_from")),
            }
            let key = if tracks[0].is_favorite {
                "favorite_remove"
            } else {
                "favorite_add"
            };
            list.push(item("favorite", key));
        }
        list.push(separated(entry(
            "add",
            format!("{} ›", t("add_to_playlist")),
        )));
        if matches!(self.route(), Route::Playlist(_)) {
            list.push(entry("move", format!("{} ›", t("playlist_transfer_move"))));
            list.push(entry("copy", format!("{} ›", t("playlist_transfer_copy"))));
            list.push(item("remove", "playlist_remove_track"));
        }
        if single {
            if tracks[0].album_id.is_some() {
                list.push(separated(item("album", "ctx_go_to_album")));
            }
            if !tracks[0].artists.is_empty() {
                list.push(item("artist", "ctx_go_to_artist"));
            }
        }
        list.push(separated(item("download", "ctx_download")));
        if care::can_edit() {
            if single {
                list.push(item("edit-tags", "ctx_edit"));
            } else {
                let count = tracks.len().to_string();
                let label = tf("edit_bulk_menu", &[("count", &count)]);
                list.push(entry("edit-tags", label));
            }
        }
        if care::can_delete() {
            list.push(item("delete-files", "delete_from_server"));
        }
        if self.route() == Route::History {
            list.push(separated(item("forget", "history_forget")));
        }
        if targets.len() == 1 && self.selection.borrow().is_empty() {
            list.push(separated(item("select", "ctx_select")));
        }
        list
    }

    fn track_chosen(
        &self,
        choice: &str,
        targets: &[(usize, usize)],
        tracks: &[TrackDto],
        first: &TrackDto,
    ) {
        let state = &core().state;
        let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let entry_ids = || -> Vec<String> {
            let entries = self.entries.borrow();
            targets
                .iter()
                .filter_map(|t| entries.get(t.1).cloned())
                .collect()
        };
        match choice {
            "play-next" => run(commands::enqueue_tracks(state, ids, true)),
            "play-last" => run(commands::enqueue_tracks(state, ids, false)),
            "mix" => run(commands::play_instant_mix(state, first.id.clone())),
            "favorite" => self.toggle_favorite(first.id.clone(), !first.is_favorite),
            "add" => self.pick_playlist(ids),
            "move" | "copy" => {
                if let Route::Playlist(id) = self.route() {
                    let ids = entry_ids();
                    let entries = self.entries.borrow().clone();
                    let taken = entries.iter().filter(|e| ids.contains(e)).count();
                    if choice == "move" && taken > ids.len() {
                        let point = self.menu_point();
                        self.confirm_copies(taken, move |ui| {
                            *ui.menu_at.borrow_mut() = point;
                            ui.transfer(id, ids, true);
                        });
                    } else {
                        self.transfer(id, ids, choice == "move");
                    }
                }
            }
            "remove" => {
                if let Route::Playlist(id) = self.route() {
                    self.remove_from_playlist(id, targets.iter().map(|t| t.1).collect());
                }
            }
            "download" => self.download_tracks(tracks),
            "edit-tags" if tracks.len() == 1 => self.edit_metadata(first.id.clone()),
            "edit-tags" => self.edit_many(ids),
            "delete-files" => self.delete_tracks(tracks),
            "forget" => self.forget_plays(targets),
            "sonic-radio" => self.sonic_radio(first.id.clone()),
            "sonic-from" => self.sonic_path_from(first.id.clone(), first.name.clone()),
            "sonic-to" => self.sonic_path_to(first.id.clone()),
            "sonic-cancel" => *self.path_from.borrow_mut() = None,
            "info" => self.show_track_info(
                first.id.clone(),
                first.name.clone(),
                first.play_count.max(0) as u32,
            ),
            "album" => {
                if let Some(album) = first.album_id.clone() {
                    self.navigate(Route::Album(album));
                }
            }
            "artist" => {
                if let Some(artist) = first.artists.first() {
                    self.navigate(Route::Artist(artist.id.clone()));
                }
            }
            "select" => {
                if let Some(&(section, row)) = targets.first() {
                    self.select(section, row, false);
                }
            }
            _ => {}
        }
    }

    /// The bar under a list with rows picked.
    pub fn selection_command(&self, what: &str, x: f32, y: f32) {
        let Some(&(section, row)) = self.selection.borrow().iter().next() else {
            return;
        };
        match what {
            "clear" => self.clear_selection(),
            "menu" => self.track_menu(section, row, x, y),
            "play-next" | "play-last" => {
                let targets = self.targets(section, row);
                let ids = self.tracks_at(&targets).into_iter().map(|t| t.id).collect();
                run(commands::enqueue_tracks(
                    &core().state,
                    ids,
                    what == "play-next",
                ));
            }
            _ => {}
        }
    }

    pub fn card_menu(&self, kind: &str, id: String, x: f32, y: f32) {
        let name = self
            .cards
            .iter()
            .chain(self.playlists.iter())
            .chain(
                self.sections
                    .iter()
                    .flat_map(|s| s.cards.iter().collect::<Vec<_>>()),
            )
            .find(|card| card.id == id.as_str())
            .map(|card| card.title.to_string())
            .unwrap_or_default();
        let mut list = Vec::new();
        match kind {
            "album" => {
                list.push(item("play", "album_play"));
                list.push(item("play-next", "album_play_next"));
                list.push(item("play-last", "album_add_to_queue"));
                list.push(item("mix", "ctx_instant_mix"));
                list.push(separated(entry(
                    "add",
                    format!("{} ›", t("add_to_playlist")),
                )));
                list.push(item("download", "ctx_download"));
                if care::can_delete() {
                    list.push(item("delete-files", "delete_album"));
                }
            }
            "artist" => list.push(item("mix", "ctx_instant_mix")),
            "playlist" => {
                list.push(item("play", "album_play"));
                list.push(separated(item("rename", "playlist_rename")));
                list.push(item("duplicate", "playlist_duplicate_button"));
                list.push(item("delete", "playlist_delete"));
            }
            "collection" => list.push(item("play", "album_play")),
            "smart" => {
                list.push(item("play", "album_play"));
                list.push(item("shuffle", "discover_shuffle"));
                list.push(separated(item("edit", "smart_filters_title")));
                list.push(item("delete", "smart_delete"));
            }
            "genre" => list.push(item("mix", "ctx_instant_mix")),
            _ => {}
        }
        let kind = kind.to_string();
        self.popup(x, y, list, move |ui, choice| {
            let state = &core().state;
            let id = id.clone();
            if kind == "smart" {
                return ui.smart_command(choice, id);
            }
            match (kind.as_str(), choice) {
                ("album", "play") => run(commands::play_album(state, id, 0)),
                ("playlist", "play") => run(library::play_playlist(state, id, 0)),
                ("collection", "play") => run(library::play_collection(state, id, false)),
                ("album", "play-next") => run(commands::enqueue_album(state, id, true)),
                ("album", "play-last") => run(commands::enqueue_album(state, id, false)),
                (_, "mix") => run(commands::play_instant_mix(state, id)),
                ("album", "add") => {
                    spawn(commands::get_album(state, id), |ui, result| match result {
                        Ok(album) => {
                            ui.pick_playlist(album.tracks.into_iter().map(|t| t.id).collect())
                        }
                        Err(e) => ui.fail(&e),
                    })
                }
                ("album", "download") => ui.download_album(id),
                ("album", "delete-files") => {
                    let name = name.clone();
                    let album = id.clone();
                    let generation = ui.generation.get();
                    spawn(commands::get_album(state, id), move |ui, result| {
                        if ui.generation.get() != generation || ui.window().get_dialog().open {
                            return;
                        }
                        match result {
                            Ok(detail) => ui.delete_album(album, name, detail.tracks.len()),
                            Err(e) => ui.fail(&e),
                        }
                    })
                }
                ("playlist", other) => ui.playlist_command(other, id, name.clone()),
                _ => {}
            }
        });
    }

    /// Rows are being carried: show what, and where they would land.
    pub fn drag(&self, section: usize, row: usize, x: f32, y: f32) {
        let window = self.window();
        let mut drag = self.drag.borrow_mut();
        let drag = drag.get_or_insert_with(|| Drag {
            rows: self.targets(section, row),
            from: row,
            start_y: y,
            over_playlist: None,
            move_to: None,
        });
        drag.over_playlist = None;
        drag.move_to = None;
        let top = window.get_playlists_top();
        if x < window.get_playlists_width() && y >= top && y < top + window.get_playlists_height() {
            let at = ((y - top - window.get_playlists_scroll()) / SIDEBAR_ROW) as usize;
            drag.over_playlist = (at < self.playlists.row_count()).then_some(at);
        } else if drag.rows.len() == 1
            && matches!(self.route(), Route::Playlist(_))
            && !shares_entries(&self.entries.borrow())
        {
            let moved = ((y - drag.start_y) / self.look.borrow().row_height()).round() as i64;
            let last = self.tracks.row_count() as i64 - 1;
            let to = (drag.from as i64 + moved).clamp(0, last.max(0)) as usize;
            drag.move_to = (to != drag.from).then_some(to);
        }
        let label = match drag.move_to {
            Some(to) => tf("drag_move_to", &[("position", &(to + 1).to_string())]),
            None if drag.rows.len() > 1 => tf(
                "playlist_transfer_selected",
                &[("count", &drag.rows.len().to_string())],
            ),
            None => self
                .track_at(section, row)
                .map(|t| t.name)
                .unwrap_or_default(),
        };
        window.set_drag_label(label.into());
        window.set_drag_x(x);
        window.set_drag_y(y);
        window.set_drop_playlist(drag.over_playlist.map_or(-1, |i| i as i32));
    }

    /// The button came up; `x` is negative when the drag was called off.
    pub fn drop_drag(&self, x: f32) {
        let Some(drag) = self.drag.borrow_mut().take() else {
            return;
        };
        let window = self.window();
        window.set_drag_label("".into());
        window.set_drop_playlist(-1);
        if x < 0.0 {
            return;
        }
        if let Some(card) = drag.over_playlist.and_then(|i| self.playlists.row_data(i)) {
            let ids = self
                .tracks_at(&drag.rows)
                .into_iter()
                .map(|t| t.id)
                .collect();
            self.add_to_playlist(card.id.to_string(), ids);
        } else if let (Some(to), Route::Playlist(id)) = (drag.move_to, self.route()) {
            self.move_in_playlist(id, drag.from, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shares_entries;

    #[test]
    fn a_repeated_entry_id_is_noticed() {
        let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!shares_entries(&ids(&["a", "b"])));
        assert!(shares_entries(&ids(&["a", "b", "a"])));
    }
}
