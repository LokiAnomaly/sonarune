//! The window's callbacks.

use std::time::Duration;

use slint::{ComponentHandle, TimerMode};
use sonarune_core::commands::{self, ConnectResult, SessionEndReason, SessionEnded, SessionInfo};
use sonarune_core::commands_discover as discover;
use sonarune_core::commands_library as library;
use sonarune_core::error::{AppError, AppResult};
use sonarune_core::player::{PlayerState, RepeatMode, ShuffleMode, StopAfter};

use crate::backend::core;
use crate::convert;
use crate::history;
use crate::i18n::{self, t, tf};
use crate::pages::Route;
use crate::player::{play_next_slot, play_order, stop_mark};
use crate::ui::{run, spawn, ui, Ui};
use crate::{Actions, ConnectState, MainWindow, Track};

pub fn wire(window: &MainWindow) {
    let actions = window.global::<Actions>();
    actions.on_navigate(|kind, id| {
        if let Some(route) = Route::from_link(&kind, &id) {
            let ui = ui();
            if !route.is_top() {
                ui.remember_search();
            }
            ui.navigate(route);
        }
    });
    actions.on_search_submit(|term| history::remember(&term));
    actions.on_back(|| ui().back());
    actions
        .on_key(|text, ctrl, alt, shift, repeat| ui().key_pressed(&text, ctrl, alt, shift, repeat));
    actions.on_appearance_changed(|| crate::ui::on_ui(Ui::apply_look));
    actions.on_palette_text(|text| ui().palette_text(&text));
    actions.on_palette_move(|step| ui().palette_move(step));
    actions.on_palette_close(|| crate::ui::on_ui(Ui::close_palette));
    // Not from inside the row that was clicked.
    actions.on_palette_run(|index| {
        crate::ui::on_ui(move |ui| ui.palette_run(index.max(0) as usize));
    });
    actions.on_search(|term| {
        let ui = ui();
        let term = term.to_string();
        ui.search_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(250),
            move || {
                crate::ui::ui().search(term.clone());
            },
        );
    });
    actions.on_load_more(|| {
        // Raised from inside a layout pass; the models change on the next turn.
        crate::ui::on_ui(Ui::load_more);
    });
    actions.on_card_play(|kind, id| card_play(&kind, id.to_string()));
    actions.on_header_action(|id| ui().header_action(&id));
    actions.on_track_activate(|section, row| {
        ui().activate(section.max(0) as usize, row.max(0) as usize)
    });
    actions.on_track_action(|action, track| ui().track_action(&action, track));
    actions.on_player(|what| ui().transport(&what));
    actions.on_seek(|position| {
        ui().check(commands::player_seek(
            &core().state,
            position.max(0.0) as u64,
        ));
    });
    actions.on_lyric_seek(|position| {
        ui().check(commands::player_seek(&core().state, position.max(0) as u64));
    });
    actions.on_volume(|volume| {
        ui().check(commands::player_set_volume(&core().state, volume));
    });
    actions.on_queue_jump(|index| {
        ui().check(commands::queue_jump(&core().state, index.max(0) as usize));
    });
    actions.on_queue_remove(|index| {
        let ui = ui();
        let entry = ui.queue.borrow().as_ref().and_then(|queue| {
            let track = queue.tracks.get(index.max(0) as usize)?;
            Some((track.item_id.clone(), track.entry_id.clone()))
        });
        if let Some((item, entry)) = entry {
            let entry = (!entry.is_empty()).then_some(entry);
            ui.check(commands::queue_remove(
                &core().state,
                index.max(0) as usize,
                item,
                entry,
            ));
        }
    });
    actions.on_track_menu(|section, row, x, y| {
        ui().track_menu(section.max(0) as usize, row.max(0) as usize, x, y);
    });
    actions.on_track_select(|section, row, range| {
        ui().select(section.max(0) as usize, row.max(0) as usize, range);
    });
    actions.on_track_drag(|section, row, x, y| {
        ui().drag(section.max(0) as usize, row.max(0) as usize, x, y);
    });
    actions.on_track_drop(|_, _, x, _| ui().drop_drag(x));
    actions.on_card_menu(|kind, id, x, y| ui().card_menu(&kind, id.into(), x, y));
    actions.on_selection(|what, x, y| ui().selection_command(&what, x, y));
    actions.on_speed_menu(|x, y| ui().speed_menu(x, y));
    actions.on_sleep_menu(|x, y| ui().sleep_menu(x, y));
    actions.on_track_info(|| ui().current_track_info());
    actions.on_lyrics_offset(|step| ui().change_lyrics_offset(step));
    actions.on_now_view(|open| ui().now_view(open));
    actions.on_sync_now(|| ui().sync_now());
    actions.on_sync_opened(|| ui().check_server());
    actions.on_fill_screen(|on| ui().fill_screen(on));
    actions.on_menu_chosen(|id| {
        // The menu goes away; not from inside one of its own rows.
        let id = id.to_string();
        crate::ui::on_ui(move |ui| ui.menu_chosen(&id));
    });
    actions.on_dialog_text(|row, text| {
        ui().dialog_change(row.max(0) as usize, |r| r.value = text);
    });
    actions.on_dialog_toggle(|row| {
        ui().dialog_change(row.max(0) as usize, |r| r.on = !r.on);
    });
    actions.on_dialog_choice(|row, index| {
        ui().dialog_change(row.max(0) as usize, |r| r.index = index);
    });
    actions.on_dialog_done(|accepted| {
        crate::ui::on_ui(move |ui| ui.dialog_done(accepted));
    });
    actions.on_queue_move(|from, to| {
        ui().check(commands::queue_move(
            &core().state,
            from.max(0) as usize,
            to.max(0) as usize,
        ));
    });
    actions.on_queue_clear(|| ui().check(commands::queue_clear(&core().state)));
    actions.on_queue_action(|what, position| ui().queue_action(&what, position.max(0) as usize));
    actions.on_queue_save(|name| ui().save_queue(name.trim()));
    actions.on_setting(|key, value| {
        // A row replaces itself; not from inside its own callback.
        let key = key.to_string();
        crate::ui::on_ui(move |ui| ui.change_setting(&key, value));
    });
    actions.on_connect(|server, user, password, trust| {
        ui().connect(server.into(), user.into(), password.into(), trust, None);
    });
    actions.on_trust_certificate(|| {
        let pending = PENDING.with_borrow(Clone::clone);
        if let Some((server, user, password, trust)) = pending {
            let ui = ui();
            let fingerprint = ui.window().get_connect_state().fingerprint.to_string();
            ui.connect(server, user, password, trust, Some(fingerprint));
        }
    });
    actions.on_quick_connect(|server, trust| ui().quick_connect(server.into(), trust));
    actions.on_cancel_quick_connect(|| {
        let ui = ui();
        ui.quick_connect.stop();
        ui.connect_state(|state| state.quick_code = "".into());
    });
    window.on_lyrics_shown(|| {
        crate::ui::on_ui(|ui| {
            ui.lyrics_for.borrow_mut().clear();
            ui.follow_lyrics();
        });
    });
}

thread_local! {
    /// The sign-in waiting for its certificate to be confirmed.
    static PENDING: std::cell::RefCell<Option<(String, String, String, bool)>> =
        const { std::cell::RefCell::new(None) };
}

fn card_play(kind: &str, id: String) {
    let state = &core().state;
    match kind {
        "album" => run(commands::play_album(state, id, 0)),
        "playlist" => run(library::play_playlist(state, id, 0)),
        "collection" => run(library::play_collection(state, id, false)),
        _ => {}
    }
}

impl Ui {
    fn remember_search(&self) {
        if let Route::Search(term) = self.route() {
            history::remember(&term);
        }
    }

    pub fn queue_action(&self, what: &str, position: usize) {
        let state = &core().state;
        let result = match what {
            "undo" => commands::queue_undo(state),
            "remove-played" => commands::queue_remove_played(state),
            "remove-duplicates" => commands::queue_remove_duplicates(state),
            _ => {
                let queue = self.queue.borrow();
                let Some(queue) = queue.as_ref() else { return };
                let order = play_order(queue);
                let Some(&index) = order.get(position) else {
                    return;
                };
                let track = &queue.tracks[index];
                if what == "play-next" {
                    let Some(current) = order.iter().position(|&i| i == queue.index) else {
                        return;
                    };
                    commands::queue_move(state, position, play_next_slot(position, current))
                } else {
                    let (mode, mark) = match what {
                        "stop-track" => (StopAfter::Track, 1),
                        "stop-album" => (StopAfter::Album, 2),
                        _ => return,
                    };
                    // Choosing the armed one again takes it back off.
                    let armed = stop_mark(&self.player.borrow(), track) == mark;
                    commands::player_set_stop_after(
                        state,
                        if armed { StopAfter::Off } else { mode },
                        Some(track.item_id.clone()),
                        Some(track.entry_id.clone()),
                    )
                }
            }
        };
        self.check(result);
    }

    /// Save the queue, in the order it plays, as a new playlist.
    pub fn save_queue(&self, name: &str) {
        let ids: Vec<String> = match self.queue.borrow().as_ref() {
            Some(queue) => play_order(queue)
                .into_iter()
                .map(|i| queue.tracks[i].item_id.clone())
                .collect(),
            None => return,
        };
        if name.is_empty() || ids.is_empty() {
            return;
        }
        spawn(
            library::create_playlist(&core().state, name.to_string(), ids),
            |ui, result| match result {
                Ok(_) => {
                    ui.toast(&t("playlist_created"));
                    ui.load_playlists();
                    if ui.window().get_nav() == "playlists" {
                        ui.load();
                    }
                }
                Err(e) => ui.fail(&e),
            },
        );
    }

    pub fn label_tray(&self) {
        if let Some(tray) = self.tray.upgrade() {
            crate::desktop::label_tray(&tray);
        }
        crate::taskbar::relabel();
    }

    // ----- start and session -----

    pub fn started(&self, database_reset: Option<String>) {
        let stored = core().state.store.get(crate::settings::LANGUAGE_KEY);
        let german = stored.map_or_else(i18n::system_is_german, |v| v == "de");
        i18n::set_german(&self.window(), german);
        self.label_tray();
        self.load_look();
        self.load_shortcuts();
        if let Some(path) = database_reset {
            self.connect_state(|state| {
                state.notice = tf("setup_database_reset", &[("path", &path)]).into();
            });
        }
    }

    pub fn restored(&self, restored: AppResult<Option<SessionInfo>>) {
        match restored {
            Ok(Some(_)) => self.signed_in(),
            Ok(None) => self.signed_out(),
            Err(e) => {
                self.signed_out();
                self.connect_state(|state| state.error = crate::errors::text(&e).into());
            }
        }
    }

    fn signed_in(&self) {
        let window = self.window();
        window.set_screen("app".into());
        window.set_connect_state(ConnectState::default());
        PENDING.set(None);
        self.history.replace(vec![Route::Home]);
        self.load();
        self.load_playlists();
        let state = &core().state;
        spawn(commands::get_player_state(state), |ui, result| {
            if let Ok(player) = result {
                ui.player_state(player);
            }
        });
        spawn(commands::get_queue(state), |ui, result| {
            if let Ok(queue) = result {
                ui.queue_changed(queue);
            }
        });
    }

    /// The sign-in screen, filled in with what is known.
    fn signed_out(&self) {
        let store = &core().state.store;
        let window = self.window();
        window.set_screen("connect".into());
        window.set_sync_open(false);
        window.set_queue_open(false);
        window.set_lyrics_open(false);
        let server = store.get(sonarune_core::store::keys::SERVER_URL);
        let user = store.get(sonarune_core::store::keys::USERNAME);
        self.connect_state(|state| {
            state.server = server.unwrap_or_default().into();
            state.username = user.unwrap_or_default().into();
            state.busy = false;
        });
    }

    fn connect_state(&self, change: impl FnOnce(&mut ConnectState)) {
        let window = self.window();
        let mut state = window.get_connect_state();
        change(&mut state);
        window.set_connect_state(state);
    }

    fn connect(
        &self,
        server: String,
        user: String,
        password: String,
        trust: bool,
        fingerprint: Option<String>,
    ) {
        PENDING.set(Some((
            server.clone(),
            user.clone(),
            password.clone(),
            trust,
        )));
        self.connect_state(|state| {
            state.server = server.as_str().into();
            state.username = user.as_str().into();
            state.busy = true;
            state.error = "".into();
            state.fingerprint = "".into();
        });
        let work = commands::connect(
            &core().state,
            &core().downloads,
            server,
            user,
            password,
            trust,
            fingerprint,
        );
        spawn(work, |ui, result| match result {
            Ok(ConnectResult::Connected { .. }) => ui.signed_in(),
            Ok(ConnectResult::CertUntrusted { fingerprint }) => ui.connect_state(|state| {
                state.busy = false;
                state.fingerprint = fingerprint.into();
            }),
            Err(e) => ui.connect_state(|state| {
                state.busy = false;
                state.error = crate::errors::text(&e).into();
            }),
        });
    }

    fn quick_connect(&self, server: String, trust: bool) {
        let work = commands::quick_connect_start(&core().state, server.clone(), trust);
        spawn(work, move |ui, result| {
            let session = match result {
                Ok(session) => session,
                Err(e) => {
                    return ui.connect_state(|state| state.error = crate::errors::text(&e).into())
                }
            };
            ui.connect_state(|state| {
                state.quick_code = session.code.as_str().into();
                state.error = "".into();
            });
            let secret = session.secret;
            ui.quick_connect
                .start(TimerMode::Repeated, Duration::from_secs(3), move || {
                    let work = commands::quick_connect_poll(
                        &core().state,
                        &core().downloads,
                        server.clone(),
                        trust,
                        secret.clone(),
                    );
                    spawn(work, |ui, result| {
                        if !ui.quick_connect.running() {
                            return;
                        }
                        match result {
                            Ok(Some(_)) => {
                                ui.quick_connect.stop();
                                ui.signed_in();
                            }
                            Ok(None) => {}
                            Err(e) => {
                                ui.quick_connect.stop();
                                ui.connect_state(|state| {
                                    state.quick_code = "".into();
                                    state.error = crate::errors::text(&e).into();
                                });
                            }
                        }
                    });
                });
        });
    }

    pub fn sign_out(&self) {
        let work = commands::disconnect(&core().state, &core().downloads);
        spawn(work, |ui, result| {
            ui.check(result);
            crate::covers::clear();
            ui.window().set_now(Default::default());
            if let Some(mini) = ui.mini.borrow().as_ref() {
                mini.set_now(Default::default());
            }
            ui.queue_rows.set_vec(Vec::new());
            ui.queue.replace(None);
            ui.signed_out();
        });
    }

    pub fn session_ended(&self, ended: SessionEnded) {
        self.signed_out();
        self.connect_state(|state| {
            state.server = ended.server_url.as_str().into();
            state.username = ended.username.as_str().into();
            state.notice = match ended.reason {
                SessionEndReason::Rejected => t("setup_session_rejected"),
                SessionEndReason::Moved => {
                    tf("setup_session_moved", &[("server", &ended.server_url)])
                }
            }
            .into();
        });
    }

    pub fn library_changed(&self) {
        if self.window().get_screen() == "app" && self.route() == Route::Home {
            self.load();
        }
    }

    pub fn player_error(&self, event: &serde_json::Value) {
        tracing::warn!("player: {event}");
        self.toast(&crate::errors::player(event));
    }

    // ----- playing -----

    fn activate(&self, section: usize, row: usize) {
        self.remember_search();
        let state = &core().state;
        let route = self.route();
        let track = self
            .page_tracks
            .borrow()
            .get(section)
            .and_then(|list| list.get(row))
            .map(|t| (t.id.clone(), t.album_id.clone()));
        match route {
            // Discover's only track list is the mix seeds.
            Route::Discover => {
                if let Some((id, _)) = track {
                    run(commands::play_instant_mix(state, id));
                }
            }
            Route::Album(id) => run(commands::play_album(state, id, row)),
            Route::Playlist(id) => run(library::play_playlist(state, id, row)),
            _ => {
                if let Some((id, album)) = track {
                    run(commands::play_track_in_album(state, id, album));
                }
            }
        }
    }

    fn header_action(&self, action: &str) {
        let state = &core().state;
        let ids: Vec<String> = self
            .page_tracks
            .borrow()
            .iter()
            .flatten()
            .map(|t| t.id.clone())
            .collect();
        match (self.route(), action) {
            (_, "retry") => self.load(),
            (Route::History, "year") => self.navigate(Route::Year(0)),
            (Route::History, "clear-history") => self.clear_history(),
            (Route::History, "more") => self.history_more(),
            (Route::Year(_), year) => {
                if let Some(Ok(year)) = year.strip_prefix("year:").map(str::parse) {
                    if let Some(route) = self.history.borrow_mut().last_mut() {
                        *route = Route::Year(year);
                    }
                    self.load();
                }
            }
            (Route::Downloads, "open-folder") => {
                run(commands::open_downloads_folder(&core().downloads))
            }
            (Route::Downloads, "retry-all") => {
                spawn(
                    commands::retry_failed_downloads(&core().downloads),
                    |ui, result| {
                        if let Err(e) = result {
                            ui.fail(&e);
                        }
                    },
                );
            }
            (Route::Downloads, "cancel-all") => {
                run(commands::cancel_all_downloads(&core().downloads))
            }
            (Route::Downloads, "clear-finished") => {
                run(commands::clear_finished_downloads(&core().downloads))
            }
            (Route::Album(id), "download") => self.download_album(id),
            (Route::Album(id), "delete-album") => {
                let name = self.window().get_page().title.to_string();
                let tracks = self.page_tracks.borrow().iter().map(Vec::len).sum();
                self.delete_album(id, name, tracks);
            }
            (Route::Playlist(_), "download") => {
                let tracks = self.page_tracks.borrow().concat();
                self.download_tracks(&tracks);
            }
            (Route::Search(_), "clear-searches") => {
                history::forget();
                self.load();
            }
            (Route::Search(_), recent) => {
                if let Some(term) = recent.strip_prefix("recent:") {
                    history::remember(term);
                    self.window().set_search_text(term.into());
                    self.search(term.to_string());
                }
            }
            (Route::Discover, "long-not-heard") => self.navigate(Route::LongNotHeard),
            (Route::SmartViews, "new-view") => self.edit_smart_view(None),
            (Route::SmartView(id), _) => self.smart_command(action, id),
            (Route::Genre(id, _), "play" | "shuffle") => {
                let shuffle = action == "shuffle";
                run(discover::play_discover_genre(state, id, shuffle));
            }
            (Route::Decade(year), "play" | "shuffle") => {
                let shuffle = action == "shuffle";
                run(discover::play_discover_decade(state, year, shuffle));
            }
            (Route::Playlists, "new") => self.new_playlist(Vec::new()),
            (Route::Playlist(id), "rename" | "duplicate" | "cleanup" | "delete") => {
                let name = self.window().get_page().title.to_string();
                self.playlist_command(action, id, name);
            }
            (Route::Album(id), "play") => run(commands::play_album(state, id, 0)),
            (Route::Album(id), "play-next") => run(commands::enqueue_album(state, id, true)),
            (Route::Album(id), "play-last") => run(commands::enqueue_album(state, id, false)),
            (Route::Playlist(id), "play") => run(library::play_playlist(state, id, 0)),
            (Route::Playlist(_), "play-next") => run(commands::enqueue_tracks(state, ids, true)),
            (Route::Playlist(_), "play-last") => run(commands::enqueue_tracks(state, ids, false)),
            (Route::Collection(id), "play") => run(library::play_collection(state, id, false)),
            (Route::Collection(id), "shuffle") => run(library::play_collection(state, id, true)),
            (Route::Album(id) | Route::Artist(id), "mix") => {
                run(commands::play_instant_mix(state, id))
            }
            (Route::Album(id) | Route::Artist(id), "favorite" | "unfavorite") => {
                let favorite = action == "favorite";
                spawn(
                    library::set_favorite(state, id, favorite),
                    |ui, result| match result {
                        Ok(()) => ui.load(),
                        Err(e) => ui.fail(&e),
                    },
                );
            }
            _ => {}
        }
    }

    /// The player bar's heart.
    fn track_action(&self, action: &str, track: Track) {
        if action == "favorite" {
            self.toggle_favorite(track.id.to_string(), !track.favorite);
        }
    }

    pub fn toggle_favorite(&self, id: String, favorite: bool) {
        self.mark_favorite(&id, favorite);
        spawn(
            library::set_favorite(&core().state, id.clone(), favorite),
            move |ui, result| {
                if let Err(e) = result {
                    ui.mark_favorite(&id, !favorite);
                    ui.fail(&e);
                }
            },
        );
    }

    pub fn load_playlists(&self) {
        spawn(
            library::get_playlists(&core().state),
            |ui, result: Result<_, AppError>| {
                if let Ok(list) = result {
                    ui.playlists
                        .set_vec(list.iter().map(convert::playlist).collect::<Vec<_>>());
                }
            },
        );
    }

    pub fn transport(&self, what: &str) {
        if what == "mini" {
            return self.open_mini();
        }
        let state = &core().state;
        let (volume, shuffle, repeat) = {
            let player: std::cell::Ref<'_, PlayerState> = self.player.borrow();
            (player.volume, player.shuffle_mode, player.repeat)
        };
        let result = match what {
            "toggle" => commands::player_toggle(state),
            "next" => commands::player_next(state),
            "prev" => commands::player_prev(state),
            "shuffle" => commands::player_set_shuffle_mode(
                state,
                match shuffle {
                    ShuffleMode::Off => ShuffleMode::Tracks,
                    ShuffleMode::Tracks => ShuffleMode::Albums,
                    ShuffleMode::Albums => ShuffleMode::Off,
                },
            ),
            "repeat" => commands::player_set_repeat(
                state,
                match repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                },
            ),
            "mute" => {
                let target = if volume > 0.0 {
                    self.muted_volume.set(volume);
                    0.0
                } else {
                    self.muted_volume.get()
                };
                commands::player_set_volume(state, target)
            }
            _ => Ok(()),
        };
        self.check(result);
    }
}
