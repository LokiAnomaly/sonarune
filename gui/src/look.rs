//! The look: accent, light or dark, Mica, layout and the home page's rows.

use serde_json::{json, Value};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use crate::backend::core;
use crate::i18n::t;
use crate::ui::{on_ui, Ui};
use crate::{LayoutSize, Setting, Theme};

const KEY: &str = "slint.look";

pub const ACCENTS: [(&str, u32); 8] = [
    ("accent_green", 0x1db954),
    ("accent_blue", 0x3b82f6),
    ("accent_purple", 0x8b5cf6),
    ("accent_pink", 0xec4899),
    ("accent_red", 0xef4444),
    ("accent_orange", 0xf97316),
    ("accent_teal", 0x14b8a6),
    ("accent_white", 0xffffff),
];
pub const HOME_ROWS: [(&str, &str); 4] = [
    ("recentlyPlayed", "home_recently_played"),
    ("recentlyAdded", "home_recently_added"),
    ("mostPlayed", "home_most_played"),
    ("forgottenFavorites", "home_forgotten_favorites"),
];
const CARD_WIDTHS: [f32; 3] = [144.0, 168.0, 208.0];
const SIDEBAR_WIDTHS: [u32; 3] = [208, 240, 280];
pub const ROW_COMFORTABLE: f32 = 46.0;
const ROW_COMPACT: f32 = 38.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AccentMode {
    Cover,
    System,
    Fixed,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub accent_mode: AccentMode,
    /// 0xRRGGBB; also what "cover" falls back to.
    pub accent: u32,
    /// 0 follows the system, 1 dark, 2 light.
    pub appearance: usize,
    pub mica: bool,
    pub compact: bool,
    pub card: usize,
    pub sidebar: usize,
    /// Every home row in order, with whether it is shown.
    pub home: Vec<(String, bool)>,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            accent_mode: AccentMode::Cover,
            accent: ACCENTS[0].1,
            appearance: 1,
            mica: false,
            compact: false,
            card: 1,
            sidebar: 1,
            home: home_rows(&Value::Null),
        }
    }
}

/// Unknown ids are dropped; a known row that is missing is appended and shown,
/// so a new row does not stay invisible.
fn home_rows(stored: &Value) -> Vec<(String, bool)> {
    let mut rows: Vec<(String, bool)> = Vec::new();
    for row in stored.as_array().into_iter().flatten() {
        let Some(id) = row[0].as_str() else { continue };
        if HOME_ROWS.iter().any(|r| r.0 == id) && !rows.iter().any(|r| r.0 == id) {
            rows.push((id.to_string(), row[1].as_bool().unwrap_or(true)));
        }
    }
    for (id, _) in HOME_ROWS {
        if !rows.iter().any(|r| r.0 == id) {
            rows.push((id.to_string(), true));
        }
    }
    rows
}

impl Look {
    fn from_json(text: &str) -> Look {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        let d = Look::default();
        let index = |key: &str, len: usize, or: usize| {
            v[key]
                .as_u64()
                .map(|n| n as usize)
                .filter(|&n| n < len)
                .unwrap_or(or)
        };
        Look {
            accent_mode: match v["accentMode"].as_str() {
                Some("fixed") => AccentMode::Fixed,
                Some("system") => AccentMode::System,
                _ => AccentMode::Cover,
            },
            accent: v["accent"]
                .as_u64()
                .map_or(d.accent, |n| n as u32 & 0xff_ffff),
            appearance: index("appearance", 3, d.appearance),
            mica: v["mica"].as_bool().unwrap_or(false),
            compact: v["compact"].as_bool().unwrap_or(false),
            card: index("card", CARD_WIDTHS.len(), d.card),
            sidebar: index("sidebar", SIDEBAR_WIDTHS.len(), d.sidebar),
            home: home_rows(&v["home"]),
        }
    }

    fn to_json(&self) -> String {
        json!({
            "accentMode": match self.accent_mode {
                AccentMode::Fixed => "fixed",
                AccentMode::System => "system",
                AccentMode::Cover => "cover",
            },
            "accent": self.accent,
            "appearance": self.appearance,
            "mica": self.mica,
            "compact": self.compact,
            "card": self.card,
            "sidebar": self.sidebar,
            "home": self.home,
        })
        .to_string()
    }

    pub fn row_height(&self) -> f32 {
        if self.compact {
            ROW_COMPACT
        } else {
            ROW_COMFORTABLE
        }
    }
}

// ----- color math (WCAG 2), as in the WebView app's theme.ts -----

fn channels(rgb: u32) -> [u8; 3] {
    let [_, r, g, b] = rgb.to_be_bytes();
    [r, g, b]
}

fn luminance(rgb: u32) -> f32 {
    let [r, g, b] = channels(rgb).map(|c| {
        let v = f32::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn lighten(rgb: u32, amount: f32) -> u32 {
    let [r, g, b] =
        channels(rgb).map(|c| (f32::from(c) + 255.0 * amount).round().clamp(0.0, 255.0) as u8);
    u32::from_be_bytes([0, r, g, b])
}

/// Shade a color until it reads against the background.
fn readable(rgb: u32, light: bool) -> u32 {
    let base = if light { luminance(0xf3f3f3) } else { 0.0 };
    let mut color = rgb;
    for _ in 0..20 {
        if contrast(luminance(color), base) >= 3.0 {
            break;
        }
        color = lighten(color, if light { -0.06 } else { 0.06 });
    }
    color
}

/// Black or white, whichever reads better on the accent.
fn on_accent(rgb: u32) -> u32 {
    let l = luminance(rgb);
    if contrast(l, 0.0) >= contrast(l, 1.0) {
        0x000000
    } else {
        0xffffff
    }
}

fn hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (r, g, b) = (r / 255.0, g / 255.0, b / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = (d / (1.0 - (2.0 * l - 1.0).abs())).min(1.0);
    let h = if max == r {
        ((g - b) / d) % 6.0
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0 + 360.0) % 360.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> u32 {
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        let v = l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round() as u8
    };
    u32::from_be_bytes([0, f(0.0), f(8.0), f(4.0)])
}

/// Hue and saturation of the most prominent clearly colored area of a cover;
/// `None` for greyscale art. `rgba` is four bytes a pixel.
pub fn cover_hue(rgba: &[u8], width: usize) -> Option<(f32, f32)> {
    const SAMPLE: usize = 24;
    let height = rgba.len() / 4 / width.max(1);
    if width == 0 || height == 0 {
        return None;
    }
    let mut buckets = std::collections::BTreeMap::<u16, [u32; 4]>::new();
    for y in 0..SAMPLE {
        for x in 0..SAMPLE {
            let at = ((y * height / SAMPLE) * width + x * width / SAMPLE) * 4;
            let p = &rgba[at..at + 4];
            if p[3] < 128 {
                continue;
            }
            let key =
                (u16::from(p[0] >> 4) << 8) | (u16::from(p[1] >> 4) << 4) | u16::from(p[2] >> 4);
            let bucket = buckets.entry(key).or_default();
            bucket[0] += 1;
            for i in 0..3 {
                bucket[i + 1] += u32::from(p[i]);
            }
        }
    }
    buckets
        .values()
        .filter_map(|&[n, r, g, b]| {
            let n_f = n as f32;
            let (h, s, l) = hsl(r as f32 / n_f, g as f32 / n_f, b as f32 / n_f);
            (n >= 4 && s >= 0.25 && l > 0.12 && l < 0.9).then_some((n_f * s, h, s))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, h, s)| (h, s))
}

/// The accent for a cover color: its hue, lightness walked away from the
/// background until it stands out.
fn cover_accent((h, s): (f32, f32), light: bool) -> u32 {
    let s = s.clamp(0.45, 0.85);
    let base = if light { luminance(0xf3f3f3) } else { 0.0 };
    let away = if light { -1.0 } else { 1.0 };
    let mut l = 0.6_f32;
    for _ in 0..20 {
        if contrast(luminance(from_hsl(h, s, l)), base) >= 3.0 {
            break;
        }
        l = (l + away * 0.02).clamp(0.1, 0.9);
    }
    from_hsl(h, s, l)
}

/// The accent set in Windows.
#[cfg(windows)]
fn system_accent() -> Option<u32> {
    let value = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\DWM")
        .and_then(|key| key.get_u32("AccentColor"))
        .ok()?;
    // Stored as 0xAABBGGRR.
    let [r, g, b, _] = value.to_le_bytes();
    Some(u32::from_be_bytes([0, r, g, b]))
}

#[cfg(not(windows))]
fn system_accent() -> Option<u32> {
    None
}

fn color(rgb: u32) -> Color {
    let [r, g, b] = channels(rgb);
    Color::from_rgb_u8(r, g, b)
}

// ----- applying and settings -----

impl Ui {
    pub fn load_look(&self) {
        let stored = core().state.store.get(KEY).unwrap_or_default();
        *self.look.borrow_mut() = Look::from_json(&stored);
        self.apply_look();
    }

    pub fn apply_look(&self) {
        let look = self.look.borrow().clone();
        let window = self.window();
        let size = window.global::<LayoutSize>();
        size.set_compact(look.compact);
        size.set_row_height(look.row_height());
        size.set_card_width(CARD_WIDTHS[look.card]);
        size.set_sidebar_width(SIDEBAR_WIDTHS[look.sidebar] as f32);
        let theme = window.global::<Theme>();
        theme.set_appearance(look.appearance as i32);
        theme.set_mica(look.mica && cfg!(windows));
        #[cfg(windows)]
        crate::desktop::set_mica(&window, look.mica, theme.get_light());
        self.apply_accent();
    }

    /// Again when the cover, the setting or light/dark changes.
    pub fn apply_accent(&self) {
        let look = self.look.borrow();
        let window = self.window();
        let theme = window.global::<Theme>();
        let light = theme.get_light();
        let accent = match look.accent_mode {
            AccentMode::Cover => self.cover_hue.get().map(|hue| cover_accent(hue, light)),
            AccentMode::System => system_accent(),
            AccentMode::Fixed => None,
        };
        let accent = readable(accent.unwrap_or(look.accent), light);
        theme.set_accent(color(accent));
        theme.set_on_accent(color(on_accent(accent)));
        drop(look);
        self.style_mini();
    }

    /// The playing cover changed.
    pub fn follow_cover_accent(&self, cover: &str) {
        if cover.is_empty() {
            self.cover_hue.set(None);
            return self.apply_accent();
        }
        let wanted = cover.to_string();
        crate::covers::hue(wanted.clone(), move |hue| {
            on_ui(move |ui| {
                if *ui.backdrop_for.borrow() == wanted {
                    ui.cover_hue.set(hue);
                    ui.apply_accent();
                }
            });
        });
    }

    fn change_look(&self, change: impl FnOnce(&mut Look)) {
        let mut look = self.look.borrow().clone();
        change(&mut look);
        let saved = core().state.store.set(KEY, &look.to_json());
        self.check(saved);
        *self.look.borrow_mut() = look;
        self.apply_look();
    }

    /// A row of the settings page that belongs to the look.
    pub fn look_setting(&self, key: &str, value: f32) -> bool {
        let index = value.max(0.0) as usize;
        let on = value > 0.5;
        match key {
            "appearance" => self.change_look(|l| l.appearance = index.min(2)),
            "mica" => self.change_look(|l| l.mica = on),
            "accent" => self.change_look(|l| match index {
                0 => l.accent_mode = AccentMode::Cover,
                1 if cfg!(windows) => l.accent_mode = AccentMode::System,
                n => {
                    let first = if cfg!(windows) { 2 } else { 1 };
                    if let Some(a) = n.checked_sub(first).and_then(|i| ACCENTS.get(i)) {
                        l.accent_mode = AccentMode::Fixed;
                        l.accent = a.1;
                    }
                }
            }),
            "density" => self.change_look(|l| l.compact = index == 1),
            "card-size" => self.change_look(|l| l.card = index.min(2)),
            "sidebar" => self.change_look(|l| l.sidebar = index.min(2)),
            "home-reset" => self.change_look(|l| l.home = home_rows(&Value::Null)),
            _ => {
                let Some(id) = key.strip_prefix("home:") else {
                    return false;
                };
                // A negative value is the row's "move up" button.
                self.change_look(|l| {
                    if let Some(at) = l.home.iter().position(|r| r.0 == id) {
                        if value >= 0.0 {
                            l.home[at].1 = on;
                        } else if at > 0 {
                            l.home.swap(at, at - 1);
                        }
                    }
                });
            }
        }
        self.refresh_settings();
        true
    }
}

fn setting(kind: &str, key: String, label: String) -> Setting {
    Setting {
        kind: kind.into(),
        key: key.into(),
        label: label.into(),
        ..Setting::default()
    }
}

fn choice(key: &str, label: &str, options: Vec<String>, selected: usize) -> Setting {
    let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
    Setting {
        value: selected as f32,
        options: ModelRc::new(VecModel::from(options)),
        ..setting("choice", key.into(), t(label))
    }
}

/// The rows of the settings page.
pub fn rows(look: &Look) -> Vec<Setting> {
    let mut rows = vec![setting("header", "look".into(), t("settings_appearance"))];
    rows.push(choice(
        "appearance",
        "settings_appearance",
        vec![
            t("settings_appearance_system"),
            t("settings_appearance_dark"),
            t("settings_appearance_light"),
        ],
        look.appearance,
    ));
    let mut accents = vec![t("settings_accent_cover")];
    if cfg!(windows) {
        accents.push(t("settings_accent_system"));
    }
    let first = accents.len();
    accents.extend(ACCENTS.iter().map(|a| t(a.0)));
    let selected = match look.accent_mode {
        AccentMode::Cover => 0,
        AccentMode::System if cfg!(windows) => 1,
        _ => first + ACCENTS.iter().position(|a| a.1 == look.accent).unwrap_or(0),
    };
    rows.push(choice("accent", "settings_accent", accents, selected));
    if cfg!(windows) {
        let mut mica = setting("toggle", "mica".into(), t("settings_material_mica"));
        mica.detail = t("settings_material_hint").into();
        mica.value = f32::from(u8::from(look.mica));
        rows.push(mica);
    }

    rows.push(setting("header", "layout".into(), t("settings_layout")));
    rows.push(choice(
        "density",
        "settings_layout_density",
        vec![
            t("settings_layout_comfortable"),
            t("settings_layout_compact"),
        ],
        usize::from(look.compact),
    ));
    rows.push(choice(
        "card-size",
        "settings_layout_card_size",
        vec![
            t("settings_layout_card_small"),
            t("settings_layout_card_medium"),
            t("settings_layout_card_large"),
        ],
        look.card,
    ));
    rows.push(choice(
        "sidebar",
        "settings_layout_sidebar",
        SIDEBAR_WIDTHS.iter().map(|w| format!("{w} px")).collect(),
        look.sidebar,
    ));

    let mut header = setting("header", "home".into(), t("settings_home_rows"));
    header.detail = t("settings_home_rows_hint").into();
    rows.push(header);
    for (i, (id, shown)) in look.home.iter().enumerate() {
        let Some((_, label)) = HOME_ROWS.iter().find(|r| r.0 == id) else {
            continue;
        };
        let mut row = setting("home", format!("home:{id}"), t(label));
        row.value = f32::from(u8::from(*shown));
        // The first row has nowhere to move to.
        if i > 0 {
            row.display = t("home_row_move_up").into();
        }
        rows.push(row);
    }
    let mut reset = setting("button", "home-reset".into(), String::new());
    reset.display = t("settings_home_rows_reset").into();
    rows.push(reset);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_look_survives_and_junk_falls_back() {
        let look = Look {
            appearance: 2,
            compact: true,
            home: home_rows(&json!([["mostPlayed", false], ["nope", true]])),
            ..Look::default()
        };
        assert_eq!(Look::from_json(&look.to_json()), look);
        assert_eq!(look.home[0], ("mostPlayed".to_string(), false));
        assert_eq!(look.home.len(), 4);
        assert_eq!(Look::from_json("{\"card\": 9}"), Look::default());
    }

    #[test]
    fn a_cover_gives_a_readable_accent_and_grey_art_none() {
        let red: Vec<u8> = [200, 30, 40, 255].repeat(64);
        let hue = cover_hue(&red, 8).expect("red is a color");
        for light in [false, true] {
            let accent = cover_accent(hue, light);
            let base = if light { luminance(0xf3f3f3) } else { 0.0 };
            assert!(contrast(luminance(accent), base) >= 3.0);
        }
        assert!(cover_hue(&[90, 90, 90, 255].repeat(64), 8).is_none());
        assert_eq!(on_accent(0xffffff), 0);
    }
}
