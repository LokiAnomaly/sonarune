//! Player bar, queue and lyrics.

use slint::{Model, SharedString};
use sonarune_core::api::types::LyricsDto;
use sonarune_core::commands;
use sonarune_core::lyrics_online::LyricsQuery;
use sonarune_core::player::{PlaybackStatus, PlayerState, QueueSnapshot, RepeatMode, ShuffleMode};

use crate::backend::core;
use crate::convert::{duration, queued};
use crate::i18n::{t, tf};
use crate::ui::{spawn, Ui};
use crate::{LyricLine, NowPlaying, QueueRow};

impl Ui {
    pub fn player_state(&self, state: PlayerState) {
        let previous = self.window().get_now();
        // The queue entry's heart is from when it was queued; a change made
        // since lives in the row already shown.
        let same = state
            .current
            .as_ref()
            .is_some_and(|c| previous.present && previous.track.id == c.item_id.as_str());
        let mut track = state.current.as_ref().map(queued).unwrap_or_default();
        if same {
            track.favorite = previous.track.favorite;
        }
        if let Some(tray) = self.tray.upgrade() {
            let tooltip = match &state.current {
                Some(track) => format!("Sonarune — {} · {}", track.name, track.artist),
                None => "Sonarune".to_string(),
            };
            tray.set_now_playing(tooltip.into());
        }
        self.window().set_now(NowPlaying {
            present: state.current.is_some(),
            track,
            playing: match state.status {
                PlaybackStatus::Playing => true,
                PlaybackStatus::Loading => !state.pending_pause,
                _ => false,
            },
            loading: state.status == PlaybackStatus::Loading,
            position: state.position_ms as f32,
            duration: state.duration_ms as f32,
            position_text: duration(state.position_ms).into(),
            duration_text: duration(state.duration_ms).into(),
            volume: state.volume,
            shuffle: match state.shuffle_mode {
                ShuffleMode::Off => 0,
                ShuffleMode::Tracks => 1,
                ShuffleMode::Albums => 2,
            },
            repeat: match state.repeat {
                RepeatMode::Off => 0,
                RepeatMode::All => 1,
                RepeatMode::One => 2,
            },
        });
        *self.player.borrow_mut() = state;
        self.follow_lyrics();
    }

    pub fn queue_changed(&self, queue: QueueSnapshot) {
        *self.queue.borrow_mut() = Some(queue);
        self.show_queue();
    }

    pub fn queue_index(&self, revision: u64, index: usize) {
        let current = match self.queue.borrow_mut().as_mut() {
            Some(queue) if queue.revision == revision => {
                queue.index = index;
                true
            }
            _ => false,
        };
        if current {
            self.show_queue();
        }
    }

    fn show_queue(&self) {
        let queue = self.queue.borrow();
        let Some(queue) = queue.as_ref() else { return };
        let length = queue.tracks.len();
        // As lib/queueOrder.ts: an order that does not cover the queue falls
        // back to the stored one.
        let shuffled =
            queue.order.len() == length && queue.order.iter().all(|&index| index < length);
        let order: Vec<usize> = if shuffled {
            queue.order.clone()
        } else {
            (0..length).collect()
        };
        let rows: Vec<QueueRow> = order
            .iter()
            .enumerate()
            .map(|(position, &index)| QueueRow {
                index: index as i32,
                position: position as i32,
                track: queued(&queue.tracks[index]),
                current: index == queue.index,
            })
            .collect();
        let total: u64 = queue.tracks.iter().map(|t| t.duration_ms).sum();
        let summary = match length {
            0 => String::new(),
            1 => tf("queue_summary_one", &[("duration", &duration(total))]),
            _ => tf(
                "queue_summary_many",
                &[
                    ("count", &length.to_string()),
                    ("duration", &duration(total)),
                ],
            ),
        };
        self.queue_rows.set_vec(rows);
        self.window().set_queue_summary(summary.into());
    }

    /// Load the lyrics of a new track while the panel is open, and mark the
    /// line at the position.
    pub fn follow_lyrics(&self) {
        let window = self.window();
        if !window.get_lyrics_open() {
            return;
        }
        let state = self.player.borrow();
        let id = state
            .current
            .as_ref()
            .map(|c| c.item_id.clone())
            .unwrap_or_default();
        if *self.lyrics_for.borrow() != id {
            *self.lyrics_for.borrow_mut() = id.clone();
            self.lyrics.set_vec(Vec::<LyricLine>::new());
            window.set_lyric_active(-1);
            window.set_lyrics_status(SharedString::default());
            if let Some(track) = state.current.as_ref() {
                let query = LyricsQuery {
                    title: track.name.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    duration_ms: track.duration_ms,
                };
                let wanted = id.clone();
                spawn(
                    commands::get_lyrics(&core().state, id, Some(query)),
                    move |ui, result| {
                        if *ui.lyrics_for.borrow() == wanted {
                            ui.show_lyrics(result.ok());
                        }
                    },
                );
            }
        }
        let position = state.position_ms as i64;
        let active = self
            .lyrics
            .iter()
            .enumerate()
            .filter(|(_, line)| line.start_ms >= 0 && i64::from(line.start_ms) <= position)
            .last()
            .map_or(-1, |(row, _)| row as i32);
        window.set_lyric_active(active);
    }

    fn show_lyrics(&self, lyrics: Option<LyricsDto>) {
        let window = self.window();
        match lyrics {
            Some(lyrics) if !lyrics.lines.is_empty() => {
                let offset = lyrics.offset_ms;
                self.lyrics.set_vec(
                    lyrics
                        .lines
                        .iter()
                        .map(|line| LyricLine {
                            text: line.text.as_str().into(),
                            start_ms: match line.start_ms {
                                Some(start) if lyrics.synced => {
                                    (start as i64 - offset).clamp(0, i32::MAX as i64) as i32
                                }
                                _ => -1,
                            },
                        })
                        .collect::<Vec<_>>(),
                );
                window.set_lyrics_status(
                    lyrics
                        .source
                        .map(|provider| tf("lyrics_source", &[("provider", provider)]))
                        .unwrap_or_default()
                        .into(),
                );
            }
            _ => window.set_lyrics_status(t("lyrics_none").into()),
        }
    }
}
