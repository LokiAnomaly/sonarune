//! Sonic radio and sonic path: queues built from how tracks sound.

use sonarune_core::commands_sonic as sonic;
use sonarune_core::error::AppResult;

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::ui::{spawn, Ui};

/// Tracks between the two ends of a path, as the WebView app uses.
const PATH_STEPS: u32 = 10;

impl Ui {
    /// The core words its refusals as markers for the UI to translate.
    fn sonic_result(&self, result: AppResult<()>, path: bool) {
        let Err(e) = result else { return };
        let text = e.to_string();
        let key = if text.contains("sonic:not-analysed") {
            "sonic_not_analysed"
        } else if text.contains("sonic:no-sound") && path {
            "sonic_path_no_sound"
        } else if text.contains("sonic:no-sound") {
            "sonic_no_sound"
        } else if text.contains("sonic:too-few") {
            "sonic_too_few"
        } else {
            return self.fail(&e);
        };
        self.toast(&t(key));
    }

    pub fn sonic_radio(&self, id: String) {
        spawn(sonic::sonic_radio(&core().state, id), |ui, result| {
            ui.sonic_result(result, false);
        });
    }

    /// The first end of a path; the second is picked from a track's menu.
    pub fn sonic_path_from(&self, id: String, name: String) {
        self.toast(&tf("sonic_path_pick_target", &[("name", &name)]));
        *self.path_from.borrow_mut() = Some((id, name));
    }

    pub fn sonic_path_to(&self, id: String) {
        let Some((from, _)) = self.path_from.borrow_mut().take() else {
            return;
        };
        spawn(
            sonic::sonic_path(&core().state, from, id, PATH_STEPS),
            |ui, result| ui.sonic_result(result, true),
        );
    }
}
