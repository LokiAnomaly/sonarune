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

/// The language of the system, where the user picked none.
pub fn system_is_german() -> bool {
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
