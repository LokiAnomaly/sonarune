//! The sidebar's line about the library watcher: when it last reached the
//! server, as the WebView app's `SyncStatus`.

use std::time::Instant;

use sonarune_core::commands;

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::ui::{spawn, Ui};

#[derive(Default, Clone, Copy)]
pub struct Sync {
    /// The last time the server answered.
    at: Option<Instant>,
    failed: bool,
    /// Asked for by hand; the routine checks stay silent.
    asking: bool,
}

/// The message and its count, for a check that last succeeded `minutes` ago.
fn age(minutes: u64) -> (&'static str, u64) {
    match minutes {
        0 => ("sync_now", 0),
        1..=59 => ("sync_minutes", minutes),
        _ => ("sync_hours", minutes / 60),
    }
}

impl Ui {
    pub fn show_sync(&self) {
        let sync = self.sync.get();
        let label = if sync.asking {
            t("sync_syncing")
        } else if sync.failed {
            t("sync_failed")
        } else if let Some(at) = sync.at {
            let (key, count) = age(at.elapsed().as_secs() / 60);
            tf(key, &[("count", &count.to_string())])
        } else {
            t("sync_never")
        };
        let window = self.window();
        window.set_sync_label(label.into());
        window.set_sync_problem(sync.failed);
    }

    /// The watcher's state: `checking`, `idle` or `error`.
    pub fn library_sync(&self, state: &str) {
        let mut sync = self.sync.get();
        match state {
            "idle" => {
                sync.at = Some(Instant::now());
                sync.failed = false;
            }
            "error" => sync.failed = true,
            _ => return,
        }
        sync.asking = false;
        self.sync.set(sync);
        self.show_sync();
    }

    pub fn sync_now(&self) {
        let mut sync = self.sync.get();
        sync.asking = true;
        self.sync.set(sync);
        self.show_sync();
        spawn(commands::check_library_now(&core().state), |ui, result| {
            if let Err(e) = result {
                ui.fail(&e);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::age;

    #[test]
    fn the_age_is_told_in_the_largest_fitting_unit() {
        assert_eq!(age(0), ("sync_now", 0));
        assert_eq!(age(59), ("sync_minutes", 59));
        assert_eq!(age(150), ("sync_hours", 2));
    }
}
