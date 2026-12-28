//! Smart views: saved library filters, kept per server and account like the
//! WebView app's `lib/smartViews.ts`.

use sonarune_core::api::types::{GenreDto, PlayedFilter, SmartFilter};
use sonarune_core::commands_discover as discover;
use sonarune_core::error::AppResult;

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::overlay::{answer, choice_row, text_row, toggle_row};
use crate::pages::{account_key, Route};
use crate::ui::{run, spawn, Ui};
use crate::FormRow;

const KEY: &str = "slint.smart_views";
/// The backend's bounds (`validate_smart_filter`).
const YEAR_SPAN_MAX: i32 = 300;

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub id: String,
    pub name: String,
    pub filter: SmartFilter,
}

/// Stored as (id, name, filter); anything unreadable counts as none.
pub fn load() -> Vec<View> {
    let stored: Vec<(String, String, SmartFilter)> = core()
        .state
        .store
        .get(&account_key(KEY))
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    stored
        .into_iter()
        .map(|(id, name, filter)| View { id, name, filter })
        .collect()
}

pub fn find(id: &str) -> Option<View> {
    load().into_iter().find(|v| v.id == id)
}

fn save(views: &[View]) -> AppResult<()> {
    let stored: Vec<(&str, &str, &SmartFilter)> = views
        .iter()
        .map(|v| (&*v.id, &*v.name, &v.filter))
        .collect();
    let json = serde_json::to_string(&stored).unwrap_or_else(|_| "[]".into());
    core().state.store.set(&account_key(KEY), &json)
}

fn new_id(views: &[View]) -> String {
    let next = views
        .iter()
        .filter_map(|v| v.id.parse::<u64>().ok())
        .max()
        .map_or(1, |max| max + 1);
    next.to_string()
}

/// The editor's text fields.
#[derive(Debug, Default, Clone)]
struct Typed {
    year_from: String,
    year_to: String,
    min_plays: String,
    added_since: String,
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |part: &str, len: usize| {
        (part.len() == len && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    matches!(parts[..], [y, m, d]
        if number(y, 4).is_some()
            && matches!(number(m, 2), Some(1..=12))
            && matches!(number(d, 2), Some(1..=31)))
}

/// The filter the fields describe, or the message key of what is wrong.
fn parse(typed: &Typed) -> Result<SmartFilter, &'static str> {
    let year = |text: &str| -> Result<Option<i32>, &'static str> {
        match text.trim() {
            "" => Ok(None),
            text => match text.parse::<i32>() {
                Ok(year @ 1..=9999) => Ok(Some(year)),
                _ => Err("smart_year_out_of_range"),
            },
        }
    };
    let year_from = year(&typed.year_from)?;
    let year_to = year(&typed.year_to)?;
    if let (Some(from), Some(to)) = (year_from, year_to) {
        if from > to {
            return Err("smart_year_invalid");
        }
        if to - from > YEAR_SPAN_MAX {
            return Err("smart_year_span");
        }
    }
    let added = typed.added_since.trim();
    Ok(SmartFilter {
        year_from,
        year_to,
        min_play_count: typed
            .min_plays
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|n| *n >= 0),
        added_since: is_date(added).then(|| added.to_string()),
        ..SmartFilter::default()
    })
}

impl Ui {
    /// The editor, for a new view or the one with `id`.
    pub fn edit_smart_view(&self, id: Option<String>) {
        spawn(discover::get_genres(&core().state), move |ui, result| {
            let genres = result.unwrap_or_default();
            let view = id.and_then(|id| find(&id));
            let filter = view.as_ref().map(|v| v.filter.clone()).unwrap_or_default();
            let number = |n: Option<i32>| n.map(|n| n.to_string()).unwrap_or_default();
            let typed = Typed {
                year_from: number(filter.year_from),
                year_to: number(filter.year_to),
                min_plays: number(filter.min_play_count),
                added_since: filter.added_since.clone().unwrap_or_default(),
            };
            ui.smart_form(view, filter, typed, genres);
        });
    }

    fn smart_form(
        &self,
        view: Option<View>,
        filter: SmartFilter,
        typed: Typed,
        genres: Vec<GenreDto>,
    ) {
        let name = view.as_ref().map(|v| v.name.clone()).unwrap_or_default();
        let played = match filter.played {
            PlayedFilter::All => 0,
            PlayedFilter::Played => 1,
            PlayedFilter::Unplayed => 2,
        };
        let mut rows: Vec<FormRow> = vec![
            text_row("name", t("smart_name_label"), name),
            text_row("from", t("smart_year_from"), typed.year_from.clone()),
            text_row("to", t("smart_year_to"), typed.year_to.clone()),
            choice_row(
                "played",
                t("smart_played"),
                vec![
                    t("smart_played_all"),
                    t("smart_played_yes"),
                    t("smart_played_no"),
                ],
                played,
            ),
            text_row("plays", t("smart_min_play_count"), typed.min_plays.clone()),
            text_row(
                "added",
                format!("{} (YYYY-MM-DD)", t("smart_added_since")),
                typed.added_since.clone(),
            ),
            toggle_row("favorites", t("smart_favorites_only"), filter.favorite_only),
        ];
        rows.extend(genres.iter().map(|genre| {
            let on = filter.genre_ids.contains(&genre.id);
            toggle_row(
                &format!("genre:{}", genre.id),
                format!("{}: {}", t("nav_genres"), genre.name),
                on,
            )
        }));
        let title = if view.is_some() {
            t("smart_filters_title")
        } else {
            t("smart_new")
        };
        self.form(
            title,
            String::new(),
            t("smart_save"),
            rows,
            move |ui, rows| ui.smart_save(view, rows, genres),
        );
    }

    fn smart_save(&self, view: Option<View>, rows: Vec<FormRow>, genres: Vec<GenreDto>) {
        let text = |key: &str| {
            answer(&rows, key)
                .map(|r| r.value.trim().to_string())
                .unwrap_or_default()
        };
        let typed = Typed {
            year_from: text("from"),
            year_to: text("to"),
            min_plays: text("plays"),
            added_since: text("added"),
        };
        let mut chosen: Vec<String> = rows
            .iter()
            .filter(|r| r.on)
            .filter_map(|r| r.key.strip_prefix("genre:").map(String::from))
            .collect();
        // Genres that are gone from the list stay in the view.
        if let Some(view) = &view {
            let listed = |id: &String| genres.iter().any(|g| &g.id == id);
            chosen.extend(view.filter.genre_ids.iter().filter(|i| !listed(i)).cloned());
        }
        let played = match answer(&rows, "played").map(|r| r.index) {
            Some(1) => PlayedFilter::Played,
            Some(2) => PlayedFilter::Unplayed,
            _ => PlayedFilter::All,
        };
        let favorite_only = answer(&rows, "favorites").is_some_and(|r| r.on);
        let filter = |base: SmartFilter| SmartFilter {
            genre_ids: chosen.clone(),
            played,
            favorite_only,
            ..base
        };
        let name = text("name");
        let parsed = parse(&typed);
        let added_wrong = !typed.added_since.is_empty() && !is_date(&typed.added_since);
        let problem = match &parsed {
            _ if name.is_empty() => Some("smart_name_label"),
            Err(key) => Some(*key),
            Ok(_) if added_wrong => Some("smart_added_since"),
            Ok(_) => None,
        };
        let parsed = match (problem, parsed) {
            (None, Ok(parsed)) => filter(parsed),
            (problem, _) => {
                // Back to the form with what was typed.
                self.toast(&t(problem.unwrap_or("smart_name_label")));
                let kept = view.map(|v| View { name, ..v });
                let shown = filter(SmartFilter::default());
                return self.smart_form(kept, shown, typed, genres);
            }
        };
        let mut views = load();
        let id = match view.filter(|v| !v.id.is_empty()) {
            Some(view) => view.id,
            None => new_id(&views),
        };
        let saved = View {
            id: id.clone(),
            name: name.clone(),
            filter: parsed,
        };
        match views.iter().position(|v| v.id == id) {
            Some(at) => views[at] = saved,
            None => views.push(saved),
        }
        self.check(save(&views));
        self.toast(&tf("smart_saved", &[("name", &name)]));
        match self.route() {
            Route::SmartView(open) if open == id => self.load(),
            _ => self.navigate(Route::SmartView(id)),
        }
    }

    pub fn delete_smart_view(&self, id: String) {
        let Some(view) = find(&id) else { return };
        self.confirm(
            t("smart_delete_title"),
            tf("smart_delete_body", &[("name", &view.name)]),
            t("smart_delete_action"),
            move |ui| {
                let mut views = load();
                views.retain(|v| v.id != id);
                ui.check(save(&views));
                ui.navigate(Route::SmartViews);
            },
        );
    }

    pub fn smart_command(&self, action: &str, id: String) {
        let Some(view) = find(&id) else { return };
        let state = &core().state;
        match action {
            "play" => run(discover::play_smart_view(state, view.filter, false)),
            "shuffle" => run(discover::play_smart_view(state, view.filter, true)),
            "edit" => self.edit_smart_view(Some(id)),
            "delete" => self.delete_smart_view(id),
            "materialize" => {
                let name = view.name.clone();
                spawn(
                    discover::materialize_smart_view(state, view.name, view.filter),
                    move |ui, result| match result {
                        Ok(_) => {
                            ui.toast(&tf("smart_materialized", &[("name", &name)]));
                            ui.load_playlists();
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_date, parse, Typed};

    #[test]
    fn the_editor_rejects_what_the_server_would() {
        let typed = |from: &str, to: &str| Typed {
            year_from: from.into(),
            year_to: to.into(),
            ..Typed::default()
        };
        assert!(parse(&typed("", "")).is_ok());
        assert_eq!(parse(&typed("1990", "1999")).unwrap().year_to, Some(1999));
        assert_eq!(parse(&typed("2000", "1990")), Err("smart_year_invalid"));
        assert_eq!(parse(&typed("1", "400")), Err("smart_year_span"));
        assert_eq!(parse(&typed("19x0", "")), Err("smart_year_out_of_range"));
        assert!(is_date("2026-02-01"));
        for wrong in ["2026-2-1", "2026-13-01", "01-02-2026", "soon"] {
            assert!(!is_date(wrong), "{wrong}");
        }
    }
}
