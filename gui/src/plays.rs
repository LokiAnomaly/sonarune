//! The play history Sonarune records itself: a list by day.

use chrono::{Local, NaiveDate, TimeZone};
use slint::{Model, ModelRc, VecModel};
use sonarune_core::api::types::TrackDto;
use sonarune_core::commands_library as library;
use sonarune_core::history::HistoryEntry;

use crate::backend::core;
use crate::convert;
use crate::i18n::{self, t};
use crate::pages::Route;
use crate::ui::{spawn, Ui};
use crate::{Section, Track};

pub const PAGE: u32 = 100;

pub struct Day {
    pub title: String,
    pub tracks: Vec<TrackDto>,
    /// The time of day of each play.
    pub times: Vec<String>,
    /// The history row of each play.
    pub ids: Vec<i64>,
}

fn day_title(day: NaiveDate, today: NaiveDate) -> String {
    if day == today {
        t("history_today")
    } else if Some(day) == today.pred_opt() {
        t("history_yesterday")
    } else if i18n::german() {
        day.format("%d.%m.%Y").to_string()
    } else {
        day.format("%-d %b %Y").to_string()
    }
}

/// The entry as a track: enough for the row and its menu.
fn track(entry: &HistoryEntry) -> TrackDto {
    let t = &entry.track;
    TrackDto {
        id: t.item_id.clone(),
        name: t.name.clone(),
        artist: t.artist.clone(),
        album: t.album.clone(),
        album_id: t.album_id.clone(),
        album_artist: t.album_artist.clone(),
        artists: t.artists.clone(),
        duration_ms: t.duration_ms,
        image_item_id: t.image_item_id.clone(),
        image_tag: t.image_tag.clone(),
        ..TrackDto::default()
    }
}

/// Entries, newest first, in days of local time.
pub fn days(entries: &[HistoryEntry]) -> Vec<Day> {
    let today = Local::now().date_naive();
    let mut days: Vec<Day> = Vec::new();
    for entry in entries {
        let Some(at) = Local.timestamp_millis_opt(entry.played_at).earliest() else {
            continue;
        };
        let title = day_title(at.date_naive(), today);
        if days.last().is_none_or(|d| d.title != title) {
            days.push(Day {
                title,
                tracks: Vec::new(),
                times: Vec::new(),
                ids: Vec::new(),
            });
        }
        if let Some(day) = days.last_mut() {
            day.tracks.push(track(entry));
            day.times.push(at.format("%H:%M").to_string());
            day.ids.push(entry.id);
        }
    }
    days
}

/// The rows of a day, showing when each was played.
pub fn rows(day: &Day) -> Vec<Track> {
    day.tracks
        .iter()
        .zip(&day.times)
        .map(|(track, time)| Track {
            duration: time.into(),
            ..convert::track(track)
        })
        .collect()
}

impl Ui {
    /// Append the next older entries without rebuilding what is shown.
    pub fn history_more(&self) {
        let Some(before) = self
            .history_ids
            .borrow()
            .last()
            .and_then(|d| d.last().copied())
        else {
            return;
        };
        if self.paging.replace(true) {
            return;
        }
        let generation = self.generation.get();
        spawn(
            library::history_page(&core().state, Some(before), PAGE),
            move |ui, result| {
                if ui.generation.get() != generation {
                    return;
                }
                ui.paging.set(false);
                let entries = match result {
                    Ok(entries) => entries,
                    Err(e) => return ui.fail(&e),
                };
                if (entries.len() as u32) < PAGE {
                    ui.drop_action("more");
                }
                for day in days(&entries) {
                    ui.append_day(day);
                }
            },
        );
    }

    fn append_day(&self, day: Day) {
        let count = self.sections.row_count();
        let last = count.checked_sub(1).and_then(|i| self.sections.row_data(i));
        match last {
            Some(section) if section.title == day.title.as_str() => {
                if let Some(model) = section.tracks.as_any().downcast_ref::<VecModel<Track>>() {
                    for row in rows(&day) {
                        model.push(row);
                    }
                }
                if let Some(tracks) = self.page_tracks.borrow_mut().last_mut() {
                    tracks.extend(day.tracks);
                }
                if let Some(ids) = self.history_ids.borrow_mut().last_mut() {
                    ids.extend(day.ids);
                }
            }
            _ => {
                let shown = std::rc::Rc::new(VecModel::from(rows(&day)));
                self.sections.push(Section {
                    title: day.title.as_str().into(),
                    cards: ModelRc::default(),
                    tracks: ModelRc::from(shown),
                });
                self.page_tracks.borrow_mut().push(day.tracks);
                self.history_ids.borrow_mut().push(day.ids);
            }
        }
    }

    pub fn forget_plays(&self, targets: &[(usize, usize)]) {
        let ids: Vec<i64> = {
            let history = self.history_ids.borrow();
            targets
                .iter()
                .filter_map(|&(s, r)| history.get(s)?.get(r).copied())
                .collect()
        };
        let state = &core().state;
        let work = async move {
            for id in ids {
                library::history_delete(state, id).await?;
            }
            Ok(())
        };
        spawn(work, |ui, result| {
            ui.check(result);
            if ui.route() == Route::History {
                ui.load();
            }
        });
    }

    pub fn clear_history(&self) {
        self.confirm(
            t("history_clear_title"),
            t("history_clear_body"),
            t("history_clear_action"),
            |_| {
                spawn(library::history_clear(&core().state), |ui, result| {
                    match result {
                        Ok(_) => ui.toast(&t("history_cleared")),
                        Err(e) => ui.fail(&e),
                    }
                    if ui.route() == Route::History {
                        ui.load();
                    }
                });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};
    use sonarune_core::history::{HistoryEntry, HistoryTrack};

    use super::days;

    #[test]
    fn plays_are_grouped_by_local_day() {
        let entry = |id, day, hour| HistoryEntry {
            id,
            played_at: Local
                .with_ymd_and_hms(2020, 3, day, hour, 0, 0)
                .unwrap()
                .timestamp_millis(),
            listened_ms: 0,
            track: serde_json::from_str::<HistoryTrack>(
                r#"{"itemId":"a","name":"A","artist":"B","album":"C"}"#,
            )
            .unwrap(),
        };
        let days = days(&[entry(3, 2, 9), entry(2, 1, 23), entry(1, 1, 8)]);
        assert_eq!(days.len(), 2);
        assert_eq!(days[1].ids, [2, 1]);
        assert_eq!(days[1].times, ["23:00", "08:00"]);
    }
}
