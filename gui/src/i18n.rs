//! The WebView app's messages, for the texts that are built in Rust.

use std::sync::atomic::{AtomicBool, Ordering};

include!(concat!(env!("OUT_DIR"), "/tr.rs"));

static GERMAN: AtomicBool = AtomicBool::new(false);

pub fn german() -> bool {
    GERMAN.load(Ordering::Relaxed)
}

pub fn set_german(window: &crate::MainWindow, german: bool) {
    use slint::ComponentHandle;
    GERMAN.store(german, Ordering::Relaxed);
    apply_tr(&window.global::<crate::Tr>(), german);
}

/// A second window has its own instance of `Tr`.
pub fn label(tr: &crate::Tr) {
    apply_tr(tr, german());
}

/// The language of the system, where the user picked none.
pub fn system_is_german() -> bool {
    // Windows sets none of the variables below.
    #[cfg(windows)]
    {
        // SAFETY: takes nothing and returns a language id.
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        // The primary language is the low ten bits; German is 7.
        if id & 0x3ff == 0x07 {
            return true;
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .is_some_and(|v| v.starts_with("de"))
}

pub fn t(key: &str) -> String {
    message(key, german()).unwrap_or(key).to_string()
}

pub fn tf(key: &str, params: &[(&str, &str)]) -> String {
    params.iter().fold(t(key), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// `key_one` / `key_many`, as the message files spell plurals.
pub fn plural(key: &str, count: usize) -> String {
    let form = if count == 1 { "one" } else { "many" };
    tf(&format!("{key}_{form}"), &[("count", &count.to_string())])
}

/// Whether the message files have this key.
pub fn has(key: &str) -> bool {
    message(key, false).is_some()
}
