//! The command palette: commands and library search in one field.

use std::time::Duration;

use slint::{ModelRc, TimerMode, VecModel};
use sonarune_core::commands;
use sonarune_core::commands::SearchResults;

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::pages::Route;
use crate::ui::{run, spawn, Ui};
use crate::PaletteItem;

/// What an entry does.
#[derive(Clone, Debug)]
pub enum Command {
    Transport(&'static str),
    Queue,
    Lyrics,
    FullScreen,
    Go(&'static str),
    SaveQueue,
    Sleep(Option<u32>, bool),
    JumpToCurrent,
    InstantMix,
    Album(String),
    Artist(String),
    Track(String, Option<String>),
}

fn commands_list() -> Vec<(Command, String)> {
    use Command::*;
    let sleep = |detail: String| format!("{}: {detail}", t("sleep_timer"));
    let minutes = |n: u32| sleep(tf("sleep_minutes", &[("minutes", &n.to_string())]));
    vec![
        (Transport("toggle"), t("cmd_play_pause")),
        (Transport("next"), t("cmd_next")),
        (Transport("prev"), t("cmd_prev")),
        (Queue, t("cmd_toggle_queue")),
        (Lyrics, t("cmd_toggle_lyrics")),
        (FullScreen, t("cmd_open_fullscreen")),
        (Transport("mini"), t("mini_open")),
        (Go("home"), t("cmd_go_home")),
        (Go("albums"), t("cmd_go_albums")),
        (Go("artists"), t("cmd_go_artists")),
        (Go("songs"), t("cmd_go_songs")),
        (Go("playlists"), t("cmd_go_playlists")),
        (Go("search"), t("cmd_go_search")),
        (Go("settings"), t("cmd_go_settings")),
        (SaveQueue, t("queue_save_playlist")),
        (Sleep(None, true), sleep(t("sleep_end_of_track"))),
        (Sleep(Some(15), false), minutes(15)),
        (Sleep(Some(30), false), minutes(30)),
        (Sleep(Some(60), false), minutes(60)),
        (Sleep(None, false), sleep(t("sleep_off"))),
        (JumpToCurrent, t("queue_jump_to_current")),
        (InstantMix, t("cmd_instant_mix_current")),
    ]
}

/// Every word of the query has to appear in the label.
fn matches(label: &str, query: &str) -> bool {
    let label = label.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| label.contains(word))
}

fn found(results: &SearchResults) -> Vec<(Command, String, String)> {
    let albums = results.albums.iter().take(4).map(|a| {
        (
            Command::Album(a.id.clone()),
            a.name.clone(),
            a.artist.clone(),
        )
    });
    let tracks = results.tracks.iter().take(4).map(|track| {
        (
            Command::Track(track.id.clone(), track.album_id.clone()),
            track.name.clone(),
            track.artist.clone(),
        )
    });
    let artists = results.artists.iter().take(3).map(|a| {
        (
            Command::Artist(a.id.clone()),
            a.name.clone(),
            t("artist_eyebrow"),
        )
    });
    albums.chain(tracks).chain(artists).collect()
}

impl Ui {
    pub fn open_palette(&self) {
        let window = self.window();
        if window.get_palette_open() {
            return self.close_palette();
        }
        self.palette_results.borrow_mut().take();
        self.palette_query.borrow_mut().clear();
        self.show_palette();
        window.set_palette_open(true);
    }

    pub fn close_palette(&self) {
        self.palette_timer.stop();
        let window = self.window();
        window.set_palette_open(false);
        window.invoke_grab_keys();
    }

    fn show_palette(&self) {
        let query = self.palette_query.borrow().clone();
        let mut entries: Vec<(Command, String, String)> = commands_list()
            .into_iter()
            .filter(|(_, label)| matches(label, &query))
            .map(|(command, label)| (command, label, String::new()))
            .collect();
        if let Some((for_query, results)) = self.palette_results.borrow().as_ref() {
            if *for_query == query {
                entries.extend(found(results));
            }
        }
        let items: Vec<PaletteItem> = entries
            .iter()
            .map(|(_, label, detail)| PaletteItem {
                label: label.into(),
                detail: detail.into(),
            })
            .collect();
        *self.palette_commands.borrow_mut() = entries.into_iter().map(|e| e.0).collect();
        let window = self.window();
        window.set_palette_items(ModelRc::new(VecModel::from(items)));
        window.set_palette_index(0);
    }

    pub fn palette_text(&self, text: &str) {
        let query = text.trim().to_string();
        *self.palette_query.borrow_mut() = query.clone();
        self.show_palette();
        if query.is_empty() {
            return self.palette_timer.stop();
        }
        self.palette_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(250),
            move || {
                let query = query.clone();
                let work = commands::search(&core().state, query.clone());
                spawn(work, move |ui, result| {
                    if let Ok(results) = result {
                        // Not for a query that was typed over since.
                        if *ui.palette_query.borrow() == query && ui.window().get_palette_open() {
                            *ui.palette_results.borrow_mut() = Some((query, results));
                            ui.show_palette();
                        }
                    }
                });
            },
        );
    }

    pub fn palette_move(&self, step: i32) {
        let window = self.window();
        let count = self.palette_commands.borrow().len() as i32;
        if count > 0 {
            let at = (window.get_palette_index() + step).rem_euclid(count);
            window.set_palette_index(at);
        }
    }

    pub fn palette_run(&self, index: usize) {
        let Some(command) = self.palette_commands.borrow().get(index).cloned() else {
            return;
        };
        self.close_palette();
        let state = &core().state;
        let window = self.window();
        match command {
            Command::Transport(what) => self.transport(what),
            Command::Queue => {
                let open = !window.get_queue_open();
                window.set_queue_open(open);
                if open {
                    window.set_lyrics_open(false);
                }
            }
            Command::Lyrics => {
                let open = !window.get_lyrics_open();
                window.set_lyrics_open(open);
                if open {
                    window.set_queue_open(false);
                    self.lyrics_for.borrow_mut().clear();
                    self.follow_lyrics();
                }
            }
            Command::FullScreen => self.now_view(true),
            Command::Go(kind) => {
                if let Some(route) = Route::from_link(kind, "") {
                    self.now_view(false);
                    self.navigate(route);
                }
            }
            Command::SaveQueue => self.prompt(
                t("queue_save_playlist"),
                String::new(),
                t("settings_save"),
                |ui, name| ui.save_queue(&name),
            ),
            Command::Sleep(minutes, end) => self.set_sleep(minutes, end),
            Command::JumpToCurrent => self.jump_to_current(),
            Command::InstantMix => {
                let now = window.get_now();
                if now.present {
                    run(commands::play_instant_mix(state, now.track.id.to_string()));
                }
            }
            Command::Album(id) => {
                self.now_view(false);
                self.navigate(Route::Album(id));
            }
            Command::Artist(id) => {
                self.now_view(false);
                self.navigate(Route::Artist(id));
            }
            Command::Track(id, album) => run(commands::play_track_in_album(state, id, album)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn every_word_has_to_match() {
        assert!(matches("Go to Albums", "alb go"));
        assert!(!matches("Go to Albums", "alb x"));
        assert!(matches("anything", ""));
    }
}
