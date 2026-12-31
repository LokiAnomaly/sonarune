//! What each page shows and how it is loaded.

use std::rc::Rc;

use slint::{Model, ModelRc, SharedString, VecModel};
use sonarune_core::api::types::TrackDto;
use sonarune_core::error::AppResult;
use sonarune_core::{commands, commands_discover, commands_library as library};

use crate::backend::core;
use crate::convert::{self, duration};
use crate::i18n::{plural, t, tf};
use crate::ui::{spawn, Ui};
use crate::{care, history, plays, report, smart};
use crate::{Action, Card, Page, Section, Track};

/// Rows per request for the grids and the song list.
const PAGE: u32 = 200;
/// What a search shows of each kind.
const SEARCH_ROWS: usize = 25;
/// What a row of Discover shows.
const ROW: u32 = 12;
const SEEDS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    Home,
    Search(String),
    Albums,
    Artists,
    Songs,
    Playlists,
    Collections,
    Genres,
    Favorites,
    Settings,
    RecentlyAdded,
    Discover,
    SmartViews,
    LongNotHeard,
    /// A decade's first year.
    Decade(i32),
    SmartView(String),
    History,
    Stats,
    Downloads,
    /// The year in review; 0 is the latest year on record.
    Year(i32),
    Album(String),
    Artist(String),
    Playlist(String),
    Collection(String),
    Genre(String, String),
}

impl Route {
    pub fn from_link(kind: &str, id: &str) -> Option<Route> {
        let id = id.to_string();
        Some(match kind {
            "home" => Route::Home,
            "search" => Route::Search(String::new()),
            "albums" => Route::Albums,
            "artists" => Route::Artists,
            "songs" => Route::Songs,
            "playlists" => Route::Playlists,
            "collections" => Route::Collections,
            "genres" => Route::Genres,
            "favorites" => Route::Favorites,
            "settings" => Route::Settings,
            "recent" => Route::RecentlyAdded,
            "discover" => Route::Discover,
            "smart-views" => Route::SmartViews,
            "long-not-heard" => Route::LongNotHeard,
            "decade" => Route::Decade(id.parse().ok()?),
            "smart" => Route::SmartView(id),
            "history" => Route::History,
            "stats" => Route::Stats,
            "downloads" => Route::Downloads,
            "album" => Route::Album(id),
            "artist" => Route::Artist(id),
            "playlist" => Route::Playlist(id),
            "collection" => Route::Collection(id),
            "genre" => Route::Genre(id, String::new()),
            _ => return None,
        })
    }

    /// Pages in the sidebar start a new history.
    pub fn is_top(&self) -> bool {
        !matches!(
            self,
            Route::Album(_)
                | Route::Artist(_)
                | Route::Playlist(_)
                | Route::Collection(_)
                | Route::Genre(..)
                | Route::LongNotHeard
                | Route::Decade(_)
                | Route::SmartView(_)
                | Route::Year(_)
        )
    }

    /// The sidebar entry that stays lit.
    fn section(&self) -> &'static str {
        match self {
            Route::Home => "home",
            Route::Search(_) => "search",
            Route::Albums | Route::Album(_) => "albums",
            Route::Artists | Route::Artist(_) => "artists",
            Route::Songs => "songs",
            Route::Playlists | Route::Playlist(_) => "playlists",
            Route::Collections | Route::Collection(_) => "collections",
            Route::Genres | Route::Genre(..) => "genres",
            Route::Favorites => "favorites",
            Route::Settings => "settings",
            Route::RecentlyAdded => "recent",
            Route::Discover | Route::Decade(_) | Route::LongNotHeard => "discover",
            Route::SmartViews | Route::SmartView(_) => "smart-views",
            Route::History | Route::Year(_) => "history",
            Route::Stats => "stats",
            Route::Downloads => "downloads",
        }
    }

    /// Opened from another page rather than from the sidebar.
    fn is_detail(&self) -> bool {
        matches!(
            self,
            Route::Album(_)
                | Route::Artist(_)
                | Route::Playlist(_)
                | Route::Collection(_)
                | Route::Genre(..)
                | Route::Decade(_)
                | Route::SmartView(_)
                | Route::LongNotHeard
                | Route::Year(_)
        )
    }

    fn layout(&self) -> &'static str {
        match self {
            Route::Albums
            | Route::Artists
            | Route::Playlists
            | Route::Collections
            | Route::Genres
            | Route::Collection(_)
            | Route::Genre(..)
            | Route::RecentlyAdded
            | Route::SmartViews
            | Route::LongNotHeard
            | Route::Decade(_) => "grid",
            Route::Songs | Route::Album(_) | Route::Playlist(_) | Route::SmartView(_) => "tracks",
            Route::Home
            | Route::Search(_)
            | Route::Artist(_)
            | Route::Favorites
            | Route::Discover
            | Route::History => "sections",
            Route::Stats | Route::Downloads | Route::Year(_) => "report",
            Route::Settings => "settings",
        }
    }

    fn title(&self) -> String {
        match self {
            Route::Home => t("nav_home"),
            Route::Albums => t("nav_albums"),
            Route::Artists => t("nav_artists"),
            Route::Songs => t("nav_songs"),
            Route::Playlists => t("nav_playlists"),
            Route::Collections => t("nav_collections"),
            Route::Genres => t("nav_genres"),
            Route::Favorites => t("nav_favorites"),
            Route::Settings => t("nav_settings"),
            Route::Genre(_, name) => name.clone(),
            Route::RecentlyAdded => t("nav_recently_added"),
            Route::Discover => t("nav_discover"),
            Route::SmartViews => t("nav_smart_views"),
            Route::LongNotHeard => t("discover_long_not_heard"),
            Route::Decade(year) => tf("discover_decade_title", &[("year", &year.to_string())]),
            Route::SmartView(id) => smart::find(id).map(|v| v.name).unwrap_or_default(),
            Route::History => t("history_title"),
            Route::Stats => t("stats_title"),
            Route::Downloads => t("downloads_title"),
            _ => String::new(),
        }
    }
}

/// A store key of the signed-in account's own.
pub fn account_key(prefix: &str) -> String {
    let store = &core().state.store;
    let get = |key| store.get(key).unwrap_or_default();
    format!(
        "{prefix}.{}|{}",
        get(sonarune_core::store::keys::SERVER_URL),
        get(sonarune_core::store::keys::USERNAME)
    )
}

/// Header buttons of the pages that load in batches.
fn batch_actions(route: &Route) -> Vec<(&'static str, &'static str, bool)> {
    match route {
        Route::Genre(..) | Route::Decade(_) => vec![
            ("play", "album_play", true),
            ("shuffle", "discover_shuffle", false),
        ],
        Route::SmartView(_) => vec![
            ("play", "album_play", true),
            ("shuffle", "discover_shuffle", false),
            ("edit", "smart_filters_title", false),
            ("materialize", "smart_materialize", false),
            ("delete", "smart_delete", false),
        ],
        _ => Vec::new(),
    }
}

fn translated(list: Vec<(&'static str, &'static str, bool)>) -> ModelRc<Action> {
    actions(
        list.into_iter()
            .map(|(id, label, primary)| Action {
                id: id.into(),
                label: t(label).into(),
                primary,
            })
            .collect(),
    )
}

fn actions(list: Vec<Action>) -> ModelRc<Action> {
    ModelRc::new(VecModel::from(list))
}

fn section(title: String, cards: Vec<Card>, tracks: Vec<Track>) -> Section {
    Section {
        title: title.into(),
        cards: ModelRc::new(VecModel::from(cards)),
        tracks: ModelRc::from(Rc::new(VecModel::from(tracks))),
    }
}

fn rows(tracks: &[TrackDto]) -> Vec<Track> {
    tracks.iter().map(convert::track).collect()
}

fn total_length(tracks: &[TrackDto]) -> String {
    format!(
        "{} · {}",
        plural("album_tracks", tracks.len()),
        duration(tracks.iter().map(|t| t.duration_ms).sum())
    )
}

/// A page of a grid or of the song list.
enum Batch {
    Cards(Vec<Card>, u32),
    Tracks(Vec<TrackDto>, u32),
}

async fn batch(route: Route, start: u32) -> AppResult<Batch> {
    let state = &core().state;
    let total = |total: i64| total.clamp(0, i64::from(u32::MAX)) as u32;
    Ok(match route {
        Route::Albums => {
            let page = commands::get_albums(state, start, PAGE, None, None, None, None).await?;
            Batch::Cards(
                page.items.iter().map(convert::album).collect(),
                total(page.total),
            )
        }
        Route::Genre(id, _) => {
            let page = commands::get_albums(state, start, PAGE, Some(id), None, None, None).await?;
            Batch::Cards(
                page.items.iter().map(convert::album).collect(),
                total(page.total),
            )
        }
        Route::Artists => {
            let page = commands::get_artists(state, start, PAGE).await?;
            Batch::Cards(
                page.items.iter().map(convert::artist).collect(),
                total(page.total),
            )
        }
        Route::Collections => {
            let page = library::get_collections(state, start, PAGE).await?;
            Batch::Cards(
                page.items.iter().map(convert::collection).collect(),
                total(page.total),
            )
        }
        Route::RecentlyAdded => {
            let sort = Some("dateAdded".to_string());
            let page = commands::get_albums(state, start, PAGE, None, sort, None, None).await?;
            Batch::Cards(
                page.items.iter().map(convert::album).collect(),
                total(page.total),
            )
        }
        Route::Decade(year) => {
            let page =
                commands_discover::get_discover_decade_albums(state, year, start, PAGE).await?;
            Batch::Cards(
                page.items.iter().map(convert::album).collect(),
                total(page.total),
            )
        }
        Route::LongNotHeard => {
            let page =
                commands_discover::get_long_not_heard_albums(state, start, PAGE, None).await?;
            Batch::Cards(
                page.items.iter().map(convert::album).collect(),
                total(page.total),
            )
        }
        Route::SmartView(id) => match smart::find(&id) {
            Some(view) => {
                let page =
                    commands_discover::query_smart_view(state, view.filter, start, PAGE).await?;
                Batch::Tracks(page.items, total(page.total))
            }
            None => Batch::Tracks(Vec::new(), 0),
        },
        Route::Songs => {
            let page = commands::get_songs(state, start, PAGE).await?;
            Batch::Tracks(page.items, total(page.total))
        }
        _ => Batch::Cards(Vec::new(), 0),
    })
}

/// A card without art: a genre, a decade or a smart view.
fn tile(kind: &str, id: &str, title: &str) -> Card {
    Card {
        kind: kind.into(),
        id: id.into(),
        title: title.into(),
        subtitle: SharedString::default(),
        cover: SharedString::default(),
    }
}

fn download_tasks() -> Vec<sonarune_core::download::DownloadTask> {
    core().downloads.snapshot().tasks
}

/// The whole of a page that is not loaded in batches. No models here: it is
/// built off the UI thread.
#[derive(Default)]
struct Content {
    eyebrow: SharedString,
    title: SharedString,
    subtitle: SharedString,
    cover: SharedString,
    round_cover: bool,
    numbered: bool,
    empty: SharedString,
    /// (id, label key, primary)
    actions: Vec<(&'static str, &'static str, bool)>,
    cards: Vec<Card>,
    /// (title, cards, tracks); tracks-only pages use one entry.
    sections: Vec<(String, Vec<Card>, Vec<TrackDto>)>,
    /// A playlist's entry ids, row by row.
    entries: Vec<String>,
    /// Buttons with ready-made (id, label), before the others.
    buttons: Vec<(String, String)>,
    /// The rows of a report page.
    report: Vec<report::Row>,
    /// The history, a section per day.
    days: Vec<plays::Day>,
}

/// `order` is the home rows to show.
async fn content(route: Route, order: Vec<String>) -> AppResult<Content> {
    let state = &core().state;
    let mut page = Content {
        title: route.title().into(),
        ..Content::default()
    };
    let mut cards = Vec::new();
    let mut sections: Vec<(String, Vec<Card>, Vec<TrackDto>)> = Vec::new();
    let albums = |list: &[sonarune_core::api::types::AlbumDto]| -> Vec<Card> {
        list.iter().map(convert::album).collect()
    };
    match route {
        Route::Home => {
            let home = library::get_home(state).await?;
            for id in &order {
                let (key, list) = match id.as_str() {
                    "recentlyPlayed" => ("home_recently_played", &home.recently_played),
                    "recentlyAdded" => ("home_recently_added", &home.recently_added),
                    "mostPlayed" => ("home_most_played", &home.most_played),
                    _ => ("home_forgotten_favorites", &home.forgotten_favorites),
                };
                if !list.is_empty() {
                    sections.push((t(key), albums(list), Vec::new()));
                }
            }
            if order.is_empty() {
                page.empty = t("home_rows_hidden").into();
            }
        }
        Route::Search(term) => {
            if term.trim().is_empty() {
                page.buttons = history::searches()
                    .into_iter()
                    .map(|term| (format!("recent:{term}"), term))
                    .collect();
                if !page.buttons.is_empty() {
                    page.title = t("search_recent").into();
                    page.actions = vec![("clear-searches", "discover_clear", false)];
                }
            } else {
                let mut found = commands::search(state, term.clone()).await?;
                found.tracks.truncate(SEARCH_ROWS);
                if !found.artists.is_empty() {
                    let artists = found.artists.iter().take(SEARCH_ROWS);
                    sections.push((
                        t("nav_artists"),
                        artists.map(convert::artist).collect(),
                        Vec::new(),
                    ));
                }
                if !found.albums.is_empty() {
                    let mut list = albums(&found.albums);
                    list.truncate(SEARCH_ROWS);
                    sections.push((t("search_albums"), list, Vec::new()));
                }
                if !found.tracks.is_empty() {
                    sections.push((t("search_tracks"), Vec::new(), found.tracks));
                }
                if sections.is_empty() {
                    page.empty = tf("search_no_results", &[("term", &term)]).into();
                }
            }
        }
        Route::Favorites => {
            let favorites = library::get_favorites(state).await?;
            if !favorites.artists.items.is_empty() {
                let artists = favorites.artists.items.iter().map(convert::artist);
                sections.push((t("nav_artists"), artists.collect(), Vec::new()));
            }
            if !favorites.albums.items.is_empty() {
                sections.push((t("nav_albums"), albums(&favorites.albums.items), Vec::new()));
            }
            if !favorites.tracks.items.is_empty() {
                sections.push((t("nav_songs"), Vec::new(), favorites.tracks.items));
            }
            if sections.is_empty() {
                page.empty = t("favorites_empty").into();
            }
        }
        Route::Discover => {
            let data = commands_discover::get_discover(state).await?;
            if !data.random_albums.items.is_empty() {
                let list = albums(&data.random_albums.items);
                sections.push((t("discover_random_albums"), list, Vec::new()));
            }
            if !data.instant_mix_seeds.items.is_empty() {
                let mut seeds = data.instant_mix_seeds.items;
                seeds.truncate(SEEDS);
                sections.push((t("discover_mix_seeds"), Vec::new(), seeds));
            }
            if !data.similar_artists.items.is_empty() {
                let title = match &data.similar_artists.seed {
                    Some(seed) => tf("discover_similar_to", &[("name", &seed.name)]),
                    None => t("discover_similar_artists"),
                };
                let artists = data.similar_artists.items.iter().map(convert::artist);
                sections.push((title, artists.collect(), Vec::new()));
            }
            let long =
                commands_discover::get_long_not_heard_albums(state, 0, ROW, Some(true)).await;
            if let Ok(long) = long {
                if !long.items.is_empty() {
                    let list = albums(&long.items);
                    sections.push((t("discover_long_not_heard"), list, Vec::new()));
                }
            }
            if !data.decades.items.is_empty() {
                let decades = data.decades.items.iter().map(|d| {
                    let year = d.start_year.to_string();
                    let title = tf("discover_decade_label", &[("year", &year)]);
                    tile("decade", &year, &title)
                });
                sections.push((t("discover_decades"), decades.collect(), Vec::new()));
            }
            if sections.is_empty() {
                page.empty = t("discover_section_empty").into();
            }
            page.actions = vec![
                ("retry", "discover_retry", false),
                ("long-not-heard", "discover_long_not_heard", false),
            ];
        }
        Route::SmartViews => {
            cards = smart::load()
                .iter()
                .map(|view| tile("smart", &view.id, &view.name))
                .collect();
            page.actions = vec![("new-view", "smart_new", true)];
            if cards.is_empty() {
                page.empty = t("smart_saved_empty").into();
            }
        }
        Route::Playlists => {
            let list = library::get_playlists(state).await?;
            cards = list.iter().map(convert::playlist).collect();
            page.actions = vec![("new", "playlist_new", true)];
            if cards.is_empty() {
                page.empty = t("playlists_empty").into();
            }
        }
        Route::Genres => {
            let list = commands_discover::get_genres(state).await?;
            cards = list
                .iter()
                .map(|genre| tile("genre", &genre.id, &genre.name))
                .collect();
            if cards.is_empty() {
                page.empty = t("genres_empty").into();
            }
        }
        Route::Album(id) => {
            let detail = commands::get_album(state, id).await?;
            let album = convert::album(&detail.album);
            page.eyebrow = t("album_eyebrow").into();
            page.title = album.title;
            page.cover = album.cover;
            page.subtitle = format!("{} · {}", album.subtitle, total_length(&detail.tracks)).into();
            page.numbered = true;
            page.actions = vec![
                ("play", "album_play", true),
                ("play-next", "album_play_next", false),
                ("play-last", "album_add_to_queue", false),
                ("mix", "ctx_instant_mix", false),
                if detail.album.is_favorite {
                    ("unfavorite", "favorite_remove", false)
                } else {
                    ("favorite", "favorite_add", false)
                },
                ("download", "ctx_download", false),
            ];
            if care::can_delete() {
                page.actions.push(("delete-album", "delete_album", false));
            }
            sections.push((String::new(), Vec::new(), detail.tracks));
        }
        Route::Playlist(id) => {
            let detail = library::get_playlist(state, id).await?;
            let card = convert::playlist(&detail.playlist);
            page.entries = detail.tracks.iter().map(|t| t.entry_id.clone()).collect();
            let tracks: Vec<TrackDto> = detail.tracks.into_iter().map(|t| t.track).collect();
            page.title = card.title;
            page.cover = card.cover;
            page.subtitle = total_length(&tracks).into();
            page.actions = vec![
                ("play", "album_play", true),
                ("play-next", "album_play_next", false),
                ("play-last", "album_add_to_queue", false),
                ("rename", "playlist_rename", false),
                ("duplicate", "playlist_duplicate_button", false),
                ("cleanup", "playlist_duplicates_title", false),
                ("delete", "playlist_delete", false),
                ("download", "ctx_download", false),
            ];
            sections.push((String::new(), Vec::new(), tracks));
        }
        Route::Artist(id) => {
            let detail = commands::get_artist(state, id).await?;
            let card = convert::artist(&detail.artist);
            page.title = card.title;
            page.cover = card.cover;
            page.round_cover = true;
            page.actions = vec![
                ("mix", "ctx_instant_mix", true),
                if detail.artist.is_favorite {
                    ("unfavorite", "favorite_remove", false)
                } else {
                    ("favorite", "favorite_add", false)
                },
            ];
            if !detail.top_songs.is_empty() {
                sections.push((t("artist_top_songs"), Vec::new(), detail.top_songs));
            }
            if !detail.albums.is_empty() {
                sections.push((t("nav_albums"), albums(&detail.albums), Vec::new()));
            }
            if !detail.appears_on.is_empty() {
                sections.push((
                    t("artist_appears_on"),
                    albums(&detail.appears_on),
                    Vec::new(),
                ));
            }
        }
        Route::Collection(id) => {
            let detail = library::get_collection(state, id).await?;
            page.title = detail.collection.name.as_str().into();
            page.actions = vec![
                ("play", "album_play", true),
                ("shuffle", "discover_shuffle", false),
            ];
            cards = albums(&detail.albums);
        }
        Route::History => {
            let entries = library::history_page(state, None, plays::PAGE).await?;
            page.subtitle = if commands::get_extras_settings(state).await?.record_history {
                t("history_note").into()
            } else {
                format!("{} {}.", t("history_recording_off"), t("nav_settings")).into()
            };
            page.actions = vec![("year", "history_review_link", false)];
            if entries.is_empty() {
                page.empty = format!("{}. {}", t("history_empty"), t("history_empty_hint")).into();
            } else {
                page.actions
                    .push(("clear-history", "history_clear_action", false));
            }
            if entries.len() as u32 >= plays::PAGE {
                page.actions.push(("more", "discover_load_more", false));
            }
            page.days = plays::days(&entries);
        }
        Route::Stats => {
            page.subtitle = t("stats_note").into();
            page.report = report::stats(&library::get_stats(state).await?);
        }
        Route::Year(year) => {
            let (mut years, rows) = report::review(year).await?;
            years.sort_unstable_by(|a, b| b.cmp(a));
            let year = if year == 0 {
                years.first().copied().unwrap_or(0)
            } else {
                year
            };
            page.title = if year == 0 {
                t("history_review_link").into()
            } else {
                tf("history_review_title", &[("year", &year.to_string())]).into()
            };
            page.subtitle = t("history_review_note").into();
            page.buttons = years
                .iter()
                .map(|y| (format!("year:{y}"), y.to_string()))
                .collect();
            page.report = rows;
        }
        Route::Downloads => {
            let tasks = download_tasks();
            if tasks.is_empty() {
                page.empty = t("downloads_empty").into();
            }
            page.report = report::downloads(&tasks);
            page.actions = vec![
                ("open-folder", "download_open_folder", false),
                ("retry-all", "download_retry_all", false),
                ("cancel-all", "download_cancel_all", false),
                ("clear-finished", "download_clear_finished", false),
            ];
        }
        _ => {}
    }
    page.cards = cards;
    page.sections = sections;
    Ok(page)
}

impl Ui {
    pub fn route(&self) -> Route {
        self.history.borrow().last().cloned().unwrap_or(Route::Home)
    }

    pub fn navigate(&self, mut route: Route) {
        // A genre's name is on the tile that was clicked.
        if let Route::Genre(id, name) = &mut route {
            if let Some(card) = self.cards.iter().find(|c| c.id == id.as_str()) {
                *name = card.title.into();
            }
        }
        {
            let mut history = self.history.borrow_mut();
            if route.is_top() {
                history.clear();
            }
            history.push(route);
        }
        if self.window().get_now_open() {
            self.now_view(false);
        }
        self.window().set_sync_open(false);
        self.load();
    }

    fn shown_home_rows(&self) -> Vec<String> {
        let look = self.look.borrow();
        let shown = look.home.iter().filter(|r| r.1);
        shown.map(|r| r.0.clone()).collect()
    }

    pub fn back(&self) {
        {
            let mut history = self.history.borrow_mut();
            if history.len() < 2 {
                return;
            }
            history.pop();
        }
        self.load();
    }

    /// The search field's text, without a new history entry per letter.
    pub fn search(&self, term: String) {
        if let Some(route) = self.history.borrow_mut().last_mut() {
            *route = Route::Search(term);
        }
        self.load();
    }

    pub fn load(&self) {
        let route = self.route();
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let window = self.window();
        window.set_nav(route.section().into());
        self.show_sync();
        if route == Route::Search(String::new()) {
            window.set_search_text("".into());
        }
        window.set_can_back(self.history.borrow().len() > 1);
        self.cards.set_vec(Vec::<Card>::new());
        self.tracks.set_vec(Vec::<Track>::new());
        self.sections.set_vec(Vec::<Section>::new());
        // A menu or dialog holds row numbers of the page it was opened on.
        self.close_overlays();
        self.clear_selection();
        self.drop_drag(-1.0);
        self.entries.borrow_mut().clear();
        self.page_tracks.borrow_mut().clear();
        self.paged.set((0, 0));
        self.paging.set(false);
        self.history_ids.borrow_mut().clear();
        if route != Route::Settings {
            self.settings.set_vec(Vec::new());
        }
        let page = Page {
            layout: route.layout().into(),
            title: route.title().into(),
            loading: route != Route::Settings,
            detail: route.is_detail(),
            ..Page::default()
        };
        let mut page = page;
        page.actions = translated(batch_actions(&route));
        window.set_page(page);
        self.page_backdrop("");
        match route {
            Route::Settings => self.load_settings(),
            Route::Albums
            | Route::Artists
            | Route::Songs
            | Route::Collections
            | Route::Genre(..)
            | Route::RecentlyAdded
            | Route::LongNotHeard
            | Route::Decade(_)
            | Route::SmartView(_) => self.load_more(),
            route => spawn(content(route, self.shown_home_rows()), move |ui, result| {
                if ui.generation.get() == generation {
                    ui.show(result);
                }
            }),
        }
    }

    fn failed(&self, message: String) {
        let window = self.window();
        let mut page = window.get_page();
        page.loading = false;
        page.error = message.into();
        window.set_page(page);
    }

    fn show(&self, result: AppResult<Content>) {
        let content = match result {
            Ok(content) => content,
            Err(e) => return self.failed(crate::errors::text(&e)),
        };
        let window = self.window();
        let mut page = window.get_page();
        page.loading = false;
        page.eyebrow = content.eyebrow;
        page.title = content.title;
        page.subtitle = content.subtitle;
        page.cover = content.cover;
        page.round_cover = content.round_cover;
        page.numbered = content.numbered;
        page.empty = content.empty;
        let mut list: Vec<Action> = content
            .buttons
            .iter()
            .map(|(id, label)| Action {
                id: id.into(),
                label: label.into(),
                primary: false,
            })
            .collect();
        list.extend(translated(content.actions).iter());
        page.actions = actions(list);
        let layout = page.layout.clone();
        let cover = page.cover.to_string();
        window.set_page(page);
        self.page_backdrop(&cover);
        self.cards.set_vec(content.cards);
        let mut page_tracks = Vec::new();
        if layout == "report" {
            let report = content.report.into_iter().map(report::Row::setting);
            self.settings.set_vec(report.collect::<Vec<_>>());
        } else if self.route() == Route::History {
            let mut shown = Vec::new();
            for day in content.days {
                shown.push(section(day.title.clone(), Vec::new(), plays::rows(&day)));
                page_tracks.push(day.tracks);
                self.history_ids.borrow_mut().push(day.ids);
            }
            self.sections.set_vec(shown);
        } else if layout == "tracks" {
            for (_, _, tracks) in content.sections {
                let mut shown = rows(&tracks);
                // A heading above each disc of a set.
                if tracks.iter().any(|t| t.disc_number.unwrap_or(1) > 1) {
                    let mut disc = None;
                    for (row, track) in shown.iter_mut().zip(&tracks) {
                        if track.disc_number != disc {
                            disc = track.disc_number;
                            row.heading =
                                tf("album_disc", &[("number", &disc.unwrap_or(1).to_string())])
                                    .into();
                        }
                    }
                }
                self.tracks.set_vec(shown);
                page_tracks.push(tracks);
            }
        } else {
            let mut shown = Vec::new();
            for (key, cards, tracks) in content.sections {
                shown.push(section(key, cards, rows(&tracks)));
                page_tracks.push(tracks);
            }
            self.sections.set_vec(shown);
        }
        *self.page_tracks.borrow_mut() = page_tracks;
        *self.entries.borrow_mut() = content.entries;
    }

    /// Take one header button away.
    pub fn drop_action(&self, id: &str) {
        let window = self.window();
        let mut page = window.get_page();
        let left: Vec<Action> = page.actions.iter().filter(|a| a.id != id).collect();
        page.actions = actions(left);
        window.set_page(page);
    }

    /// The downloads page follows the queue without reloading.
    pub fn downloads_changed(&self) {
        if self.route() != Route::Downloads {
            return;
        }
        let tasks = download_tasks();
        let rows = report::downloads(&tasks);
        let rows = rows.into_iter().map(report::Row::setting).collect();
        crate::settings::sync(&self.settings, rows);
        let window = self.window();
        let mut page = window.get_page();
        page.empty = if tasks.is_empty() {
            t("downloads_empty").into()
        } else {
            SharedString::default()
        };
        window.set_page(page);
    }

    /// The next batch of a grid or of the song list.
    pub fn load_more(&self) {
        let route = self.route();
        if !matches!(
            route,
            Route::Albums
                | Route::Artists
                | Route::Songs
                | Route::Collections
                | Route::Genre(..)
                | Route::RecentlyAdded
                | Route::LongNotHeard
                | Route::Decade(_)
                | Route::SmartView(_)
        ) {
            return;
        }
        let (loaded, total) = self.paged.get();
        if self.paging.get() || (loaded > 0 && loaded >= total) {
            return;
        }
        self.paging.set(true);
        let generation = self.generation.get();
        let work = async move {
            batch(route, loaded).await.map(|batch| match batch {
                Batch::Cards(cards, total) => (cards, Vec::new(), total),
                Batch::Tracks(tracks, total) => (Vec::new(), tracks, total),
            })
        };
        spawn(
            work,
            move |ui, result: AppResult<(Vec<Card>, Vec<TrackDto>, u32)>| {
                if ui.generation.get() != generation {
                    return;
                }
                ui.paging.set(false);
                let (cards, tracks, total) = match result {
                    Ok(batch) => batch,
                    Err(e) => return ui.failed(crate::errors::text(&e)),
                };
                let count = (cards.len() + tracks.len()) as u32;
                // An empty batch ends it, whatever the total said.
                let total = if count == 0 { loaded } else { total };
                ui.paged.set((loaded + count, total));
                let window = ui.window();
                let mut page = window.get_page();
                page.loading = false;
                if loaded == 0 && count == 0 {
                    page.empty = match ui.route() {
                        Route::Collections => t("collections_empty"),
                        Route::SmartView(_) => t("smart_empty"),
                        _ => t("albums_empty"),
                    }
                    .into();
                }
                window.set_page(page);
                for card in cards {
                    ui.cards.push(card);
                }
                if !tracks.is_empty() {
                    for track in &tracks {
                        ui.tracks.push(convert::track(track));
                    }
                    let mut page_tracks = ui.page_tracks.borrow_mut();
                    if page_tracks.is_empty() {
                        page_tracks.push(Vec::new());
                    }
                    page_tracks[0].extend(tracks);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Route;

    #[test]
    fn detail_pages_keep_the_history_and_sidebar_pages_reset_it() {
        for kind in [
            "home", "albums", "songs", "settings", "search", "discover", "recent",
        ] {
            assert!(Route::from_link(kind, "").unwrap().is_top(), "{kind}");
        }
        for kind in ["album", "artist", "playlist", "collection", "genre"] {
            assert!(!Route::from_link(kind, "x").unwrap().is_top(), "{kind}");
        }
        assert!(Route::from_link("nowhere", "").is_none());
    }
}
