//! Which rows of the page are picked, as (section, row).

use slint::{Model, ModelRc};
use sonarune_core::api::types::TrackDto;

use crate::i18n::tf;
use crate::ui::Ui;
use crate::Track;

impl Ui {
    /// The model behind a section's rows.
    pub fn rows_of(&self, section: usize) -> Option<ModelRc<Track>> {
        if self.window().get_page().layout == "tracks" {
            Some(ModelRc::from(self.tracks.clone()))
        } else {
            self.sections.row_data(section).map(|s| s.tracks)
        }
    }

    pub fn track_at(&self, section: usize, row: usize) -> Option<TrackDto> {
        self.page_tracks.borrow().get(section)?.get(row).cloned()
    }

    fn mark(&self, section: usize, row: usize, selected: bool) {
        let Some(model) = self.rows_of(section) else {
            return;
        };
        if let Some(mut track) = model.row_data(row) {
            if track.selected != selected {
                track.selected = selected;
                model.set_row_data(row, track);
            }
        }
    }

    fn selection_changed(&self) {
        let count = self.selection.borrow().len();
        let window = self.window();
        window.set_selection_count(count as i32);
        window.set_selection_label(
            tf(
                "playlist_transfer_selected",
                &[("count", &count.to_string())],
            )
            .into(),
        );
    }

    /// Ctrl toggles one row; Shift takes everything from the last one.
    pub fn select(&self, section: usize, row: usize, range: bool) {
        let anchor = self.anchor.get().filter(|a| range && a.0 == section);
        match anchor {
            Some((_, from)) => {
                for i in from.min(row)..=from.max(row) {
                    self.selection.borrow_mut().insert((section, i));
                    self.mark(section, i, true);
                }
            }
            None => {
                let added = self.selection.borrow_mut().insert((section, row));
                if !added {
                    self.selection.borrow_mut().remove(&(section, row));
                }
                self.mark(section, row, added);
                self.anchor.set(Some((section, row)));
            }
        }
        self.selection_changed();
    }

    pub fn clear_selection(&self) {
        let picked = std::mem::take(&mut *self.selection.borrow_mut());
        for (section, row) in picked {
            self.mark(section, row, false);
        }
        self.anchor.set(None);
        self.selection_changed();
    }

    /// What an action on this row is about: the whole selection when the row is
    /// part of it, otherwise the row alone.
    pub fn targets(&self, section: usize, row: usize) -> Vec<(usize, usize)> {
        let selection = self.selection.borrow();
        if selection.contains(&(section, row)) {
            selection.iter().copied().collect()
        } else {
            vec![(section, row)]
        }
    }

    pub fn tracks_at(&self, rows: &[(usize, usize)]) -> Vec<TrackDto> {
        rows.iter()
            .filter_map(|&(section, row)| self.track_at(section, row))
            .collect()
    }
}
