//! Lyrics from public providers, for tracks the Jellyfin server has none for
//! (or, without "prefer local lyrics", ahead of the server's). Off until
//! switched on in Settings: a lookup tells the provider what is playing.
//!
//! Only title, artist, album and duration leave the computer. A wrong match is
//! worse than none, so a candidate has to agree on title, artist and, where
//! both sides know it, length.

use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::api::types::{LyricLineDto, LyricsDto};
use crate::error::{AppError, AppResult};

const LRCLIB: &str = "https://lrclib.net";
const NETEASE: &str = "https://music.163.com";

/// Far above any lyrics or ten search results.
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// How far a candidate's length may be off: another edit of a song has other
/// timestamps.
const DURATION_SLACK_MS: u64 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LyricsProvider {
    Lrclib,
    Netease,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LyricsSettings {
    /// Ask the providers at all.
    pub online: bool,
    /// Lyrics the server has win over a provider's.
    pub prefer_local: bool,
    /// The enabled providers, in the order they are asked.
    pub providers: Vec<LyricsProvider>,
}

impl Default for LyricsSettings {
    fn default() -> Self {
        Self {
            online: false,
            prefer_local: true,
            providers: vec![LyricsProvider::Lrclib, LyricsProvider::Netease],
        }
    }
}

/// What a provider is asked about.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsQuery {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// 0 when unknown.
    #[serde(default)]
    pub duration_ms: u64,
}

/// The first synced lyrics in the providers' order; failing that, the first
/// unsynced ones. A provider that fails is skipped.
///
/// `Err` only when nothing was found and a provider could not be asked, so
/// that "no lyrics" is not remembered for a network failure.
pub async fn fetch(
    providers: &[LyricsProvider],
    query: &LyricsQuery,
) -> AppResult<Option<LyricsDto>> {
    if query.title.trim().is_empty() || query.artist.trim().is_empty() {
        return Ok(None);
    }
    let mut unsynced = None;
    let mut failure = None;
    for &provider in providers {
        let found = match provider {
            LyricsProvider::Lrclib => lrclib(query).await,
            LyricsProvider::Netease => netease(query).await,
        };
        match found {
            Ok(Some(lyrics)) if lyrics.synced => return Ok(Some(lyrics)),
            Ok(Some(lyrics)) => {
                unsynced.get_or_insert(lyrics);
            }
            Ok(None) => {}
            Err(error) => {
                tracing::warn!("lyrics provider {provider:?} failed: {error}");
                failure = Some(error);
            }
        }
    }
    match (unsynced, failure) {
        (None, Some(error)) => Err(error),
        (found, _) => Ok(found),
    }
}

// --- LRCLIB (https://lrclib.net/docs) ---

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibTrack {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    duration: Option<f64>,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

impl LrclibTrack {
    fn lyrics(&self) -> Option<LyricsDto> {
        self.synced_lyrics
            .as_deref()
            .and_then(parse_lrc)
            .or_else(|| self.plain_lyrics.as_deref().and_then(plain))
            .map(|lyrics| lyrics.with_source("lrclib"))
    }
}

async fn lrclib(query: &LyricsQuery) -> AppResult<Option<LyricsDto>> {
    // The exact signature first; most tagged libraries hit it.
    let mut params = vec![
        ("track_name", query.title.clone()),
        ("artist_name", query.artist.clone()),
    ];
    if !query.album.is_empty() {
        params.push(("album_name", query.album.clone()));
    }
    if query.duration_ms > 0 {
        params.push(("duration", (query.duration_ms / 1000).to_string()));
    }
    let exact: Option<LrclibTrack> = get_json(&format!("{LRCLIB}/api/get"), &params).await?;
    let exact = exact.and_then(|track| track.lyrics());
    if exact.as_ref().is_some_and(|lyrics| lyrics.synced) {
        return Ok(exact);
    }

    let found: Option<Vec<LrclibTrack>> = get_json(
        &format!("{LRCLIB}/api/search"),
        &[
            ("track_name", bare_title(&query.title)),
            ("artist_name", query.artist.clone()),
        ],
    )
    .await?;
    let mut matching = found
        .unwrap_or_default()
        .into_iter()
        .filter(|track| {
            let duration_ms = track.duration.map(|s| (s * 1000.0) as u64);
            matches(query, &track.track_name, [&track.artist_name], duration_ms)
        })
        .filter_map(|track| track.lyrics());
    let first = matching.next();
    let synced = first
        .iter()
        .cloned()
        .chain(matching)
        .find(|lyrics| lyrics.synced);
    Ok(synced.or(exact).or(first))
}

// --- NetEase Cloud Music (unofficial web API) ---

#[derive(Debug, Deserialize)]
struct NeteaseSearch {
    result: Option<NeteaseResult>,
    code: i64,
}

#[derive(Debug, Deserialize)]
struct NeteaseResult {
    #[serde(default)]
    songs: Vec<NeteaseSong>,
}

#[derive(Debug, Deserialize)]
struct NeteaseSong {
    id: u64,
    name: String,
    #[serde(default)]
    artists: Vec<NeteaseArtist>,
    /// Milliseconds.
    duration: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct NeteaseArtist {
    name: String,
}

#[derive(Debug, Deserialize)]
struct NeteaseLyric {
    lrc: Option<NeteaseLrc>,
    code: i64,
}

#[derive(Debug, Deserialize)]
struct NeteaseLrc {
    lyric: Option<String>,
}

/// NetEase answers 200 and puts the refusal (rate limit, region) in `code`.
fn netease_code(code: i64) -> AppResult<()> {
    if code == 200 {
        Ok(())
    } else {
        Err(AppError::Other(format!("NetEase answered code {code}")))
    }
}

async fn netease(query: &LyricsQuery) -> AppResult<Option<LyricsDto>> {
    let search: Option<NeteaseSearch> = get_json(
        &format!("{NETEASE}/api/search/get"),
        &[
            (
                "s",
                format!("{} {}", bare_title(&query.title), query.artist),
            ),
            ("type", "1".into()),
            ("limit", "10".into()),
        ],
    )
    .await?;
    let Some(search) = search else {
        return Ok(None);
    };
    netease_code(search.code)?;
    let songs = search.result.map(|result| result.songs).unwrap_or_default();
    let Some(song) = songs.iter().find(|song| {
        matches(
            query,
            &song.name,
            song.artists.iter().map(|artist| &artist.name),
            song.duration,
        )
    }) else {
        return Ok(None);
    };
    let answer: Option<NeteaseLyric> = get_json(
        &format!("{NETEASE}/api/song/lyric"),
        &[("id", song.id.to_string()), ("lv", "1".into())],
    )
    .await?;
    let Some(answer) = answer else {
        return Ok(None);
    };
    netease_code(answer.code)?;
    Ok(answer
        .lrc
        .and_then(|lrc| lrc.lyric)
        .and_then(|text| netease_lyrics(&text))
        .map(|lyrics| lyrics.with_source("netease")))
}

/// NetEase's LRC opens with credits ("作词 : …") timed like lines of the song,
/// and marks an instrumental with a sentence in place of lyrics.
fn netease_lyrics(text: &str) -> Option<LyricsDto> {
    if text.contains("纯音乐，请欣赏") {
        return None;
    }
    const CREDITS: [&str; 6] = ["作词", "作曲", "编曲", "制作人", "作詞", "編曲"];
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let words = line.rsplit(']').next().unwrap_or(line).trim_start();
            !CREDITS.iter().any(|credit| {
                words
                    .strip_prefix(credit)
                    .is_some_and(|rest| rest.trim_start().starts_with([':', '：']))
            })
        })
        .collect();
    let kept = kept.join("\n");
    parse_lrc(&kept).or_else(|| plain(&kept))
}

// --- Matching ---

/// A title without what releases hang on it: "(Remastered)", "[Live]",
/// " - 2011 Remaster", "feat. …". The length check keeps another edit out.
fn bare_title(title: &str) -> String {
    let mut bare = title;
    for marker in [" (", " [", " - ", " feat. ", " ft. "] {
        if let Some(at) = bare.find(marker) {
            bare = &bare[..at];
        }
    }
    bare.trim().to_string()
}

/// Letters and digits only, lower case: punctuation differs between taggers.
fn folded(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn matches<'a>(
    query: &LyricsQuery,
    title: &str,
    artists: impl IntoIterator<Item = &'a String>,
    duration_ms: Option<u64>,
) -> bool {
    let wanted_title = folded(&bare_title(&query.title));
    if wanted_title.is_empty() || folded(&bare_title(title)) != wanted_title {
        return false;
    }
    // Either side may list guests after the main artist.
    let wanted_artist = folded(&query.artist);
    let artist_agrees = artists.into_iter().map(|a| folded(a)).any(|artist| {
        !artist.is_empty()
            && !wanted_artist.is_empty()
            && (wanted_artist.starts_with(&artist) || artist.starts_with(&wanted_artist))
    });
    let length_agrees = match duration_ms {
        Some(found) if found > 0 && query.duration_ms > 0 => {
            found.abs_diff(query.duration_ms) <= DURATION_SLACK_MS
        }
        _ => true,
    };
    artist_agrees && length_agrees
}

// --- Parsing ---

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx` in milliseconds.
fn timestamp(tag: &str) -> Option<u64> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let number = |s: &str| {
        (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u64>().ok())
            .flatten()
    };
    let millis = match fraction.len() {
        0 => 0,
        1..=3 => number(fraction)? * 10u64.pow(3 - fraction.len() as u32),
        _ => return None,
    };
    Some(number(minutes)? * 60_000 + number(seconds)? * 1000 + millis)
}

/// Synced lyrics from LRC text, or `None` if no line carries a time. A line
/// may carry several times (a chorus written once).
fn parse_lrc(text: &str) -> Option<LyricsDto> {
    let mut offset_ms = 0;
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(ms) = timestamp(tag) {
                times.push(ms);
            } else if let Some(value) = tag.strip_prefix("offset:") {
                offset_ms = value.trim().parse().unwrap_or(0);
            } else if !tag.contains(':') {
                break; // "[Chorus]" is part of the line, not a tag
            }
            rest = after.trim_start();
        }
        // Word-level `<mm:ss.xx>` marks of enhanced LRC are dropped.
        let mut words = String::with_capacity(rest.len());
        let mut chars = rest;
        while let Some(open) = chars.find('<') {
            words.push_str(&chars[..open]);
            match chars[open + 1..].split_once('>') {
                Some((mark, after)) if timestamp(mark).is_some() => chars = after,
                _ => {
                    words.push('<');
                    chars = &chars[open + 1..];
                }
            }
        }
        words.push_str(chars);
        for ms in times {
            lines.push(LyricLineDto {
                start_ms: Some(ms),
                text: words.trim().to_string(),
                cues: Vec::new(),
            });
        }
    }
    if lines.iter().all(|line| line.text.is_empty()) {
        return None;
    }
    lines.sort_by_key(|line| line.start_ms);
    Some(LyricsDto {
        synced: true,
        offset_ms,
        lines,
        source: None,
    })
}

fn plain(text: &str) -> Option<LyricsDto> {
    let text = text.trim();
    (!text.is_empty()).then(|| LyricsDto {
        synced: false,
        offset_ms: 0,
        lines: text
            .lines()
            .map(|line| LyricLineDto {
                start_ms: None,
                text: line.trim_end().to_string(),
                cues: Vec::new(),
            })
            .collect(),
        source: None,
    })
}

// --- HTTP ---

fn client() -> AppResult<&'static reqwest::Client> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    // No pins: only a certificate the OS trust store accepts gets through. No
    // redirects: the two origins are fixed.
    let (builder, _observed) = crate::tls::apply(
        reqwest::Client::builder()
            .user_agent(crate::api::USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10)),
        &[],
    )?;
    let client = builder.build()?;
    Ok(CLIENT.get_or_init(|| client))
}

/// `Ok(None)` for a 404, which is how LRCLIB says "no such track".
async fn get_json<T: serde::de::DeserializeOwned>(
    url: &str,
    params: &[(&str, String)],
) -> AppResult<Option<T>> {
    let mut request = client()?.get(url).query(params);
    if url.starts_with(NETEASE) {
        request = request.header(reqwest::header::REFERER, NETEASE);
    }
    let mut response = request.send().await?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(AppError::Other(format!(
            "lyrics provider answered {status}"
        )));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(AppError::Other("lyrics answer too large".into()));
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| AppError::Other(format!("unreadable lyrics answer: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query() -> LyricsQuery {
        LyricsQuery {
            title: "Song (Remastered)".into(),
            artist: "The Band".into(),
            album: "Album".into(),
            duration_ms: 200_000,
        }
    }

    #[test]
    fn lrc_times_tags_and_repeats() {
        let lyrics =
            parse_lrc("[ar:x]\n[offset:250]\n[00:12.5]one\n[01:00.00][00:05]<00:05.00>chorus <3\n")
                .unwrap();
        assert!(lyrics.synced);
        assert_eq!(lyrics.offset_ms, 250);
        let lines: Vec<_> = lyrics
            .lines
            .iter()
            .map(|l| (l.start_ms.unwrap(), l.text.as_str()))
            .collect();
        assert_eq!(
            lines,
            [(5_000, "chorus <3"), (12_500, "one"), (60_000, "chorus <3")]
        );
    }

    #[test]
    fn text_without_times_is_not_lrc() {
        assert!(parse_lrc("[Chorus]\nla la").is_none());
        assert!(parse_lrc("").is_none());
        assert_eq!(plain("a\nb\n").unwrap().lines.len(), 2);
    }

    #[test]
    fn netease_credits_and_instrumentals_are_dropped() {
        let lyrics = netease_lyrics("[00:00.000] 作词 : A\n[00:01.000] 作曲：B\n[00:10.000]hi");
        assert_eq!(lyrics.unwrap().lines.len(), 1);
        assert!(netease_lyrics("[00:05.00]纯音乐，请欣赏").is_none());
    }

    #[test]
    fn a_candidate_has_to_agree_on_title_artist_and_length() {
        let q = query();
        let artist = |name: &str| [name.to_string()];
        let ok = |title: &str, by: &str, ms| matches(&q, title, &artist(by), ms);
        assert!(ok("Song", "the band", Some(201_000)));
        assert!(ok("song - 2011 Remaster", "The Band feat. X", None));
        assert!(!ok("Other", "The Band", Some(200_000)));
        assert!(!ok("Song", "Someone", Some(200_000)));
        assert!(!ok("Song", "The Band", Some(240_000)));
    }

    #[test]
    fn online_lookups_are_opt_in() {
        let settings: LyricsSettings = serde_json::from_str("{}").unwrap();
        assert!(!settings.online);
        assert!(settings.prefer_local);
        assert_eq!(settings.providers.len(), 2);
    }
}
