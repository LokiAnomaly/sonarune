//! The settings page: a list of rows built from the core's settings, and what a
//! change to one of them does.

use slint::{Model, ModelRc, SharedString, VecModel};
use sonarune_core::cache::CacheInfo;
use sonarune_core::commands;
use sonarune_core::commands_sonic;
use sonarune_core::desktop::{CloseBehavior, DesktopSettings};
use sonarune_core::error::AppResult;
use sonarune_core::lyrics_online::LyricsSettings;
use sonarune_core::player::{
    AutoDjSeedMode, CrossfadeMode, DspParams, ExtrasSettings, PlaybackSettings,
};
use sonarune_core::sonic_scan::ScanStatus;
use sonarune_core::store::TrustedCert;

use crate::backend::core;
use crate::eq;
use crate::i18n::{self, t, tf};
use crate::pages::Route;
use crate::ui::{spawn, Ui};
use crate::Setting;

pub const LANGUAGE_KEY: &str = "slint.language";
const SEEDS: [(AutoDjSeedMode, &str); 6] = [
    (AutoDjSeedMode::Track, "settings_autodj_seed_track"),
    (AutoDjSeedMode::Artist, "settings_autodj_seed_artist"),
    (AutoDjSeedMode::Genre, "settings_autodj_seed_genre"),
    (AutoDjSeedMode::Album, "settings_autodj_seed_album"),
    (AutoDjSeedMode::Playlist, "settings_autodj_seed_playlist"),
    (AutoDjSeedMode::Sonic, "settings_autodj_seed_sonic"),
];
const EQ_BANDS: [&str; 10] = [
    "31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
];

#[derive(Clone)]
struct Values {
    account: String,
    playback: PlaybackSettings,
    /// (id, name)
    devices: Vec<(String, String)>,
    dsp: DspParams,
    extras: ExtrasSettings,
    lyrics: LyricsSettings,
    desktop: DesktopSettings,
    cache: CacheInfo,
    sonic: ScanStatus,
    certs: Vec<TrustedCert>,
    server: String,
}

thread_local! {
    static VALUES: std::cell::RefCell<Option<Values>> = const { std::cell::RefCell::new(None) };
}

async fn read() -> AppResult<Values> {
    let state = &core().state;
    let account = match commands::restore_stored_session(state).await? {
        Some(session) => format!("{} @ {}", session.username, session.server_url),
        None => String::new(),
    };
    Ok(Values {
        account,
        playback: commands::get_playback_settings(state).await?,
        devices: commands::list_audio_devices()
            .await
            .devices
            .into_iter()
            .map(|d| (d.id, d.name))
            .collect(),
        dsp: commands::get_audio_settings(state).await?,
        extras: commands::get_extras_settings(state).await?,
        lyrics: commands::get_lyrics_settings(state).await?,
        desktop: commands::get_desktop_settings(state).await?,
        cache: commands::get_cache_info(&core().covers).await?,
        sonic: commands_sonic::sonic_status(state).await?,
        certs: commands::list_trusted_certificates(state).await?,
        server: state
            .store
            .get(sonarune_core::store::keys::SERVER_URL)
            .unwrap_or_default(),
    })
}

fn row(kind: &str, key: &str, label: String) -> Setting {
    Setting {
        key: key.into(),
        kind: kind.into(),
        label: label.into(),
        ..Setting::default()
    }
}

fn header(label: &str) -> Setting {
    row("header", "", t(label))
}

fn toggle(key: &str, label: &str, hint: &str, on: bool) -> Setting {
    Setting {
        detail: if hint.is_empty() {
            SharedString::default()
        } else {
            t(hint).into()
        },
        value: f32::from(u8::from(on)),
        ..row("toggle", key, t(label))
    }
}

fn slider(key: &str, label: String, value: f32, min: f32, max: f32, display: String) -> Setting {
    Setting {
        value,
        min,
        max,
        display: display.into(),
        ..row("slider", key, label)
    }
}

fn choice(key: &str, label: &str, options: Vec<String>, selected: usize) -> Setting {
    let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
    Setting {
        value: selected as f32,
        options: ModelRc::new(VecModel::from(options)),
        ..row("choice", key, t(label))
    }
}

fn button(key: &str, label: String, detail: String, caption: &str) -> Setting {
    Setting {
        detail: detail.into(),
        display: t(caption).into(),
        ..row("button", key, label)
    }
}

fn db(value: f32) -> String {
    format!("{value:+.1} dB")
}

impl Ui {
    /// The whole page: the core's settings and this interface's own.
    fn settings_rows(&self, v: &Values) -> Vec<Setting> {
        let mut rows = build(v);
        // In front of the language and the cache at the end.
        let at = rows
            .iter()
            .position(|r| r.kind == "header" && r.label == t("settings_language").as_str())
            .unwrap_or(rows.len());
        let mut own = crate::look::rows(&self.look.borrow());
        own.extend(crate::keys::rows(&self.bindings.borrow()));
        own.extend(crate::extras::rows(
            v.extras.listenbrainz_configured,
            &v.certs,
            &v.server,
        ));
        rows.splice(at..at, own);
        rows
    }
}

fn build(v: &Values) -> Vec<Setting> {
    let mut rows = vec![
        header("settings_account"),
        button(
            "sign-out",
            v.account.clone(),
            String::new(),
            "settings_sign_out",
        ),
        header("settings_playback"),
    ];
    rows.push(choice(
        "crossfade-mode",
        "settings_crossfade",
        vec![
            t("settings_crossfade_off"),
            t("settings_crossfade_smart"),
            t("settings_crossfade_always"),
        ],
        match v.playback.crossfade_mode {
            CrossfadeMode::Off => 0,
            CrossfadeMode::Smart => 1,
            CrossfadeMode::Always => 2,
        },
    ));
    if v.playback.crossfade_mode != CrossfadeMode::Off {
        rows.push(slider(
            "crossfade-seconds",
            t("settings_crossfade"),
            v.playback.crossfade_seconds,
            1.0,
            12.0,
            tf(
                "settings_crossfade_seconds",
                &[("seconds", &format!("{:.0}", v.playback.crossfade_seconds))],
            ),
        ));
        rows.push(toggle(
            "beat",
            "settings_beat_transitions",
            "",
            v.playback.beat_transitions,
        ));
    }
    let mut names = vec![t("settings_output_default")];
    names.extend(v.devices.iter().map(|d| d.1.clone()));
    let selected = v
        .playback
        .output_device
        .as_ref()
        .and_then(|id| v.devices.iter().position(|d| &d.0 == id))
        .map_or(0, |i| i + 1);
    rows.push(choice("device", "settings_output_device", names, selected));

    rows.push(header("settings_equalizer"));
    rows.push(toggle(
        "normalization",
        "settings_normalization",
        "settings_normalization_hint",
        v.dsp.normalization_enabled,
    ));
    if v.dsp.normalization_enabled {
        rows.push(toggle(
            "album-gain",
            "settings_normalization_album",
            "settings_normalization_album_hint",
            v.dsp.album_normalization,
        ));
        rows.push(slider(
            "preamp",
            t("settings_preamp"),
            v.dsp.preamp_db,
            -15.0,
            15.0,
            db(v.dsp.preamp_db),
        ));
    }
    rows.push(toggle("eq", "settings_eq_enable", "", v.dsp.eq_enabled));
    if v.dsp.eq_enabled {
        let custom = eq::custom();
        let presets = eq::all(&custom);
        let selected = eq::matching(&presets, &v.dsp.eq_gains_db);
        let mut names: Vec<String> = presets.iter().map(|p| p.name.clone()).collect();
        if selected.is_none() {
            names.push("—".into());
        }
        rows.push(choice(
            "eq-preset",
            "settings_eq_preset",
            names,
            selected.unwrap_or(presets.len()),
        ));
        rows.push(button(
            "eq-save",
            t("settings_eq_save_preset"),
            String::new(),
            "settings_save",
        ));
        if let Some(own) = selected.filter(|i| *i >= eq::BUILT_IN_COUNT) {
            rows.push(button(
                "eq-delete",
                tf("settings_eq_delete_preset", &[("name", &presets[own].name)]),
                String::new(),
                "settings_eq_delete_action",
            ));
        }
        for (band, name) in EQ_BANDS.iter().enumerate() {
            let gain = v.dsp.eq_gains_db[band];
            rows.push(slider(
                &format!("eq-{band}"),
                (*name).to_string(),
                gain,
                -12.0,
                12.0,
                db(gain),
            ));
        }
    }

    rows.push(header("settings_autodj"));
    rows.push(toggle(
        "autodj",
        "settings_autodj",
        "settings_autodj_hint",
        v.extras.auto_dj_enabled,
    ));
    if v.extras.auto_dj_enabled {
        let seeds = SEEDS.iter().map(|(_, key)| t(key)).collect();
        let seed = SEEDS
            .iter()
            .position(|(mode, _)| *mode == v.extras.auto_dj_seed_mode)
            .unwrap_or(0);
        rows.push(choice("autodj-seed", "settings_autodj_seed", seeds, seed));
        let count = |n: u32| (n as f32, n.to_string());
        let (value, shown) = count(v.extras.auto_dj_max_tracks);
        rows.push(slider(
            "autodj-length",
            t("settings_autodj_length"),
            value,
            5.0,
            100.0,
            shown,
        ));
        let (value, shown) = count(v.extras.auto_dj_recent_tracks);
        rows.push(slider(
            "autodj-recent",
            t("settings_autodj_recent"),
            value,
            1.0,
            500.0,
            shown,
        ));
    }

    rows.push(header("settings_sonic"));
    rows.push(toggle(
        "sonic-scan",
        "settings_sonic_scan",
        "settings_sonic_scan_hint",
        v.sonic.enabled,
    ));
    let progress = match v.sonic.total {
        Some(total) => tf(
            "settings_sonic_progress",
            &[
                ("analysed", &v.sonic.analysed.to_string()),
                ("total", &total.to_string()),
            ],
        ),
        None => t("settings_sonic_not_listed"),
    };
    let mut row_progress = row("info", "sonic-progress", progress);
    if let Some(name) = &v.sonic.current {
        row_progress.detail = tf("settings_sonic_current", &[("name", name)]).into();
    }
    rows.push(row_progress);

    rows.push(header("settings_history"));
    rows.push(toggle(
        "history",
        "settings_history_record",
        "settings_history_record_hint",
        v.extras.record_history,
    ));

    rows.push(header("lyrics_title"));
    rows.push(toggle(
        "lyrics-online",
        "settings_lyrics_online",
        "settings_lyrics_online_hint",
        v.lyrics.online,
    ));
    if v.lyrics.online {
        rows.push(toggle(
            "lyrics-local",
            "settings_lyrics_prefer_local",
            "settings_lyrics_prefer_local_hint",
            v.lyrics.prefer_local,
        ));
    }

    rows.push(header("settings_desktop"));
    let to_tray = v.desktop.close_behavior == CloseBehavior::Tray;
    let mut close = choice(
        "close",
        "settings_close_behavior",
        vec![t("settings_close_quit"), t("settings_close_tray")],
        usize::from(to_tray),
    );
    if to_tray {
        close.detail = t("settings_close_hint").into();
    }
    rows.push(close);
    rows.push(toggle(
        "start-minimized",
        "settings_start_minimized",
        "settings_start_minimized_hint",
        v.desktop.start_minimized,
    ));

    rows.push(header("settings_language"));
    rows.push(choice(
        "language",
        "settings_language",
        vec!["English".into(), "Deutsch".into()],
        usize::from(i18n::german()),
    ));

    rows.push(header("settings_cover_cache"));
    let size = format!("{:.1} MB", v.cache.size_bytes as f64 / (1024.0 * 1024.0));
    let count = v.cache.file_count.to_string();
    let form = if v.cache.file_count == 1 {
        "settings_cache_usage_one"
    } else {
        "settings_cache_usage_many"
    };
    rows.push(button(
        "clear-cache",
        tf(form, &[("size", &size), ("count", &count)]),
        String::new(),
        "settings_cache_clear",
    ));
    rows
}

/// Brings the shown rows up to date without rebuilding the list, so the page
/// keeps its scroll position: only rows that appeared or went away are touched.
pub fn sync(model: &VecModel<Setting>, mut rows: Vec<Setting>) {
    let old: Vec<Setting> = model.iter().collect();
    let same = |a: &Setting, b: &Setting| a.kind == b.kind && a.key == b.key;
    let head = old
        .iter()
        .zip(&rows)
        .take_while(|(a, b)| same(a, b))
        .count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(rows[head..].iter().rev())
        .take_while(|(a, b)| same(a, b))
        .count();
    for _ in head..old.len() - tail {
        model.remove(head);
    }
    let end = rows.len() - tail;
    for (i, row) in rows.iter_mut().enumerate() {
        if (head..end).contains(&i) {
            model.insert(i, row.clone());
            continue;
        }
        // A new option model would reset the combo box, so keep an equal one.
        let Some(shown) = model.row_data(i) else {
            continue;
        };
        if shown.options.iter().eq(row.options.iter()) {
            row.options = shown.options.clone();
        }
        if shown != *row {
            model.set_row_data(i, row.clone());
        }
    }
}

impl Ui {
    pub fn load_settings(&self) {
        let generation = self.generation.get();
        spawn(read(), move |ui, result| {
            if ui.generation.get() != generation {
                return;
            }
            match result {
                Ok(values) => {
                    sync(&ui.settings, ui.settings_rows(&values));
                    VALUES.set(Some(values));
                }
                Err(e) => ui.fail(&e),
            }
        });
    }

    pub fn change_setting(&self, key: &str, value: f32) {
        let state = &core().state;
        if self.report_button(key)
            || self.look_setting(key, value)
            || self.shortcut_setting(key, value)
            || self.extras_setting(key, value)
        {
            return;
        }
        match key {
            "sign-out" => return self.sign_out(),
            "eq-save" => return self.save_eq_preset(),
            "eq-delete" => return self.delete_eq_preset(),
            "clear-cache" => {
                let generation = self.generation.get();
                return spawn(
                    commands::clear_cover_cache(&core().covers),
                    move |ui, result| match result {
                        Ok(_) => {
                            crate::covers::clear();
                            ui.toast(&t("settings_cache_cleared"));
                            if ui.generation.get() == generation {
                                ui.load_settings();
                            }
                        }
                        Err(e) => ui.fail(&e),
                    },
                );
            }
            "language" => {
                let german = value > 0.5;
                let saved = state
                    .store
                    .set(LANGUAGE_KEY, if german { "de" } else { "en" });
                self.check(saved);
                i18n::set_german(&self.window(), german);
                self.label_tray();
                return self.load();
            }
            _ => {}
        }
        let Some(mut v) = VALUES.with_borrow(Clone::clone) else {
            return;
        };
        let on = value > 0.5;
        enum Area {
            Playback,
            Dsp,
            Extras,
            Lyrics,
            Desktop,
            Sonic,
        }
        let area = match key {
            "crossfade-mode" => {
                v.playback.crossfade_mode = match value as u32 {
                    1 => CrossfadeMode::Smart,
                    2 => CrossfadeMode::Always,
                    _ => CrossfadeMode::Off,
                };
                Area::Playback
            }
            "crossfade-seconds" => {
                v.playback.crossfade_seconds = value.round();
                Area::Playback
            }
            "beat" => {
                v.playback.beat_transitions = on;
                Area::Playback
            }
            "device" => {
                let device = (value as usize)
                    .checked_sub(1)
                    .and_then(|i| v.devices.get(i));
                v.playback.output_device = device.map(|d| d.0.clone());
                v.playback.output_device_name = device.map(|d| d.1.clone());
                Area::Playback
            }
            "normalization" => {
                v.dsp.normalization_enabled = on;
                Area::Dsp
            }
            "album-gain" => {
                v.dsp.album_normalization = on;
                Area::Dsp
            }
            "preamp" => {
                v.dsp.preamp_db = value;
                Area::Dsp
            }
            "eq" => {
                v.dsp.eq_enabled = on;
                Area::Dsp
            }
            "eq-preset" => {
                let presets = eq::all(&eq::custom());
                let Some(preset) = presets.get(value as usize) else {
                    return;
                };
                v.dsp.eq_gains_db = preset.gains;
                Area::Dsp
            }
            "autodj" => {
                v.extras.auto_dj_enabled = on;
                Area::Extras
            }
            "autodj-seed" => {
                let Some((mode, _)) = SEEDS.get(value as usize) else {
                    return;
                };
                v.extras.auto_dj_seed_mode = *mode;
                Area::Extras
            }
            "autodj-length" => {
                v.extras.auto_dj_max_tracks = value.round() as u32;
                Area::Extras
            }
            "autodj-recent" => {
                v.extras.auto_dj_recent_tracks = value.round() as u32;
                Area::Extras
            }
            "sonic-scan" => {
                v.sonic.enabled = on;
                Area::Sonic
            }
            "history" => {
                v.extras.record_history = on;
                Area::Extras
            }
            "lyrics-online" => {
                v.lyrics.online = on;
                Area::Lyrics
            }
            "close" => {
                v.desktop.close_behavior = if on {
                    CloseBehavior::Tray
                } else {
                    CloseBehavior::Quit
                };
                Area::Desktop
            }
            "start-minimized" => {
                v.desktop.start_minimized = on;
                Area::Desktop
            }
            "lyrics-local" => {
                v.lyrics.prefer_local = on;
                Area::Lyrics
            }
            _ => {
                let Some(band) = key
                    .strip_prefix("eq-")
                    .and_then(|b| b.parse::<usize>().ok())
                else {
                    return;
                };
                let Some(gain) = v.dsp.eq_gains_db.get_mut(band) else {
                    return;
                };
                *gain = (value * 2.0).round() / 2.0;
                Area::Dsp
            }
        };
        VALUES.set(Some(v.clone()));
        sync(&self.settings, self.settings_rows(&v));
        let scan = v.sonic.enabled;
        crate::ui::run(async move {
            match area {
                Area::Sonic => commands_sonic::sonic_set_scan(state, scan).await,
                Area::Playback => commands::set_playback_settings(state, v.playback)
                    .await
                    .map(|_| ()),
                Area::Dsp => commands::set_audio_settings(state, v.dsp).await,
                Area::Extras => commands::set_extras_settings(state, v.extras).await,
                Area::Lyrics => commands::set_lyrics_settings(state, v.lyrics).await,
                Area::Desktop => commands::set_desktop_settings(state, &core().covers, v.desktop)
                    .await
                    .map(|_| ()),
            }
        });
    }
}

impl Ui {
    /// Show the settings again after the presets changed.
    pub fn refresh_settings(&self) {
        if self.route() != Route::Settings {
            return;
        }
        if let Some(v) = VALUES.with_borrow(Clone::clone) {
            sync(&self.settings, self.settings_rows(&v));
        }
    }

    pub fn sonic_progress(&self, status: ScanStatus) {
        if self.route() != Route::Settings {
            return;
        }
        VALUES.with_borrow_mut(|v| {
            if let Some(v) = v {
                v.sonic = status;
            }
        });
        self.refresh_settings();
    }

    fn save_eq_preset(&self) {
        let Some(gains) = VALUES.with_borrow(|v| v.as_ref().map(|v| v.dsp.eq_gains_db)) else {
            return;
        };
        self.prompt(
            t("settings_eq_preset_name"),
            String::new(),
            t("settings_save"),
            move |ui, name| {
                let mut custom = eq::custom();
                if !eq::upsert(&mut custom, &name, gains) {
                    let max = eq::MAX_CUSTOM.to_string();
                    return ui.toast(&tf("settings_eq_presets_full", &[("max", &max)]));
                }
                ui.check(eq::store(&custom));
                ui.toast(&tf(
                    "settings_eq_preset_saved",
                    &[("name", &eq::clean_name(&name))],
                ));
                ui.refresh_settings();
            },
        );
    }

    fn delete_eq_preset(&self) {
        let Some(gains) = VALUES.with_borrow(|v| v.as_ref().map(|v| v.dsp.eq_gains_db)) else {
            return;
        };
        let presets = eq::all(&eq::custom());
        let Some(index) = eq::matching(&presets, &gains).filter(|i| *i >= eq::BUILT_IN_COUNT)
        else {
            return;
        };
        let name = presets[index].name.clone();
        self.confirm(
            t("settings_eq_delete_title"),
            tf("settings_eq_delete_body", &[("name", &name)]),
            t("settings_eq_delete_action"),
            move |ui| {
                let mut custom = eq::custom();
                custom.retain(|p| p.name != name);
                ui.check(eq::store(&custom));
                ui.refresh_settings();
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syncing_rows_adds_and_removes_in_the_middle() {
        let rows = |keys: &[&str]| -> Vec<Setting> {
            keys.iter()
                .map(|k| row("toggle", k, (*k).to_string()))
                .collect()
        };
        let model = VecModel::default();
        for keys in [
            &["a", "d"][..],
            &["a", "b", "c", "d"],
            &["a", "d"],
            &[],
            &["x"],
        ] {
            sync(&model, rows(keys));
            assert_eq!(model.iter().collect::<Vec<_>>(), rows(keys));
        }
    }
}
