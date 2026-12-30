//! What goes with the track that is playing: speed, sleep timer, waveform,
//! song info, lyrics timing, the full-window view and the cover backdrop.

use slint::{ComponentHandle, Image};
use sonarune_core::api::types::TrackInfoDto;
use sonarune_core::commands;
use sonarune_core::player::analysis::MusicalKey;
use sonarune_core::player::{PlayerState, TrackAnalysisInfo};

use crate::backend::core;
use crate::i18n::{self, t, tf};
use crate::overlay::{checked, entry, info_row, item, separated};
use crate::ui::{run, spawn, Ui};

const SPEEDS: [f32; 9] = [0.5, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
const SLEEP_MINUTES: [u32; 3] = [15, 30, 60];
const SLEEP_FADES: [u32; 3] = [10, 30, 60];
const OFFSET_STEP_MS: i64 = 250;
const OFFSET_KEY: &str = "slint.lyrics_offset.";
const WAVE_BARS: usize = 110;
const WAVE_MIN_BAR: f32 = 0.06;

/// `value` with the decimal mark of the UI language.
fn localized(text: String) -> String {
    if i18n::german() {
        text.replace('.', ",")
    } else {
        text
    }
}

pub fn speed_label(speed: f32) -> String {
    let text = format!("{speed:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    tf("speed_value", &[("speed", &localized(text.to_string()))])
}

/// The nearest step of the 0.5–2 range, in twentieths.
fn snapped(speed: f32) -> f32 {
    ((speed * 20.0).round() / 20.0).clamp(0.5, 2.0)
}

pub fn sleep_label(state: &PlayerState) -> String {
    let title = t("sleep_timer");
    match state.sleep_remaining_ms {
        None => title,
        Some(0) => format!("{title} · {}", t("sleep_end_of_track")),
        Some(ms) => format!(
            "{title} · {}",
            tf(
                "sleep_minutes",
                &[("minutes", &ms.div_ceil(60_000).max(1).to_string())]
            )
        ),
    }
}

/// The seek bar's bars: the loudest peak of each slice of the track.
fn wave_bars(peaks: &[u8], count: usize) -> Vec<f32> {
    if peaks.is_empty() || count == 0 {
        return Vec::new();
    }
    (0..count)
        .map(|bar| {
            let from = bar * peaks.len() / count;
            let to = ((bar + 1) * peaks.len() / count).max(from + 1);
            let loudest = peaks[from..to.min(peaks.len())].iter().max();
            (f32::from(*loudest.unwrap_or(&0)) / 255.0).clamp(WAVE_MIN_BAR, 1.0)
        })
        .collect()
}

fn key_name(key: MusicalKey) -> String {
    const EN: [&str; 12] = [
        "C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B",
    ];
    const DE: [&str; 12] = [
        "C", "Cis", "D", "Es", "E", "F", "Fis", "G", "As", "A", "B", "H",
    ];
    let tonic = usize::from(key.tonic % 12);
    match (i18n::german(), key.minor) {
        (true, true) => format!("{}-Moll", DE[tonic].to_lowercase()),
        (true, false) => format!("{}-Dur", DE[tonic]),
        (false, true) => format!("{} minor", EN[tonic]),
        (false, false) => format!("{} major", EN[tonic]),
    }
}

fn size(bytes: i64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    localized(if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{mb:.1} MB")
    })
}

fn info_rows(
    info: Option<&TrackInfoDto>,
    analysis: Option<&TrackAnalysisInfo>,
    play_count: u32,
) -> Vec<(&'static str, String)> {
    let mut rows = Vec::new();
    if play_count > 0 {
        rows.push(("info_play_count", play_count.to_string()));
    }
    if let Some(i) = info {
        if let Some(codec) = &i.codec {
            rows.push(("info_codec", codec.to_uppercase()));
        }
        if let Some(kbps) = i.bitrate_kbps {
            rows.push(("info_bitrate", format!("{kbps} kbps")));
        }
        if let Some(hz) = i.sample_rate_hz {
            let khz = localized(format!("{:.1} kHz", hz as f64 / 1000.0));
            rows.push(("info_sample_rate", khz));
        }
        if let Some(bits) = i.bit_depth {
            rows.push(("info_bit_depth", format!("{bits}-bit")));
        }
        if let Some(channels) = i.channels {
            let channels = match channels {
                1 => t("info_channels_mono"),
                2 => t("info_channels_stereo"),
                n => n.to_string(),
            };
            rows.push(("info_channels", channels));
        }
        if let Some(container) = &i.container {
            rows.push(("info_container", container.to_uppercase()));
        }
        if let Some(bytes) = i.size_bytes {
            rows.push(("info_size", size(bytes)));
        }
        if let Some(path) = &i.path {
            rows.push(("info_path", path.clone()));
        }
    }
    if let Some(a) = analysis {
        if let Some(bpm) = a.bpm {
            rows.push(("info_tempo", format!("{bpm:.0} BPM")));
        }
        if let Some(key) = a.key {
            let name = key_name(key);
            let value = match &a.camelot {
                Some(camelot) => format!("{name} ({camelot})"),
                None => name,
            };
            rows.push(("info_key", value));
        }
    }
    rows
}

impl Ui {
    fn current_id(&self) -> String {
        self.player
            .borrow()
            .current
            .as_ref()
            .map(|c| c.item_id.clone())
            .unwrap_or_default()
    }

    /// Fetch what a new track brings along.
    pub fn follow_track(&self) {
        let id = self.current_id();
        if *self.wave_for.borrow() == id {
            return;
        }
        *self.wave_for.borrow_mut() = id.clone();
        self.waveform.set_vec(Vec::new());
        if !id.is_empty() {
            let wanted = id.clone();
            spawn(
                commands::get_waveform(&core().state, id),
                move |ui, result| {
                    if let Ok(Some(peaks)) = result {
                        ui.waveform_ready(&wanted, &peaks);
                    }
                },
            );
        }
        let cover = self.window().get_now().track.cover.to_string();
        if *self.backdrop_for.borrow() == cover {
            return;
        }
        *self.backdrop_for.borrow_mut() = cover.clone();
        self.follow_cover_accent(&cover);
        if cover.is_empty() {
            self.window().set_backdrop(Image::default());
            return;
        }
        let wanted = cover.clone();
        crate::covers::backdrop(cover, move |ui, image| {
            if *ui.backdrop_for.borrow() == wanted {
                ui.window().set_backdrop(image);
            }
        });
    }

    pub fn waveform_ready(&self, item: &str, peaks: &[u8]) {
        if *self.wave_for.borrow() == item {
            self.waveform.set_vec(wave_bars(peaks, WAVE_BARS));
        }
    }

    pub fn page_backdrop(&self, cover: &str) {
        *self.page_backdrop_for.borrow_mut() = cover.to_string();
        self.window().set_page_backdrop(Image::default());
        if cover.is_empty() {
            return;
        }
        let wanted = cover.to_string();
        crate::covers::backdrop(cover.to_string(), move |ui, image| {
            if *ui.page_backdrop_for.borrow() == wanted {
                ui.window().set_page_backdrop(image);
            }
        });
    }

    pub fn speed_menu(&self, x: f32, y: f32) {
        let (speed, pitch) = {
            let player = self.player.borrow();
            (player.speed, player.preserve_pitch)
        };
        let mut entries: Vec<_> = SPEEDS
            .iter()
            .map(|&preset| {
                let on = (preset - speed).abs() < 0.005;
                checked(format!("{preset}"), speed_label(preset), on)
            })
            .collect();
        entries.push(separated(entry("slower", "    − 0.05")));
        entries.push(entry("faster", "    + 0.05"));
        entries.push(separated(checked(
            "pitch",
            t("speed_preserve_pitch"),
            pitch,
        )));
        self.popup(x, y, entries, move |_, choice| {
            let (speed, pitch) = match choice {
                "slower" => (snapped(speed - 0.05), pitch),
                "faster" => (snapped(speed + 0.05), pitch),
                "pitch" => (speed, !pitch),
                preset => (preset.parse().unwrap_or(1.0), pitch),
            };
            run(async move { commands::player_set_speed(&core().state, speed, pitch) });
        });
    }

    pub fn set_sleep(&self, minutes: Option<u32>, end_of_track: bool) {
        let fade = self.sleep_fade.get();
        run(async move { commands::set_sleep_timer(&core().state, minutes, end_of_track, fade) });
    }

    pub fn sleep_menu(&self, x: f32, y: f32) {
        let state = self.player.borrow();
        let mut entries = vec![item("end", "sleep_end_of_track")];
        entries.extend(SLEEP_MINUTES.iter().map(|m| {
            let label = tf("sleep_minutes", &[("minutes", &m.to_string())]);
            entry(m.to_string(), label)
        }));
        let fade_label =
            |seconds: u32| tf("sleep_fade_seconds", &[("seconds", &seconds.to_string())]);
        let fade = format!("{}: {}", t("sleep_fade"), fade_label(self.sleep_fade.get()));
        entries.push(separated(entry("fade", fade)));
        let mut off = separated(item("off", "sleep_off"));
        off.enabled = state.sleep_remaining_ms.is_some();
        entries.push(off);
        drop(state);
        self.popup(x, y, entries, move |ui, choice| match choice {
            "end" => ui.set_sleep(None, true),
            "off" => ui.set_sleep(None, false),
            "fade" => {
                let entries = SLEEP_FADES
                    .iter()
                    .map(|&s| checked(s.to_string(), fade_label(s), s == ui.sleep_fade.get()))
                    .collect();
                ui.popup(x, y, entries, move |ui, choice| {
                    ui.sleep_fade.set(choice.parse().unwrap_or(30));
                    // Back to the timer, which the fade belongs to.
                    ui.sleep_menu(x, y);
                });
            }
            minutes => ui.set_sleep(minutes.parse().ok(), false),
        });
    }

    pub fn show_track_info(&self, id: String, name: String, play_count: u32) {
        let state = &core().state;
        let work = async move {
            let info = commands::get_track_info(state, id.clone()).await;
            let analysis = commands::get_track_analysis(state, id).await;
            (info, analysis)
        };
        spawn(work, move |ui, (info, analysis)| {
            if let Err(e) = &info {
                ui.fail(e);
            }
            let rows = info_rows(
                info.ok().as_ref(),
                analysis.ok().flatten().as_ref(),
                play_count,
            );
            if rows.is_empty() {
                return;
            }
            let rows = rows
                .into_iter()
                .map(|(key, value)| info_row(t(key), value))
                .collect();
            ui.inform(t("track_info_title"), name, rows);
        });
    }

    pub fn current_track_info(&self) {
        let current = self
            .player
            .borrow()
            .current
            .as_ref()
            .map(|c| (c.item_id.clone(), c.name.clone()));
        if let Some((id, name)) = current {
            self.show_track_info(id, name, 0);
        }
    }

    /// The user's own correction of a track's lyrics timing, in ms; positive
    /// shows the lyrics earlier.
    pub fn lyrics_nudge(&self, id: &str) -> i64 {
        core()
            .state
            .store
            .get(&format!("{OFFSET_KEY}{id}"))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }

    pub fn change_lyrics_offset(&self, step: i32) {
        let id = self.lyrics_for.borrow().clone();
        if id.is_empty() {
            return;
        }
        let offset = match step {
            0 => 0,
            step => self.lyrics_nudge(&id) + i64::from(step) * OFFSET_STEP_MS,
        };
        let key = format!("{OFFSET_KEY}{id}");
        let store = &core().state.store;
        self.check(if offset == 0 {
            store.delete(&key)
        } else {
            store.set(&key, &offset.to_string())
        });
        self.render_lyrics();
        self.follow_lyrics();
    }

    pub fn show_offset(&self, nudge: i64) {
        let seconds = nudge as f64 / 1000.0;
        let text = if nudge == 0 {
            "0.00".to_string()
        } else {
            format!("{seconds:+.2}")
        };
        let window = self.window();
        window.set_lyrics_offset_label(
            tf("lyrics_sync_offset", &[("offset", &localized(text))]).into(),
        );
        window.set_lyrics_offset_changed(nudge != 0);
    }

    pub fn now_view(&self, open: bool) {
        let window = self.window();
        window.set_now_open(open);
        if open {
            self.follow_lyrics();
        } else if window.get_screen_filled() {
            self.fill_screen(false);
        }
    }

    pub fn fill_screen(&self, on: bool) {
        let window = self.window();
        window.window().set_fullscreen(on);
        window.set_screen_filled(on);
    }
}

#[cfg(test)]
mod tests {
    use super::{snapped, wave_bars};

    #[test]
    fn bars_take_the_loudest_peak_of_their_slice() {
        let bars = wave_bars(&[0, 255, 0, 0], 2);
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0], 1.0);
        assert!(bars[1] > 0.0);
        // Fewer peaks than bars still fills every bar.
        assert_eq!(wave_bars(&[255], 3), vec![1.0, 1.0, 1.0]);
        assert!(wave_bars(&[], 3).is_empty());
    }

    #[test]
    fn speed_steps_stay_in_range() {
        assert_eq!(snapped(0.45), 0.5);
        assert_eq!(snapped(2.05), 2.0);
        assert!((snapped(1.0 + 0.05) - 1.05).abs() < 0.001);
    }
}
