//! The sidebar's line about the library watcher: when it last reached the
//! server, as the WebView app's `SyncStatus`.

use std::time::Instant;

use sonarune_core::commands;
use sonarune_core::store::keys;

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::ui::{spawn, Ui};
use crate::SyncStatus;

#[derive(Default, Clone, Copy)]
pub struct Sync {
    /// The last time the server answered.
    at: Option<Instant>,
    failed: bool,
    /// Asked for by hand; the routine checks stay silent.
    asking: bool,
    /// The server was asked and did not answer.
    offline: bool,
    /// It answered with a certificate the session does not trust.
    untrusted: bool,
    pinging: bool,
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
        let synced = if let Some(at) = sync.at {
            let (key, count) = age(at.elapsed().as_secs() / 60);
            tf(key, &[("count", &count.to_string())])
        } else {
            t("sync_never")
        };
        let server = t(if sync.untrusted {
            "sync_certificate"
        } else if sync.offline {
            "sync_offline"
        } else {
            "sync_connected"
        });
        let busy = sync.asking || sync.pinging;
        let label = if busy {
            t("sync_syncing")
        } else if sync.offline {
            server.clone()
        } else if sync.failed {
            t("sync_failed")
        } else {
            synced.clone()
        };
        let window = self.window();
        window.set_sync_label(label.into());
        window.set_sync_problem(sync.offline || sync.failed);
        let store = &core().state.store;
        window.set_sync_status(SyncStatus {
            server: if sync.pinging {
                t("sync_syncing").into()
            } else {
                server.into()
            },
            url: store.get(keys::SERVER_URL).unwrap_or_default().into(),
            user: store.get(keys::USERNAME).unwrap_or_default().into(),
            library: synced.into(),
            failed: if sync.failed {
                t("sync_failed").into()
            } else {
                Default::default()
            },
            offline: sync.offline,
            busy,
        });
    }

    /// Ask the server whether it is there, then have the watcher compare the
    /// library.
    pub fn check_server(&self) {
        let mut sync = self.sync.get();
        if sync.pinging {
            return;
        }
        sync.pinging = true;
        self.sync.set(sync);
        self.show_sync();
        spawn(commands::check_server(&core().state), |ui, result| {
            let mut sync = ui.sync.get();
            sync.pinging = false;
            sync.offline = !matches!(&result, Ok(check) if check.online);
            sync.untrusted = matches!(&result, Ok(check) if check.untrusted_certificate.is_some());
            ui.sync.set(sync);
            if sync.offline {
                ui.show_sync();
            } else {
                ui.sync_library_now();
            }
        });
    }

    /// The watcher's state: `checking`, `idle` or `error`.
    pub fn library_sync(&self, state: &str) {
        let mut sync = self.sync.get();
        match state {
            "idle" => {
                sync.at = Some(Instant::now());
                sync.failed = false;
                // The watcher reached it.
                sync.offline = false;
                sync.untrusted = false;
            }
            "error" => sync.failed = true,
            _ => return,
        }
        sync.asking = false;
        self.sync.set(sync);
        self.show_sync();
    }

    /// "Sync now": the server first, so an unreachable one is named.
    pub fn sync_now(&self) {
        self.check_server();
    }

    fn sync_library_now(&self) {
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
