//! Pages made of labelled rows: the year in review, the listening stats and
//! the downloads. Built off the UI thread, so no Slint models here.

use sonarune_core::api::types::{AlbumDto, TrackDto};
use sonarune_core::commands;
use sonarune_core::commands_library::{self as library, StatsData};
use sonarune_core::download::{DownloadStatus, DownloadTask};
use sonarune_core::history::YearReview;

use crate::i18n::{self, t, tf};
use crate::pages::Route;
use crate::Setting;

impl crate::ui::Ui {
    /// A button of a report page; `false` when the key is not one of them.
    pub fn report_button(&self, key: &str) -> bool {
        let core = crate::backend::core();
        let Some((what, rest)) = key.split_once(':') else {
            return false;
        };
        match what {
            "play" => {
                let (id, album) = rest.split_once(':').unwrap_or((rest, ""));
                let album = (!album.is_empty()).then(|| album.to_string());
                let id = id.to_string();
                crate::ui::run(commands::play_track_in_album(&core.state, id, album));
            }
            "album" => self.navigate(Route::Album(rest.to_string())),
            "dl-cancel" => {
                let id = rest.to_string();
                crate::ui::run(commands::cancel_download(&core.downloads, id));
            }
            "dl-retry" => {
                let id = rest.to_string();
                crate::ui::run(commands::retry_download(&core.downloads, id));
            }
            _ => return false,
        }
        true
    }
}

#[derive(Debug, Default, Clone)]
pub struct Row {
    kind: &'static str,
    key: String,
    label: String,
    detail: String,
    display: String,
    ratio: f32,
}

impl Row {
    pub fn setting(self) -> Setting {
        Setting {
            kind: self.kind.into(),
            key: self.key.into(),
            label: self.label.into(),
            detail: self.detail.into(),
            display: self.display.into(),
            value: self.ratio,
            ..Setting::default()
        }
    }
}

#[derive(Default)]
struct Rows(Vec<Row>);

impl Rows {
    fn push(&mut self, row: Row) {
        let mut row = row;
        // Every row needs its own key for the in-place update.
        if row.key.is_empty() {
            row.key = format!("row-{}", self.0.len());
        }
        self.0.push(row);
    }

    fn header(&mut self, key: &str, hint: String) {
        self.push(Row {
            kind: "header",
            label: t(key),
            detail: hint,
            ..Row::default()
        });
    }

    fn info(&mut self, label: String, display: String) {
        self.push(Row {
            kind: "info",
            label,
            display,
            ..Row::default()
        });
    }

    /// Bars measured against the longest of them.
    fn bars(&mut self, list: Vec<(String, i64)>) {
        let most = list.iter().map(|b| b.1).max().unwrap_or(0).max(1);
        for (label, count) in list {
            self.push(Row {
                kind: "bar",
                label,
                display: count.to_string(),
                ratio: count as f32 / most as f32,
                ..Row::default()
            });
        }
    }

    fn button(&mut self, key: String, label: String, detail: String, caption: &str) {
        self.push(Row {
            kind: "button",
            key,
            label,
            detail,
            display: t(caption),
            ..Row::default()
        });
    }

    fn track(&mut self, id: &str, album: &Option<String>, label: String, detail: String) {
        let key = format!("play:{id}:{}", album.as_deref().unwrap_or_default());
        self.button(key, label, detail, "album_play");
    }

    fn tracks(&mut self, key: &str, tracks: &[TrackDto], count: bool) {
        if tracks.is_empty() {
            return;
        }
        self.header(key, String::new());
        for track in tracks {
            let detail = if count {
                tf("stats_plays", &[("count", &track.play_count.to_string())])
            } else {
                String::new()
            };
            let label = format!("{} — {}", track.name, track.artist);
            self.track(&track.id, &track.album_id, label, detail);
        }
    }

    fn albums(&mut self, key: &str, albums: &[AlbumDto]) {
        if albums.is_empty() {
            return;
        }
        self.header(key, String::new());
        for album in albums {
            let id = format!("album:{}", album.id);
            self.button(
                id,
                album.name.clone(),
                album.artist.clone(),
                "ctx_go_to_album",
            );
        }
    }
}

fn listening_time(ms: u64) -> String {
    let minutes = ms / 60_000;
    if minutes >= 60 {
        tf(
            "history_review_hours",
            &[
                ("hours", &(minutes / 60).to_string()),
                ("minutes", &(minutes % 60).to_string()),
            ],
        )
    } else {
        tf(
            "history_review_minutes",
            &[("minutes", &minutes.to_string())],
        )
    }
}

fn review_rows(review: &YearReview) -> Vec<Row> {
    let mut rows = Rows::default();
    if review.plays == 0 {
        let year = review.year.to_string();
        rows.info(
            tf("history_review_empty", &[("year", &year)]),
            String::new(),
        );
        return rows.0;
    }
    rows.info(t("history_review_plays"), review.plays.to_string());
    rows.info(t("history_review_time"), listening_time(review.listened_ms));
    rows.info(t("stats_tile_tracks"), review.tracks.to_string());
    rows.info(t("stats_tile_artists"), review.artists.to_string());
    rows.header("history_review_months", String::new());
    rows.bars(
        review
            .months
            .iter()
            .enumerate()
            .map(|(i, &plays)| (format!("{:02}", i + 1), plays))
            .collect(),
    );
    if !review.top_artists.is_empty() {
        rows.header("stats_top_artists", String::new());
        let artists = review.top_artists.iter();
        rows.bars(artists.map(|a| (a.name.clone(), a.plays)).collect());
    }
    if !review.top_tracks.is_empty() {
        rows.header("stats_most_played_tracks", String::new());
        for top in &review.top_tracks {
            let plays = tf("stats_plays", &[("count", &top.plays.to_string())]);
            let track = &top.track;
            let label = format!("{} — {}", track.name, track.artist);
            rows.track(&track.item_id, &track.album_id, label, plays);
        }
    }
    if !review.top_albums.is_empty() {
        rows.header("stats_most_played_albums", String::new());
        for album in &review.top_albums {
            let artist = if album.various_artists {
                t("history_review_various_artists")
            } else {
                album.artist.clone()
            };
            let plays = tf("stats_plays", &[("count", &album.plays.to_string())]);
            let detail = format!("{artist} · {plays}");
            match &album.album_id {
                Some(id) => {
                    let key = format!("album:{id}");
                    rows.button(key, album.name.clone(), detail, "ctx_go_to_album");
                }
                None => rows.info(album.name.clone(), detail),
            }
        }
    }
    rows.0
}

/// The year in review of `year`, with the years there are records of.
pub async fn review(year: i32) -> sonarune_core::error::AppResult<(Vec<i32>, Vec<Row>)> {
    let state = &crate::backend::core().state;
    let years = library::history_years(state).await?.years;
    let year = if year == 0 {
        years.iter().copied().max().unwrap_or(0)
    } else {
        year
    };
    if year == 0 {
        let mut rows = Rows::default();
        rows.info(t("history_empty"), String::new());
        return Ok((years, rows.0));
    }
    let review = library::history_year(state, year).await?;
    Ok((years, review_rows(&review)))
}

pub fn stats(data: &StatsData) -> Vec<Row> {
    let mut rows = Rows::default();
    let totals = &data.totals;
    rows.info(t("stats_tile_tracks"), totals.tracks.to_string());
    rows.info(t("stats_tile_albums"), totals.albums.to_string());
    rows.info(t("stats_tile_artists"), totals.artists.to_string());
    let share = if totals.tracks > 0 {
        totals.played_tracks * 100 / totals.tracks
    } else {
        0
    };
    rows.info(
        t("stats_tile_played"),
        format!(
            "{} · {}",
            totals.played_tracks,
            tf(
                "stats_tile_played_share",
                &[("percent", &share.to_string())]
            )
        ),
    );
    if !data.top_artists.is_empty() {
        rows.header("stats_top_artists", t("stats_top_artists_hint"));
        let artists = data.top_artists.iter();
        rows.bars(artists.map(|a| (a.name.clone(), a.plays)).collect());
    }
    if !data.decades.is_empty() {
        rows.header("stats_decades", t("stats_decades_hint"));
        let decades = data.decades.iter();
        rows.bars(decades.map(|d| (d.label.clone(), d.albums)).collect());
    }
    rows.tracks("stats_most_played_tracks", &data.most_played_tracks, true);
    rows.albums("stats_most_played_albums", &data.most_played_albums);
    let recent: Vec<TrackDto> = data.recently_played.iter().take(15).cloned().collect();
    rows.tracks("stats_recently_played", &recent, false);
    rows.0
}

pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    let text = if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{mb:.1} MB")
    };
    if i18n::german() {
        text.replace('.', ",")
    } else {
        text
    }
}

fn download_state(task: &DownloadTask) -> String {
    match task.status {
        DownloadStatus::Queued => t("download_status_queued"),
        DownloadStatus::Downloading => match task.total_bytes {
            Some(total) => tf(
                "download_status_progress",
                &[
                    ("received", &size(task.received_bytes)),
                    ("total", &size(total)),
                ],
            ),
            None => tf(
                "download_status_progress_unknown",
                &[("received", &size(task.received_bytes))],
            ),
        },
        DownloadStatus::Completed => t("download_status_completed"),
        DownloadStatus::Cancelled => t("download_status_cancelled"),
        DownloadStatus::Failed => match &task.error {
            Some(error) => format!(
                "{}: {}",
                t("download_status_failed"),
                crate::errors::cause(error)
            ),
            None => t("download_status_failed"),
        },
    }
}

pub fn downloads(tasks: &[DownloadTask]) -> Vec<Row> {
    let mut rows = Rows::default();
    // What is moving first, then the newest.
    let running = |t: &&DownloadTask| t.status == DownloadStatus::Downloading;
    let ordered = tasks
        .iter()
        .filter(running)
        .chain(tasks.iter().rev().filter(|t| !running(t)));
    for task in ordered {
        let state = download_state(task);
        let name = task.name.clone();
        match task.status {
            DownloadStatus::Queued | DownloadStatus::Downloading => {
                let key = format!("dl-cancel:{}", task.id);
                rows.button(key, name, state, "download_cancel");
            }
            DownloadStatus::Failed | DownloadStatus::Cancelled => {
                let key = format!("dl-retry:{}", task.id);
                rows.button(key, name, state, "download_retry");
            }
            DownloadStatus::Completed => rows.push(Row {
                kind: "info",
                key: format!("dl-done:{}", task.id),
                label: name,
                display: state,
                ..Row::default()
            }),
        }
    }
    rows.0
}
