//! Keyboard shortcuts: what each key does, and changing that.

use serde_json::{Map, Value};
use slint::{ModelRc, SharedString, VecModel};
use sonarune_core::commands;

use crate::backend::core;
use crate::i18n::{t, tf};
use crate::overlay::info_row;
use crate::ui::Ui;
use crate::Setting;

const KEY: &str = "slint.shortcuts";

/// (id, label key, default bindings)
pub const ACTIONS: [(&str, &str, &[&str]); 14] = [
    ("palette", "shortcuts_palette", &["Mod+K", "Mod+P"]),
    ("help", "shortcuts_help", &["?"]),
    ("playPause", "cmd_play_pause", &["Space"]),
    ("next", "cmd_next", &["N", "Mod+ArrowRight"]),
    ("previous", "cmd_prev", &["P", "Mod+ArrowLeft"]),
    ("seekForward", "shortcut_seek_forward", &["ArrowRight"]),
    ("seekBackward", "shortcut_seek_backward", &["ArrowLeft"]),
    ("volumeUp", "shortcut_volume_up", &["ArrowUp"]),
    ("volumeDown", "shortcut_volume_down", &["ArrowDown"]),
    ("mute", "player_mute", &["M"]),
    ("favorite", "favorite_toggle", &["L"]),
    ("shuffle", "player_shuffle", &["S"]),
    ("repeat", "player_repeat", &["R"]),
    ("jumpToCurrent", "queue_jump_to_current", &["J"]),
];
const REPEATABLE: [&str; 4] = ["seekForward", "seekBackward", "volumeUp", "volumeDown"];
const RESERVED: [&str; 20] = [
    "F5",
    "F11",
    "Alt+F4",
    "Mod+A",
    "Mod+C",
    "Mod+V",
    "Mod+X",
    "Mod+Z",
    "Mod+Y",
    "Mod+L",
    "Mod+R",
    "Mod+T",
    "Mod+W",
    "Mod+N",
    "Mod+Q",
    "Mod+H",
    "Mod+Space",
    "Escape",
    "Tab",
    "Enter",
];

/// The bindings of each action, in the order of `ACTIONS`.
pub type Bindings = Vec<Vec<String>>;

pub fn defaults() -> Bindings {
    ACTIONS
        .iter()
        .map(|a| a.2.iter().map(|s| s.to_string()).collect())
        .collect()
}

/// A binding belongs to one action; actions not stored keep their default.
fn from_json(text: &str) -> Bindings {
    let stored: Value = serde_json::from_str(text).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    ACTIONS
        .iter()
        .zip(defaults())
        .map(|(action, default)| {
            let mut list = match stored[action.0].as_array() {
                Some(list) => list
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect(),
                None => default,
            };
            list.retain(|b: &String| !b.is_empty() && seen.insert(b.clone()));
            list
        })
        .collect()
}

fn to_json(bindings: &Bindings) -> String {
    let map: Map<String, Value> = ACTIONS
        .iter()
        .zip(bindings)
        .map(|(a, list)| (a.0.to_string(), list.clone().into()))
        .collect();
    Value::Object(map).to_string()
}

/// The binding a key press stands for; `None` for a modifier on its own.
/// `text` is what Slint puts in the event.
pub fn binding(text: &str, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    let mut chars = text.chars();
    let c = chars.next()?;
    let single = chars.next().is_none();
    let named = match c {
        '\u{10}'..='\u{18}' => return None,
        '\u{f700}' => "ArrowUp".to_string(),
        '\u{f701}' => "ArrowDown".to_string(),
        '\u{f702}' => "ArrowLeft".to_string(),
        '\u{f703}' => "ArrowRight".to_string(),
        '\u{f704}'..='\u{f70f}' => format!("F{}", u32::from(c) - 0xf703),
        '\u{f727}' => "Insert".to_string(),
        '\u{f729}' => "Home".to_string(),
        '\u{f72b}' => "End".to_string(),
        '\u{f72c}' => "PageUp".to_string(),
        '\u{f72d}' => "PageDown".to_string(),
        ' ' => "Space".to_string(),
        '\n' => "Enter".to_string(),
        '\t' | '\u{19}' => "Tab".to_string(),
        '\u{1b}' => "Escape".to_string(),
        '\u{8}' => "Backspace".to_string(),
        '\u{7f}' => "Delete".to_string(),
        _ if single => c.to_uppercase().collect(),
        _ => text.to_string(),
    };
    // Shift is part of a symbol already ("?"), not of letters and named keys.
    let symbol = single
        && !c.is_alphanumeric()
        && !c.is_control()
        && !('\u{f700}'..='\u{f8ff}').contains(&c);
    let mut parts = Vec::new();
    if ctrl {
        parts.push("Mod");
    }
    if alt {
        parts.push("Alt");
    }
    if shift && !symbol {
        parts.push("Shift");
    }
    parts.push(&named);
    Some(parts.join("+"))
}

fn shown(binding: &str) -> String {
    binding.replace("Mod", "Ctrl")
}

/// The rows of the settings page.
pub fn rows(bindings: &Bindings) -> Vec<Setting> {
    let row = |kind: &str, key: String, label: String| Setting {
        kind: kind.into(),
        key: key.into(),
        label: label.into(),
        ..Setting::default()
    };
    let mut header = row("header", "shortcuts".into(), t("settings_shortcuts"));
    header.detail = t("settings_shortcuts_hint").into();
    let mut rows = vec![header];
    for (action, list) in ACTIONS.iter().zip(bindings) {
        let mut line = row("keys", format!("shortcut:{}", action.0), t(action.1));
        line.detail = if list.is_empty() {
            t("shortcut_unassigned").into()
        } else {
            list.iter()
                .map(|b| shown(b))
                .collect::<Vec<_>>()
                .join(", ")
                .into()
        };
        let captions: Vec<SharedString> =
            vec![t("shortcut_add").into(), t("shortcut_remove").into()];
        line.options = ModelRc::new(VecModel::from(captions));
        rows.push(line);
    }
    let mut reset = row("button", "shortcuts-reset".into(), String::new());
    reset.display = t("shortcut_reset_all").into();
    rows.push(reset);
    rows
}

impl Ui {
    pub fn load_shortcuts(&self) {
        let stored = core().state.store.get(KEY).unwrap_or_default();
        *self.bindings.borrow_mut() = from_json(&stored);
    }

    fn save_shortcuts(&self, bindings: Bindings) {
        let saved = core().state.store.set(KEY, &to_json(&bindings));
        self.check(saved);
        *self.bindings.borrow_mut() = bindings;
        self.refresh_settings();
    }

    /// A row of the settings page that belongs to the shortcuts.
    pub fn shortcut_setting(&self, key: &str, value: f32) -> bool {
        if key == "shortcuts-reset" {
            self.save_shortcuts(defaults());
            return true;
        }
        let Some(id) = key.strip_prefix("shortcut:") else {
            return false;
        };
        let Some(index) = ACTIONS.iter().position(|a| a.0 == id) else {
            return true;
        };
        if value > 0.5 {
            let mut bindings = self.bindings.borrow().clone();
            bindings[index].pop();
            self.save_shortcuts(bindings);
        } else {
            self.capturing.set(Some(index));
            self.window().invoke_grab_keys();
            self.inform(
                t("shortcut_listening"),
                t("shortcut_capture_hint"),
                Vec::new(),
            );
        }
        true
    }

    fn captured(&self, index: usize, pressed: String) {
        self.capturing.set(None);
        self.close_overlays();
        if RESERVED.contains(&pressed.as_str()) {
            let binding = shown(&pressed);
            return self.toast(&tf("shortcut_reserved", &[("binding", &binding)]));
        }
        let mut bindings = self.bindings.borrow().clone();
        if let Some(other) = bindings.iter().position(|list| list.contains(&pressed)) {
            if other != index {
                let binding = shown(&pressed);
                let action = t(ACTIONS[other].1);
                return self.toast(&tf(
                    "shortcut_conflict",
                    &[("binding", &binding), ("action", &action)],
                ));
            }
            return;
        }
        bindings[index].push(pressed);
        self.save_shortcuts(bindings);
    }

    /// A key nothing else wanted. `true` when it was used.
    pub fn key_pressed(
        &self,
        text: &str,
        ctrl: bool,
        alt: bool,
        shift: bool,
        repeat: bool,
    ) -> bool {
        let Some(pressed) = binding(text, ctrl, alt, shift) else {
            return false;
        };
        let window = self.window();
        if let Some(index) = self.capturing.get() {
            if window.get_dialog().open {
                self.captured(index, pressed);
                return true;
            }
            self.capturing.set(None);
        }
        if window.get_screen() != "app" || window.get_dialog().open || window.get_menu_open() {
            return false;
        }
        let Some(action) = self
            .bindings
            .borrow()
            .iter()
            .position(|list| list.contains(&pressed))
            .map(|i| ACTIONS[i].0)
        else {
            return false;
        };
        // A held toggle would flap.
        if !repeat || REPEATABLE.contains(&action) {
            self.shortcut(action);
        }
        true
    }

    fn shortcut(&self, action: &str) {
        let state = &core().state;
        match action {
            "palette" => self.open_palette(),
            "help" => self.shortcut_help(),
            "playPause" => self.transport("toggle"),
            "next" => self.transport("next"),
            "previous" => self.transport("prev"),
            "seekForward" | "seekBackward" => {
                let position = self.player.borrow().position_ms;
                let target = if action == "seekForward" {
                    position + 5000
                } else {
                    position.saturating_sub(5000)
                };
                self.check(commands::player_seek(state, target));
            }
            "volumeUp" | "volumeDown" => {
                let step = if action == "volumeUp" { 0.05 } else { -0.05 };
                let volume = (self.player.borrow().volume + step).clamp(0.0, 1.0);
                self.check(commands::player_set_volume(state, volume));
            }
            "mute" => self.transport("mute"),
            "favorite" => {
                let now = self.window().get_now();
                if now.present {
                    self.toggle_favorite(now.track.id.to_string(), !now.track.favorite);
                }
            }
            "shuffle" => self.transport("shuffle"),
            "repeat" => self.transport("repeat"),
            "jumpToCurrent" => self.jump_to_current(),
            _ => {}
        }
    }

    pub fn jump_to_current(&self) {
        let window = self.window();
        window.set_lyrics_open(false);
        window.set_queue_open(true);
        // The panel has to exist before it can scroll.
        slint::Timer::single_shot(std::time::Duration::from_millis(50), || {
            let window = crate::ui::ui().window();
            window.set_queue_jump_request(window.get_queue_jump_request() + 1);
        });
    }

    fn shortcut_help(&self) {
        let rows = ACTIONS
            .iter()
            .zip(self.bindings.borrow().iter())
            .map(|(a, list)| {
                let keys = list.iter().map(|b| shown(b)).collect::<Vec<_>>().join(", ");
                info_row(t(a.1), keys)
            })
            .collect();
        self.inform(t("shortcuts_title"), String::new(), rows);
    }
}

#[cfg(test)]
mod tests {
    use super::{binding, defaults, from_json, to_json};

    #[test]
    fn keys_are_named_as_the_webview_app_names_them() {
        let b = |text, ctrl, shift| binding(text, ctrl, false, shift);
        assert_eq!(b("k", true, false).as_deref(), Some("Mod+K"));
        assert_eq!(b("?", false, true).as_deref(), Some("?"));
        assert_eq!(b(" ", false, false).as_deref(), Some("Space"));
        assert_eq!(b("N", false, true).as_deref(), Some("Shift+N"));
        assert_eq!(
            b("\u{f703}", true, false).as_deref(),
            Some("Mod+ArrowRight")
        );
        assert_eq!(b("\u{f704}", false, false).as_deref(), Some("F1"));
        assert_eq!(b("\u{10}", false, true), None);
    }

    #[test]
    fn a_binding_has_one_owner() {
        let stored = from_json(r#"{"palette":["N"],"help":[]}"#);
        assert_eq!(stored[0], ["N"]);
        assert!(stored[1].is_empty());
        assert_eq!(stored[3], ["Mod+ArrowRight"]);
        assert_eq!(from_json(&to_json(&defaults())), defaults());
    }
}
