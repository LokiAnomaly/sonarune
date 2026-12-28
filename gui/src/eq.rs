//! Equalizer presets: the built-in curves and the user's own, saved in the
//! store (the WebView app's `lib/eqPresets.ts`).

use crate::backend::core;
use crate::i18n::t;

pub type Gains = [f32; 10];

pub const MAX_CUSTOM: usize = 20;
const MAX_NAME: usize = 40;
const KEY: &str = "slint.eq_presets";

const BUILT_IN: [(&str, Gains); 10] = [
    ("eq_preset_flat", [0.0; 10]),
    (
        "eq_preset_bass_boost",
        [6.0, 5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        "eq_preset_bass_reducer",
        [-6.0, -5.0, -4.0, -2.5, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    (
        "eq_preset_treble_boost",
        [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.0, 5.0, 6.0],
    ),
    (
        "eq_preset_vocal",
        [-2.0, -3.0, -3.0, 1.5, 4.0, 4.0, 3.0, 1.5, 0.0, -1.5],
    ),
    (
        "eq_preset_rock",
        [5.0, 4.0, 3.0, 1.5, -0.5, -1.0, 0.5, 2.5, 3.5, 4.5],
    ),
    (
        "eq_preset_electronic",
        [4.5, 4.0, 1.0, 0.0, -2.0, 2.0, 1.0, 1.5, 4.0, 4.5],
    ),
    (
        "eq_preset_jazz",
        [3.0, 2.0, 1.0, 1.5, -1.5, -1.5, 0.0, 1.5, 2.5, 3.0],
    ),
    (
        "eq_preset_classical",
        [4.0, 3.0, 2.5, 1.0, -0.5, -0.5, 0.0, 1.5, 2.5, 3.5],
    ),
    (
        "eq_preset_pop",
        [-1.5, -0.5, 0.0, 1.5, 3.5, 3.5, 2.0, 0.0, -0.5, -1.5],
    ),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
    pub gains: Gains,
}

/// Clamped to the sliders' range and their half-decibel steps.
fn clean_gains(gains: Gains) -> Gains {
    gains.map(|g| {
        let g = if g.is_finite() { g } else { 0.0 };
        (g.clamp(-12.0, 12.0) * 2.0).round() / 2.0
    })
}

pub fn clean_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").chars().take(MAX_NAME).collect()
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Put `gains` under `name`, replacing a preset of the same name in any case.
/// `false` when the list is full.
pub fn upsert(presets: &mut Vec<Preset>, name: &str, gains: Gains) -> bool {
    let preset = Preset {
        name: clean_name(name),
        gains: clean_gains(gains),
    };
    if preset.name.is_empty() {
        return true;
    }
    let existing = presets
        .iter()
        .position(|p| same_name(&p.name, &preset.name));
    match existing {
        Some(at) => presets[at] = preset,
        None if presets.len() >= MAX_CUSTOM => return false,
        None => presets.push(preset),
    }
    true
}

/// Stored as (name, gains) pairs; anything unreadable counts as none.
pub fn custom() -> Vec<Preset> {
    let pairs: Vec<(String, Gains)> = core()
        .state
        .store
        .get(KEY)
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    pairs
        .into_iter()
        .map(|(name, gains)| Preset { name, gains })
        .collect()
}

pub fn store(presets: &[Preset]) -> sonarune_core::error::AppResult<()> {
    let pairs: Vec<(&str, Gains)> = presets.iter().map(|p| (&*p.name, p.gains)).collect();
    let json = serde_json::to_string(&pairs).unwrap_or_else(|_| "[]".into());
    core().state.store.set(KEY, &json)
}

/// Built-in presets first, then the user's.
pub fn all(custom: &[Preset]) -> Vec<Preset> {
    BUILT_IN
        .iter()
        .map(|(key, gains)| Preset {
            name: t(key),
            gains: *gains,
        })
        .chain(custom.iter().cloned())
        .collect()
}

pub const BUILT_IN_COUNT: usize = BUILT_IN.len();

/// The preset these gains are, to the sliders' step.
pub fn matching(presets: &[Preset], gains: &Gains) -> Option<usize> {
    presets
        .iter()
        .position(|p| p.gains.iter().zip(gains).all(|(a, b)| (a - b).abs() < 0.25))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_of_the_same_name_is_replaced_and_the_list_is_bounded() {
        let mut list = Vec::new();
        assert!(upsert(&mut list, "  My   mix ", [20.0; 10]));
        assert_eq!(list[0].name, "My mix");
        assert_eq!(list[0].gains, [12.0; 10]);
        assert!(upsert(&mut list, "my MIX", [1.2; 10]));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].gains, [1.0; 10]);
        for n in 1..MAX_CUSTOM {
            assert!(upsert(&mut list, &n.to_string(), [0.0; 10]));
        }
        assert!(!upsert(&mut list, "one more", [0.0; 10]));
    }
}
