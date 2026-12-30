//! Looking after the library: downloads, deleting and editing metadata.

use sonarune_core::api::types::{BulkMetadataEdits, EditableMetadata, MetadataEdits, TrackDto};
use sonarune_core::download::DownloadRequest;
use sonarune_core::store::keys;
use sonarune_core::{commands, commands_library as library, commands_metadata as metadata};

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::names;
use crate::overlay::{answer, text_row, toggle_row};
use crate::pages::Route;
use crate::ui::{spawn, Ui};
use crate::FormRow;

pub fn can_delete() -> bool {
    core().state.store.get(keys::CAN_DELETE).as_deref() == Some("true")
}

pub fn can_edit() -> bool {
    core().state.store.get(keys::CAN_EDIT).as_deref() == Some("true")
}

fn request(track: &TrackDto) -> DownloadRequest {
    // The artist in front keeps files of the same title apart.
    let name = if track.artist.is_empty() {
        track.name.clone()
    } else {
        format!("{} - {}", track.artist, track.name)
    };
    DownloadRequest {
        item_id: track.id.clone(),
        name,
    }
}

/// An optional whole number in `min..=max`; `Err` when it is something else.
fn number(text: &str, min: i32, max: i32) -> Result<Option<i32>, ()> {
    match text.trim() {
        "" => Ok(None),
        text => match text.parse::<i32>() {
            Ok(n) if (min..=max).contains(&n) => Ok(Some(n)),
            _ => Err(()),
        },
    }
}

/// Only what was changed is sent. Returns the edits and how many fields they
/// touch, or the message key of what is wrong.
fn edits(
    original: &EditableMetadata,
    value: impl Fn(&str) -> String,
) -> Result<(MetadataEdits, usize), &'static str> {
    let mut edits = MetadataEdits::default();
    let mut count = 0;
    let name = value("name").trim().to_string();
    if name.is_empty() {
        return Err("edit_name_required");
    }
    if name != original.name.trim() {
        edits.name = Some(name);
        count += 1;
    }
    let list = |key: &str, known: &[String]| {
        let typed = names::split(&value(key), known);
        (typed != names::split(&known.join(", "), known)).then_some(typed)
    };
    edits.album_artists = list("artists", &original.album_artists);
    edits.genres = list("genres", &original.genres);
    count += usize::from(edits.album_artists.is_some()) + usize::from(edits.genres.is_some());
    let year = number(&value("year"), 1, 9999).map_err(|()| "edit_year_invalid")?;
    if year != original.year {
        edits.year = Some(year);
        count += 1;
    }
    if original.is_audio {
        let track = number(&value("track"), 0, 9999).map_err(|()| "edit_field_track_number")?;
        if track != original.track_number {
            edits.track_number = Some(track);
            count += 1;
        }
        let disc = number(&value("disc"), 0, 999).map_err(|()| "edit_field_disc_number")?;
        if disc != original.disc_number {
            edits.disc_number = Some(disc);
            count += 1;
        }
    }
    Ok((edits, count))
}

/// "Field: old → new" for everything the edit touches.
fn changes(original: &EditableMetadata, edits: &MetadataEdits) -> Vec<String> {
    let shown = |text: String| {
        if text.is_empty() {
            t("edit_value_empty")
        } else {
            text
        }
    };
    let number = |n: Option<i32>| n.map(|n| n.to_string()).unwrap_or_default();
    let mut lines = Vec::new();
    let mut line = |key: &str, old: String, new: String| {
        lines.push(format!("{}: {} → {}", t(key), shown(old), shown(new)));
    };
    if let Some(name) = &edits.name {
        line("edit_field_name", original.name.clone(), name.clone());
    }
    if let Some(list) = &edits.album_artists {
        let old = original.album_artists.join(", ");
        line("edit_field_album_artist", old, list.join(", "));
    }
    if let Some(list) = &edits.genres {
        let old = original.genres.join(", ");
        line("edit_field_genres", old, list.join(", "));
    }
    if let Some(year) = edits.year {
        line("edit_field_year", number(original.year), number(year));
    }
    if let Some(n) = edits.track_number {
        let old = number(original.track_number);
        line("edit_field_track_number", old, number(n));
    }
    if let Some(n) = edits.disc_number {
        let old = number(original.disc_number);
        line("edit_field_disc_number", old, number(n));
    }
    lines
}

fn text_of(rows: &[FormRow], key: &str) -> String {
    answer(rows, key)
        .map(|r| r.value.to_string())
        .unwrap_or_default()
}

fn metadata_rows(m: &EditableMetadata) -> Vec<FormRow> {
    let number = |n: Option<i32>| n.map(|n| n.to_string()).unwrap_or_default();
    let mut rows = vec![
        text_row("name", t("edit_field_name"), m.name.clone()),
        text_row(
            "artists",
            format!(
                "{} — {}",
                t("edit_field_album_artist"),
                t("edit_multi_hint")
            ),
            m.album_artists.join(", "),
        ),
        text_row("year", t("edit_field_year"), number(m.year)),
        text_row("genres", t("edit_field_genres"), m.genres.join(", ")),
    ];
    if m.is_audio {
        rows.push(text_row(
            "track",
            t("edit_field_track_number"),
            number(m.track_number),
        ));
        rows.push(text_row(
            "disc",
            t("edit_field_disc_number"),
            number(m.disc_number),
        ));
    }
    rows
}

impl Ui {
    pub fn download(&self, requests: Vec<DownloadRequest>) {
        if requests.is_empty() {
            return;
        }
        let count = core().downloads.enqueue(requests).len();
        let text = if count == 1 {
            t("download_queued_one")
        } else {
            tf("download_queued_many", &[("count", &count.to_string())])
        };
        self.toast(&text);
    }

    pub fn download_tracks(&self, tracks: &[TrackDto]) {
        self.download(tracks.iter().map(request).collect());
    }

    pub fn download_album(&self, id: String) {
        spawn(
            commands::get_album(&core().state, id),
            |ui, result| match result {
                Ok(detail) => ui.download_tracks(&detail.tracks),
                Err(e) => ui.fail(&e),
            },
        );
    }

    /// Ask before files are removed from the server: the box has to be ticked
    /// as well as the button pressed.
    fn confirm_delete(&self, ids: Vec<String>, message: String, tracks: usize, album: bool) {
        let count = tracks.to_string();
        let label = tf("delete_acknowledge", &[("count", &count)]);
        let rows = vec![toggle_row("sure", label, false)];
        self.danger_form(
            t("delete_confirm_title"),
            message.clone(),
            t("delete_action"),
            rows,
            move |ui, rows| {
                if answer(&rows, "sure").is_some_and(|r| !r.on) {
                    return ui.confirm_delete(ids, message, tracks, album);
                }
                let page = Route::Album(ids.first().cloned().unwrap_or_default());
                spawn(
                    library::delete_items(&core().state, ids),
                    move |ui, result| match result {
                        Ok(()) => {
                            ui.toast(&t("delete_done"));
                            if album && ui.route() == page {
                                ui.back();
                            } else {
                                ui.load();
                            }
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            },
        );
    }

    pub fn delete_tracks(&self, tracks: &[TrackDto]) {
        let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let message = match tracks {
            [] => return,
            [one] => tf("delete_track_confirm", &[("name", &one.name)]),
            _ => tf(
                "delete_tracks_confirm",
                &[("count", &tracks.len().to_string())],
            ),
        };
        self.confirm_delete(ids, message, tracks.len(), false);
    }

    pub fn delete_album(&self, id: String, name: String, tracks: usize) {
        let message = tf("delete_album_confirm", &[("name", &name)]);
        self.confirm_delete(vec![id], message, tracks, true);
    }

    pub fn edit_metadata(&self, id: String) {
        if self.writing.get() {
            return;
        }
        let generation = self.generation.get();
        spawn(
            metadata::get_item_metadata(&core().state, id),
            move |ui, result| match result {
                _ if ui.generation.get() != generation || ui.window().get_dialog().open => {}
                Ok(original) => {
                    let rows = metadata_rows(&original);
                    ui.edit_form(original, rows);
                }
                Err(e) => ui.fail(&e),
            },
        );
    }

    fn edit_form(&self, original: EditableMetadata, rows: Vec<FormRow>) {
        let name = original.name.clone();
        self.form(
            t("edit_title"),
            name,
            t("edit_save"),
            rows,
            move |ui, rows| {
                let (edits, count) = match edits(&original, |key| text_of(&rows, key)) {
                    Ok(edits) => edits,
                    Err(key) => {
                        ui.toast(&t(key));
                        return ui.edit_form(original, rows);
                    }
                };
                if count == 0 {
                    return ui.toast(&t("edit_diff_empty"));
                }
                let body = if count == 1 {
                    "edit_confirm_body_one"
                } else {
                    "edit_confirm_body_many"
                };
                let mut message = tf(body, &[("count", &count.to_string())]);
                for line in changes(&original, &edits) {
                    message.push('\n');
                    message.push_str(&line);
                }
                ui.confirm(
                    t("edit_confirm_title"),
                    message,
                    t("edit_save"),
                    move |ui| {
                        if ui.writing.replace(true) {
                            return;
                        }
                        let work =
                            metadata::update_item_metadata(&core().state, original.id, edits);
                        spawn(work, |ui, result| {
                            ui.writing.set(false);
                            match result {
                                Ok(()) => {
                                    ui.toast(&t("edit_saved"));
                                    ui.load();
                                }
                                Err(e) => ui.fail(&e),
                            }
                        });
                    },
                );
            },
        );
    }

    /// One set of changes for many tracks; empty fields are left alone.
    pub fn edit_many(&self, ids: Vec<String>) {
        let rows = vec![
            text_row(
                "artists",
                format!(
                    "{} — {}",
                    t("edit_field_album_artist"),
                    t("edit_multi_hint")
                ),
                String::new(),
            ),
            text_row("genres", t("edit_field_genres"), String::new()),
            toggle_row("add", t("edit_bulk_add_genres"), true),
            text_row("year", t("edit_field_year"), String::new()),
            toggle_row("clear-year", t("edit_bulk_clear_year"), false),
        ];
        self.bulk_form(ids, rows);
    }

    fn bulk_form(&self, ids: Vec<String>, rows: Vec<FormRow>) {
        let count = ids.len().to_string();
        self.form(
            tf("edit_bulk_menu", &[("count", &count)]),
            t("edit_bulk_hint"),
            tf("edit_bulk_save", &[("count", &count)]),
            rows,
            move |ui, rows| {
                let list = |key| {
                    let typed = names::split(&text_of(&rows, key), &[]);
                    (!typed.is_empty()).then_some(typed)
                };
                let on = |key| answer(&rows, key).is_some_and(|r| r.on);
                let Ok(year) = number(&text_of(&rows, "year"), 1, 9999) else {
                    ui.toast(&t("edit_year_invalid"));
                    return ui.bulk_form(ids, rows);
                };
                let edits = BulkMetadataEdits {
                    album_artists: list("artists"),
                    genres: list("genres"),
                    add_genres: on("add"),
                    year,
                    clear_year: on("clear-year"),
                };
                if edits.album_artists.is_none()
                    && edits.genres.is_none()
                    && edits.year.is_none()
                    && !edits.clear_year
                {
                    return ui.toast(&t("edit_diff_empty"));
                }
                if ui.writing.replace(true) {
                    return;
                }
                let work = metadata::update_items_metadata(&core().state, ids, edits);
                spawn(work, |ui, result| {
                    ui.writing.set(false);
                    match result {
                        Ok(done) => {
                            let message = done.error.map(|e| crate::errors::cause(&e));
                            let message = message.unwrap_or_default();
                            let text = if done.skipped > 0 {
                                let count = done.skipped.to_string();
                                tf(
                                    "edit_bulk_stopped",
                                    &[("count", &count), ("message", &message)],
                                )
                            } else if done.failed > 0 {
                                let count = done.failed.to_string();
                                tf(
                                    "edit_bulk_partial",
                                    &[("count", &count), ("message", &message)],
                                )
                            } else {
                                let count = done.changed.to_string();
                                tf("edit_bulk_done", &[("count", &count)])
                            };
                            ui.toast(&text);
                        }
                        Err(e) => ui.fail(&e),
                    }
                    ui.load();
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use sonarune_core::api::types::EditableMetadata;

    use super::edits;

    #[test]
    fn only_changed_fields_are_written() {
        let original = EditableMetadata {
            id: "1".into(),
            name: "Song".into(),
            album_artists: vec!["Earth, Wind & Fire".into()],
            year: Some(1975),
            genres: vec!["Funk".into()],
            track_number: Some(2),
            disc_number: None,
            is_audio: true,
        };
        let typed = |year: &'static str| {
            move |key: &str| -> String {
                match key {
                    "name" => "Song ",
                    "artists" => "Earth, Wind & Fire",
                    "genres" => "Funk",
                    "year" => year,
                    "track" => "2",
                    _ => "",
                }
                .to_string()
            }
        };
        let (same, count) = edits(&original, typed("1975")).unwrap();
        assert_eq!(count, 0);
        assert!(same.name.is_none() && same.album_artists.is_none());
        let (cleared, count) = edits(&original, typed("")).unwrap();
        assert_eq!((cleared.year, count), (Some(None), 1));
        assert!(edits(&original, typed("0")).is_err());
    }
}
