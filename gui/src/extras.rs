//! The settings around the app rather than the music: ListenBrainz, the
//! trusted certificates, the settings file and the diagnostic bundle.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use slint::{ModelRc, SharedString, VecModel};
use sonarune_core::commands;
use sonarune_core::error::AppError;
use sonarune_core::store::TrustedCert;

use crate::backend::core;
use crate::i18n::{self, plural, t, tf};
use crate::overlay::{answer, text_row};
use crate::pages::Route;
use crate::ui::{spawn, Ui};
use crate::Setting;

/// Far above what an export holds; a picked video must not be read in.
const IMPORT_LIMIT: u64 = 256 * 1024;
const EXPORT_PREFIX: &str = "sonarune-settings";

fn downloads() -> PathBuf {
    dirs::download_dir().unwrap_or_else(|| {
        crate::backend::directories()
            .map(|d| d.0)
            .unwrap_or_else(|_| std::env::temp_dir())
    })
}

fn line(kind: &str, key: String, label: String, detail: String) -> Setting {
    Setting {
        kind: kind.into(),
        key: key.into(),
        label: label.into(),
        detail: detail.into(),
        ..Setting::default()
    }
}

/// A row with one button for each caption.
fn buttons(key: &str, label: String, detail: String, captions: Vec<String>) -> Setting {
    let captions: Vec<SharedString> = captions.into_iter().map(Into::into).collect();
    Setting {
        options: ModelRc::new(VecModel::from(captions)),
        ..line("keys", key.into(), label, detail)
    }
}

fn pinned_on(millis: Option<u64>) -> String {
    let date = millis
        .and_then(|ms| i64::try_from(ms).ok())
        .and_then(DateTime::from_timestamp_millis)
        .map(|utc| utc.with_timezone(&Local));
    match date {
        Some(date) => {
            let form = if i18n::german() {
                "%d.%m.%Y, %H:%M"
            } else {
                "%b %-d, %Y, %H:%M"
            };
            tf(
                "settings_trusted_certs_pinned_on",
                &[("date", &date.format(form).to_string())],
            )
        }
        None => t("settings_trusted_certs_pinned_unknown"),
    }
}

/// `server` is the one signed in to.
pub fn rows(token_saved: bool, certs: &[TrustedCert], server: &str) -> Vec<Setting> {
    let header = |key: &str, hint: String| line("header", String::new(), t(key), hint);
    let mut token = vec![t("settings_listenbrainz_enter")];
    if token_saved {
        token.push(t("settings_listenbrainz_remove"));
    }
    let mut rows = vec![
        header("settings_scrobbling", String::new()),
        buttons(
            "listenbrainz",
            t("settings_listenbrainz_token"),
            t(if token_saved {
                "settings_listenbrainz_saved"
            } else {
                "settings_listenbrainz_hint"
            }),
            token,
        ),
        header("settings_trusted_certs", t("settings_trusted_certs_hint")),
    ];
    if certs.is_empty() {
        let none = t("settings_trusted_certs_empty");
        rows.push(line("info", String::new(), none, String::new()));
    }
    for cert in certs {
        let mut name = cert.server_url.clone();
        if cert.server_url == server {
            name = format!("{name} · {}", t("settings_trusted_certs_active"));
        }
        // The row is found again by both values, not by its position.
        rows.push(buttons(
            &format!("cert:{}\n{}", cert.fingerprint, cert.server_url),
            name,
            format!("{}\n{}", cert.fingerprint, pinned_on(cert.pinned_at)),
            vec![t("settings_trusted_certs_forget")],
        ));
    }
    rows.push(header("settings_backup", String::new()));
    rows.push(buttons(
        "backup",
        t("settings_title"),
        String::new(),
        vec![t("settings_export"), t("settings_import")],
    ));
    rows.push(buttons(
        "diagnostics",
        t("settings_diagnostics"),
        t("settings_diagnostics_hint"),
        vec![t("settings_diagnostics_export")],
    ));
    rows
}

/// The newest export in the downloads folder.
#[cfg(not(windows))]
fn latest_export(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(EXPORT_PREFIX) && name.ends_with(".json")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|found| found.1)
}

fn read_export(path: &Path) -> Result<String, String> {
    let io = |e: std::io::Error| e.to_string();
    let file = File::open(path).map_err(io)?;
    if !file.metadata().map_err(io)?.is_file() {
        return Err(t("error_not_settings_export"));
    }
    let mut json = String::new();
    file.take(IMPORT_LIMIT + 1)
        .read_to_string(&mut json)
        .map_err(io)?;
    if json.len() as u64 > IMPORT_LIMIT {
        return Err(t("settings_import_too_large"));
    }
    Ok(json)
}

impl Ui {
    /// The buttons of the rows above. `false` for any other key.
    pub fn extras_setting(&self, key: &str, button: f32) -> bool {
        let first = button < 0.5;
        match key {
            "listenbrainz" if first => self.enter_token(),
            "listenbrainz" => self.confirm(
                t("settings_listenbrainz_remove_title"),
                t("settings_listenbrainz_remove_confirm"),
                t("settings_listenbrainz_remove"),
                |ui| ui.save_token(String::new()),
            ),
            "backup" if first => self.export_settings(),
            "backup" => self.import_settings(),
            "diagnostics" => self.export_diagnostics(),
            _ => {
                let Some((fingerprint, server)) =
                    key.strip_prefix("cert:").and_then(|k| k.split_once('\n'))
                else {
                    return false;
                };
                self.forget_certificate(server.to_string(), fingerprint.to_string());
            }
        }
        true
    }

    fn reload_settings(&self) {
        if matches!(self.route(), Route::Settings) {
            self.load_settings();
        }
    }

    fn enter_token(&self) {
        let mut row = text_row("token", String::new(), String::new());
        row.kind = "password".into();
        self.form(
            t("settings_listenbrainz_token"),
            t("settings_listenbrainz_hint"),
            t("settings_save"),
            vec![row],
            |ui, rows| {
                let token = answer(&rows, "token").map(|r| r.value.trim().to_string());
                // An empty field never removes a saved token.
                if let Some(token) = token.filter(|t| !t.is_empty()) {
                    ui.save_token(token);
                }
            },
        );
    }

    /// An empty token removes the saved one.
    fn save_token(&self, token: String) {
        let state = &core().state;
        let work = async move {
            let mut settings = commands::get_extras_settings(state).await?;
            settings.listenbrainz_token = Some(token);
            commands::set_extras_settings(state, settings).await
        };
        spawn(work, |ui, result| {
            ui.check(result);
            ui.reload_settings();
        });
    }

    fn forget_certificate(&self, server: String, fingerprint: String) {
        let state = &core().state;
        let active = state
            .store
            .get(sonarune_core::store::keys::SERVER_URL)
            .is_some_and(|url| url == server);
        let body = if active {
            "settings_trusted_certs_forget_active_body"
        } else {
            "settings_trusted_certs_forget_body"
        };
        let confirm = if active {
            "settings_trusted_certs_forget_active_confirm"
        } else {
            "settings_trusted_certs_forget"
        };
        self.danger_form(
            t("settings_trusted_certs_forget_title"),
            tf(body, &[("server", &server)]),
            t(confirm),
            Vec::new(),
            move |_, _| {
                let work = commands::forget_trusted_certificate(state, server, fingerprint);
                spawn(work, move |ui, result| match result {
                    // The running session still trusts the certificate.
                    Ok(()) if active => ui.sign_out(),
                    result => {
                        ui.check(result);
                        ui.reload_settings();
                    }
                });
            },
        );
    }

    /// Say where an export went, and offer to show it there.
    fn saved(&self, path: String) {
        let name = Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        self.confirm(
            tf("settings_diagnostics_exported", &[("name", &name)]),
            path.clone(),
            t("settings_show_in_folder"),
            move |_| {
                let work = commands::reveal_path(downloads(), path);
                spawn(work, |ui, result| ui.check(result));
            },
        );
    }

    fn export_settings(&self) {
        let work = commands::save_settings_export(downloads(), &core().state);
        spawn(work, |ui, result| match result {
            Ok(path) => ui.saved(path),
            Err(e) => ui.fail(&e),
        });
    }

    fn export_diagnostics(&self) {
        let core = core();
        let work = commands::export_diagnostics(
            downloads(),
            "none (Slint interface)",
            &core.state,
            &core.covers,
        );
        spawn(work, |ui, result| match result {
            Ok(path) => ui.saved(path),
            Err(e) => ui.fail(&e),
        });
    }

    #[cfg(windows)]
    fn import_settings(&self) {
        use slint::ComponentHandle;
        let window = self.window();
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(format!("{EXPORT_PREFIX}.json"))
            .set_directory(downloads())
            .set_parent(&window.window().window_handle());
        let picked = slint::spawn_local(async move {
            if let Some(file) = dialog.pick_file().await {
                crate::ui::ui().import_file(file.path());
            }
        });
        if let Err(e) = picked {
            tracing::warn!("cannot open the file dialog: {e}");
        }
    }

    /// No native file dialog outside Windows: ask for the path.
    #[cfg(not(windows))]
    fn import_settings(&self) {
        let newest = latest_export(&downloads())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.prompt(
            t("settings_import_path"),
            newest,
            t("settings_import"),
            |ui, path| ui.import_file(Path::new(&path)),
        );
    }

    fn import_file(&self, path: &Path) {
        let json = match read_export(path) {
            Ok(json) => json,
            Err(e) => return self.toast(&tf("error_generic", &[("message", &e)])),
        };
        let core = core();
        let work = commands::import_settings(&core.state, &core.covers, json);
        spawn(work, |ui, result: Result<Vec<String>, AppError>| {
            match result {
                Ok(keys) => ui.toast(&plural("settings_imported", keys.len())),
                Err(e) => ui.fail(&e),
            }
            // Also after a failure part of it may have arrived.
            ui.reload_settings();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{read_export, IMPORT_LIMIT};

    #[test]
    fn a_huge_file_is_not_an_export() {
        let dir = std::env::temp_dir().join(format!("sonarune-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("export.json");
        std::fs::write(&file, "{}").unwrap();
        assert_eq!(read_export(&file).unwrap(), "{}");
        std::fs::write(&file, vec![b' '; IMPORT_LIMIT as usize + 1]).unwrap();
        assert!(read_export(&file).is_err());
        assert!(read_export(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
