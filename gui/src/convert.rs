//! Core types to the rows the views show.

use slint::SharedString;
use sonarune_core::api::types::{AlbumDto, ArtistDto, CollectionDto, PlaylistDto, TrackDto};
use sonarune_core::player::QueueTrack;

use crate::i18n::plural;
use crate::{Card, Track};

pub fn cover(item: Option<&str>, tag: Option<&str>) -> SharedString {
    match (item, tag) {
        (Some(item), Some(tag)) => format!("{item}/{tag}").into(),
        _ => SharedString::default(),
    }
}

pub fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn album(a: &AlbumDto) -> Card {
    let subtitle = match a.year {
        Some(year) if !a.artist.is_empty() => format!("{} · {year}", a.artist),
        Some(year) => year.to_string(),
        None => a.artist.clone(),
    };
    Card {
        kind: "album".into(),
        id: a.id.as_str().into(),
        title: a.name.as_str().into(),
        subtitle: subtitle.into(),
        cover: cover(Some(&a.id), a.image_tag.as_deref()),
    }
}

pub fn artist(a: &ArtistDto) -> Card {
    Card {
        kind: "artist".into(),
        id: a.id.as_str().into(),
        title: a.name.as_str().into(),
        subtitle: SharedString::default(),
        cover: cover(Some(&a.id), a.image_tag.as_deref()),
    }
}

pub fn playlist(p: &PlaylistDto) -> Card {
    Card {
        kind: "playlist".into(),
        id: p.id.as_str().into(),
        title: p.name.as_str().into(),
        subtitle: plural("album_tracks", p.track_count.max(0) as usize).into(),
        cover: cover(Some(&p.id), p.image_tag.as_deref()),
    }
}

pub fn collection(c: &CollectionDto) -> Card {
    Card {
        kind: "collection".into(),
        id: c.id.as_str().into(),
        title: c.name.as_str().into(),
        subtitle: SharedString::default(),
        cover: cover(Some(&c.id), c.image_tag.as_deref()),
    }
}

pub fn track(t: &TrackDto) -> Track {
    Track {
        id: t.id.as_str().into(),
        title: t.name.as_str().into(),
        artist: t.artist.as_str().into(),
        artist_id: t
            .artists
            .first()
            .map(|a| a.id.as_str())
            .unwrap_or("")
            .into(),
        album: t.album.as_str().into(),
        album_id: t.album_id.as_deref().unwrap_or("").into(),
        duration: duration(t.duration_ms).into(),
        cover: cover(t.image_item_id.as_deref(), t.image_tag.as_deref()),
        number: t
            .index_number
            .map(|n| n.to_string())
            .unwrap_or_default()
            .into(),
        favorite: t.is_favorite,
        entry_id: SharedString::default(),
        heading: SharedString::default(),
        selected: false,
    }
}

pub fn queued(t: &QueueTrack) -> Track {
    Track {
        id: t.item_id.as_str().into(),
        title: t.name.as_str().into(),
        artist: t.artist.as_str().into(),
        artist_id: t
            .artists
            .first()
            .map(|a| a.id.as_str())
            .unwrap_or("")
            .into(),
        album: t.album.as_str().into(),
        album_id: t.album_id.as_deref().unwrap_or("").into(),
        duration: duration(t.duration_ms).into(),
        cover: cover(t.image_item_id.as_deref(), t.image_tag.as_deref()),
        number: SharedString::default(),
        favorite: t.is_favorite,
        entry_id: t.entry_id.as_str().into(),
        heading: SharedString::default(),
        selected: false,
    }
}

#[cfg(test)]
mod tests {
    use super::duration;

    #[test]
    fn durations_show_hours_only_when_there_are_any() {
        assert_eq!(duration(0), "0:00");
        assert_eq!(duration(65_999), "1:05");
        assert_eq!(duration(3_600_000), "1:00:00");
    }
}
