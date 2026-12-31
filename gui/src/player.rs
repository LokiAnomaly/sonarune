//! Player bar, queue and lyrics.

use slint::{Model, SharedString, VecModel};
use sonarune_core::api::types::LyricsDto;
use sonarune_core::commands;
use sonarune_core::lyrics_online::LyricsQuery;
use sonarune_core::player::{
    PlaybackStatus, PlayerState, QueueSnapshot, QueueTrack, RepeatMode, ShuffleMode, StopAfter,
};

use crate::backend::core;
use crate::convert::{duration, queued};
use crate::i18n::{t, tf};
use crate::listening::{sleep_label, speed_label};
use crate::ui::{spawn, Ui};
use crate::{LyricLine, NowPlaying, QueueRow};

/// The queue in the order it plays, as stored indices. As lib/queueOrder.ts:
/// an order that does not cover the queue falls back to the stored one.
pub fn play_order(queue: &QueueSnapshot) -> Vec<usize> {
    let length = queue.tracks.len();
    if queue.order.len() == length && queue.order.iter().all(|&index| index < length) {
        queue.order.clone()
    } else {
        (0..length).collect()
    }
}

/// Where to move `from` so it plays right after `current` (all play positions).
/// `queue_move` removes first, so a row above the current one shifts it down.
pub fn play_next_slot(from: usize, current: usize) -> usize {
    if from > current {
        current + 1
    } else {
        current
    }
}

/// What the armed stop means for this entry: 0 nothing, 1 track, 2 album. By
/// entry id, so of two copies of a track only the armed one is marked.
pub fn stop_mark(player: &PlayerState, track: &QueueTrack) -> i32 {
    let armed = match &player.stop_after_entry {
        Some(entry) if !track.entry_id.is_empty() => *entry == track.entry_id,
        _ => player.stop_after_item.as_deref() == Some(track.item_id.as_str()),
    };
    match player.stop_after {
        StopAfter::Track if armed => 1,
        StopAfter::Album if armed => 2,
        _ => 0,
    }
}

/// Changes the list in place; replacing it would scroll it back to the top.
fn update_rows(model: &VecModel<QueueRow>, rows: Vec<QueueRow>) {
    while model.row_count() > rows.len() {
        model.remove(model.row_count() - 1);
    }
    for (i, row) in rows.into_iter().enumerate() {
        match model.row_data(i) {
            None => model.push(row),
            Some(shown) if shown != row => model.set_row_data(i, row),
            Some(_) => {}
        }
    }
}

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
            let item = state.current.as_ref().map_or_else(String::new, |track| {
                crate::desktop::menu_title(&track.name, &track.artist)
            });
            tray.set_track(item.into());
        }
        crate::taskbar::update(&state);
        let now = NowPlaying {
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
            speed_label: speed_label(state.speed).into(),
            speed_changed: (state.speed - 1.0).abs() >= 0.005,
            sleeping: state.sleep_remaining_ms.is_some(),
            sleep_label: sleep_label(&state).into(),
            buffered_from: state.buffered_ms.map_or(0.0, |b| b.0 as f32),
            buffered_to: state.buffered_ms.map_or(0.0, |b| b.1 as f32),
        };
        if let Some(mini) = self.mini.borrow().as_ref() {
            mini.set_now(now.clone());
        }
        self.window().set_now(now);
        let stop = |s: &PlayerState| {
            (
                s.stop_after,
                s.stop_after_entry.clone(),
                s.stop_after_item.clone(),
            )
        };
        let stop_moved = stop(&self.player.borrow()) != stop(&state);
        *self.player.borrow_mut() = state;
        if stop_moved {
            self.show_queue();
        }
        self.follow_track();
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
        let player = self.player.borrow();
        let rows: Vec<QueueRow> = play_order(queue)
            .into_iter()
            .enumerate()
            .map(|(position, index)| {
                let track = &queue.tracks[index];
                QueueRow {
                    index: index as i32,
                    position: position as i32,
                    track: queued(track),
                    current: index == queue.index,
                    stop: stop_mark(&player, track),
                    has_album: track.album_id.is_some(),
                }
            })
            .collect();
        let current = rows.iter().position(|row| row.current);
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
        update_rows(&self.queue_rows, rows);
        let window = self.window();
        window.set_queue_summary(summary.into());
        window.set_queue_position(current.map_or(-1, |p| p as i32));
        window.set_queue_can_undo(queue.can_undo);
        window.set_queue_can_remove_played(queue.played_count > 0);
        window.set_queue_can_remove_duplicates(queue.duplicate_count > 0);
        let count = |key, n: usize| tf(key, &[("count", &n.to_string())]).into();
        window.set_queue_remove_played_label(count("queue_remove_played", queue.played_count));
        window.set_queue_remove_duplicates_label(count(
            "queue_remove_duplicates",
            queue.duplicate_count,
        ));
    }

    /// Load the lyrics of a new track while the panel is open, and mark the
    /// line at the position.
    pub fn follow_lyrics(&self) {
        let window = self.window();
        if !window.get_lyrics_open() && !window.get_now_open() {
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
            window.set_lyrics_synced(false);
            *self.lyrics_data.borrow_mut() = None;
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
        match lyrics {
            Some(lyrics) if !lyrics.lines.is_empty() => {
                *self.lyrics_data.borrow_mut() = Some(lyrics);
                self.render_lyrics();
            }
            _ => self.window().set_lyrics_status(t("lyrics_none").into()),
        }
    }

    /// Lay out the fetched lyrics with the server's and the user's offset.
    pub fn render_lyrics(&self) {
        let data = self.lyrics_data.borrow();
        let Some(lyrics) = data.as_ref() else { return };
        let window = self.window();
        let nudge = self.lyrics_nudge(&self.lyrics_for.borrow());
        let offset = lyrics.offset_ms + nudge;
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
        window.set_lyrics_synced(lyrics.synced);
        self.show_offset(nudge);
        window.set_lyrics_status(
            lyrics
                .source
                .map(|source| {
                    let provider = if source == "lrclib" {
                        "LRCLIB"
                    } else {
                        "NetEase"
                    };
                    tf("lyrics_source", &[("provider", provider)])
                })
                .unwrap_or_default()
                .into(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::play_next_slot;

    #[test]
    fn play_next_lands_right_after_the_current_track() {
        for (from, current) in [(0, 2), (4, 2), (3, 2)] {
            let mut queue: Vec<usize> = (0..5).collect();
            let entry = queue.remove(from);
            queue.insert(play_next_slot(from, current), entry);
            let at = queue.iter().position(|&e| e == current).unwrap();
            assert_eq!(queue[at + 1], from, "moving {from} after {current}");
        }
    }
}
