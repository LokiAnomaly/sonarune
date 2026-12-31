//! What the UI thread owns, and the way onto it from anywhere else.

use crate::keys::Bindings;
use crate::look::Look;
use crate::palette::Command;
use sonarune_core::commands::SearchResults;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel, Weak};
use sonarune_core::api::types::{LyricsDto, TrackDto};
use sonarune_core::error::{AppError, AppResult};
use sonarune_core::player::{PlayerState, QueueSnapshot};

use crate::overlay::{DialogHandler, MenuHandler};
use crate::pages::Route;
use crate::playlists::Drag;
use crate::{
    Card, Covers, FormRow, LyricLine, MainWindow, MenuEntry, QueueRow, Section, Setting, Track,
    Tray,
};

pub struct Ui {
    pub window: Weak<MainWindow>,
    /// The mini player, once it has been opened.
    pub mini: RefCell<Option<crate::MiniWindow>>,
    pub tray: Weak<Tray>,
    pub cards: Rc<VecModel<Card>>,
    pub tracks: Rc<VecModel<Track>>,
    pub sections: Rc<VecModel<Section>>,
    pub settings: Rc<VecModel<Setting>>,
    pub queue_rows: Rc<VecModel<QueueRow>>,
    pub lyrics: Rc<VecModel<LyricLine>>,
    pub playlists: Rc<VecModel<Card>>,
    pub menu_entries: Rc<VecModel<MenuEntry>>,
    pub dialog_rows: Rc<VecModel<FormRow>>,
    /// The seek bar's bars for the current track.
    pub waveform: Rc<VecModel<f32>>,

    /// The track the waveform belongs to, and the covers behind the backdrops.
    pub wave_for: RefCell<String>,
    pub backdrop_for: RefCell<String>,
    pub page_backdrop_for: RefCell<String>,
    pub sleep_fade: Cell<u32>,
    /// Where a sonic path starts, while its end is being picked.
    pub path_from: RefCell<Option<(String, String)>>,
    /// The lyrics as fetched, so that a changed offset can be applied.
    pub lyrics_data: RefCell<Option<LyricsDto>>,

    pub menu_handler: RefCell<Option<MenuHandler>>,
    pub menu_at: RefCell<(f32, f32)>,
    pub dialog_handler: RefCell<Option<DialogHandler>>,
    pub selection: RefCell<BTreeSet<(usize, usize)>>,
    pub anchor: Cell<Option<(usize, usize)>>,
    pub drag: RefCell<Option<Drag>>,
    /// The entry ids of the open playlist, row by row.
    pub entries: RefCell<Vec<String>>,
    /// The history row behind each track of the history page.
    pub history_ids: RefCell<Vec<Vec<i64>>>,
    /// Metadata is being written.
    pub writing: Cell<bool>,
    pub look: RefCell<Look>,
    /// Hue and saturation of the playing cover.
    pub cover_hue: Cell<Option<(f32, f32)>>,
    pub bindings: RefCell<Bindings>,
    /// The action waiting for its new shortcut.
    pub capturing: Cell<Option<usize>>,
    pub palette_commands: RefCell<Vec<Command>>,
    pub palette_query: RefCell<String>,
    pub palette_results: RefCell<Option<(String, SearchResults)>>,
    pub palette_timer: Timer,

    pub history: RefCell<Vec<Route>>,
    /// Counts page loads; a result for an older one is dropped.
    pub generation: Cell<u64>,
    /// The tracks behind `tracks` (section 0) or each of `sections`.
    pub page_tracks: RefCell<Vec<Vec<TrackDto>>>,
    /// Rows the current grid or list has and the server has in total.
    pub paged: Cell<(u32, u32)>,
    pub paging: Cell<bool>,

    pub player: RefCell<PlayerState>,
    pub queue: RefCell<Option<QueueSnapshot>>,
    pub muted_volume: Cell<f32>,
    pub lyrics_for: RefCell<String>,

    pub search_timer: Timer,
    pub toast_timer: Timer,
    pub quick_connect: Timer,

    pub sync: Cell<crate::sync::Sync>,
    /// Ages the "synced … ago" line.
    pub sync_timer: Timer,
}

thread_local! {
    static UI: RefCell<Option<Rc<Ui>>> = const { RefCell::new(None) };
}

fn model<T: Clone + 'static>() -> Rc<VecModel<T>> {
    Rc::new(VecModel::default())
}

pub fn install(window: &MainWindow, tray: &Tray) {
    let ui = Rc::new(Ui {
        window: window.as_weak(),
        tray: tray.as_weak(),
        cards: model(),
        tracks: model(),
        sections: model(),
        settings: model(),
        queue_rows: model(),
        lyrics: model(),
        playlists: model(),
        menu_entries: model(),
        dialog_rows: model(),
        waveform: model(),
        wave_for: RefCell::default(),
        backdrop_for: RefCell::default(),
        page_backdrop_for: RefCell::default(),
        sleep_fade: Cell::new(30),
        path_from: RefCell::default(),
        lyrics_data: RefCell::default(),
        menu_handler: RefCell::default(),
        menu_at: RefCell::default(),
        dialog_handler: RefCell::default(),
        selection: RefCell::default(),
        anchor: Cell::new(None),
        drag: RefCell::default(),
        entries: RefCell::default(),
        history_ids: RefCell::default(),
        writing: Cell::new(false),
        look: RefCell::default(),
        cover_hue: Cell::new(None),
        bindings: RefCell::new(crate::keys::defaults()),
        capturing: Cell::new(None),
        palette_commands: RefCell::default(),
        palette_query: RefCell::default(),
        palette_results: RefCell::default(),
        palette_timer: Timer::default(),
        history: RefCell::new(vec![Route::Home]),
        generation: Cell::new(0),
        page_tracks: RefCell::default(),
        paged: Cell::new((0, 0)),
        paging: Cell::new(false),
        player: RefCell::default(),
        queue: RefCell::default(),
        muted_volume: Cell::new(1.0),
        lyrics_for: RefCell::default(),
        search_timer: Timer::default(),
        toast_timer: Timer::default(),
        quick_connect: Timer::default(),
        mini: RefCell::default(),
        sync: Cell::default(),
        sync_timer: Timer::default(),
    });
    ui.sync_timer
        .start(TimerMode::Repeated, Duration::from_secs(20), || {
            crate::ui::ui().show_sync()
        });
    window.set_cards(ModelRc::from(ui.cards.clone()));
    window.set_tracks(ModelRc::from(ui.tracks.clone()));
    window.set_sections(ModelRc::from(ui.sections.clone()));
    window.set_settings(ModelRc::from(ui.settings.clone()));
    window.set_queue(ModelRc::from(ui.queue_rows.clone()));
    window.set_lyrics(ModelRc::from(ui.lyrics.clone()));
    window.set_playlists(ModelRc::from(ui.playlists.clone()));
    window.set_menu_entries(ModelRc::from(ui.menu_entries.clone()));
    window.set_dialog_rows(ModelRc::from(ui.dialog_rows.clone()));
    window.set_waveform(ModelRc::from(ui.waveform.clone()));
    window
        .global::<Covers>()
        .on_get(|key, _revision| crate::covers::get(&key));
    UI.set(Some(ui));
}

/// The UI thread's state; only there.
pub fn ui() -> Rc<Ui> {
    UI.with_borrow(|ui| ui.clone().expect("installed before the event loop"))
}

pub fn on_ui(f: impl FnOnce(&Ui) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || f(&ui()));
}

/// Run a command off the UI thread and come back with its result.
pub fn spawn<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
    then: impl FnOnce(&Ui, T) + Send + 'static,
) {
    sonarune_core::rt::spawn(async move {
        let result = work.await;
        on_ui(move |ui| then(ui, result));
    });
}

/// A command with nothing to show but its failure.
pub fn run(work: impl Future<Output = AppResult<()>> + Send + 'static) {
    spawn(work, |ui, result| {
        if let Err(e) = result {
            ui.fail(&e);
        }
    });
}

impl Ui {
    pub fn window(&self) -> MainWindow {
        self.window.unwrap()
    }

    pub fn toast(&self, text: &str) {
        self.window().set_toast(text.into());
        let window = self.window.clone();
        self.toast_timer
            .start(TimerMode::SingleShot, Duration::from_secs(4), move || {
                if let Some(window) = window.upgrade() {
                    window.set_toast("".into());
                }
            });
    }

    pub fn fail(&self, error: &AppError) {
        tracing::warn!("{error}");
        self.toast(&crate::i18n::tf(
            "error_generic",
            &[("message", &crate::errors::text(error))],
        ));
    }

    pub fn check(&self, result: AppResult<()>) {
        if let Err(e) = result {
            self.fail(&e);
        }
    }

    pub fn covers_changed(&self) {
        let window = self.window();
        let covers = window.global::<Covers>();
        covers.set_revision(covers.get_revision().wrapping_add(1));
        if let Some(mini) = self.mini.borrow().as_ref() {
            let covers = mini.global::<Covers>();
            covers.set_revision(covers.get_revision().wrapping_add(1));
        }
    }

    /// Set the heart on every row showing this item.
    pub fn mark_favorite(&self, id: &str, favorite: bool) {
        let mark = |model: &dyn Model<Data = Track>| {
            for row in 0..model.row_count() {
                if let Some(mut track) = model.row_data(row) {
                    if track.id == id {
                        track.favorite = favorite;
                        model.set_row_data(row, track);
                    }
                }
            }
        };
        mark(&*self.tracks);
        for section in self.sections.iter() {
            mark(&section.tracks);
        }
        for list in self.page_tracks.borrow_mut().iter_mut() {
            for track in list.iter_mut().filter(|t| t.id == id) {
                track.is_favorite = favorite;
            }
        }
        if let Some(queue) = self.queue.borrow_mut().as_mut() {
            for track in queue.tracks.iter_mut().filter(|t| t.item_id == id) {
                track.is_favorite = favorite;
            }
        }
        let mut now = self.window().get_now();
        if now.track.id == id {
            now.track.favorite = favorite;
            self.window().set_now(now);
        }
    }
}
