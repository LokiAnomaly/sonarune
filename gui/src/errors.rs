//! Words the core's error codes in the user's language, the way the WebView
//! app does (`src/lib/appErrors.ts`, `src/lib/playerErrors.ts`).

use serde_json::Value;
use sonarune_core::error::{AppError, ErrorReport};

use crate::i18n::{has, t, tf};

/// The codes whose reason is worth reading after the sentence.
const WITH_REASON: &[&str] = &[
    "network",
    "server",
    "database",
    "credentialStore",
    "tlsSetup",
    "streamBuffer",
    "settingsUnsaved",
    "settingsExport",
    "downloadsFolder",
    "downloadWrite",
    "diagnosticsFailed",
    "coverCache",
    "fileBrowser",
    "taskFailed",
];

/// The message key of a code. Most are `error_` and the code in snake case.
fn key(code: &str) -> String {
    match code {
        "network" => "player_error_cause_network".into(),
        "notConnected" => "player_error_cause_not_connected".into(),
        "outputDeviceMissing" => "player_error_cause_device_missing".into(),
        "server" => "player_error_cause_server".into(),
        _ => code.chars().fold(String::from("error_"), |mut key, c| {
            if c.is_ascii_uppercase() {
                key.push('_');
            }
            key.push(c.to_ascii_lowercase());
            key
        }),
    }
}

/// The sentence for a code, or `None` where there are no words for it.
fn clause(code: &str, status: Option<u16>, arg: Option<&str>) -> Option<String> {
    let key = key(code);
    if !has(&key) {
        return None;
    }
    let status = status.map(|s| s.to_string());
    if code == "server" {
        return status.map(|s| tf(&key, &[("status", &s)]));
    }
    let arg = arg.unwrap_or_default();
    Some(tf(
        &key,
        &[
            ("rate", if arg.is_empty() { "?" } else { arg }),
            ("address", arg),
        ],
    ))
}

/// What went wrong, as the part after "Something went wrong:". A code without
/// words shows its English detail.
pub fn cause(report: &ErrorReport) -> String {
    let Some(cause) = clause(&report.code, report.status, report.arg.as_deref()) else {
        return report.detail.clone();
    };
    match &report.reason {
        Some(reason) if WITH_REASON.contains(&report.code.as_ref()) => tf(
            "error_with_reason",
            &[("cause", &cause), ("reason", reason)],
        ),
        _ => cause,
    }
}

pub fn text(error: &AppError) -> String {
    cause(&error.report())
}

/// The banner's sentence for a `player:error` event.
pub fn player(event: &Value) -> String {
    let field = |value: &Value, name: &str| value[name].as_str().unwrap_or_default().to_string();
    let detail = &event["cause"];
    let status = detail["status"]
        .as_u64()
        .and_then(|s| u16::try_from(s).ok());
    let cause = clause(&field(detail, "code"), status, detail["arg"].as_str())
        .unwrap_or_else(|| field(detail, "detail"));
    let device = field(event, "device");
    let with_device = |key: &str, plain: &str| {
        if device.is_empty() {
            tf(plain, &[("cause", &cause)])
        } else {
            tf(key, &[("device", &device), ("cause", &cause)])
        }
    };
    let missing = detail["kind"] == "noOutputDevice";
    match field(event, "code").as_str() {
        "cannotPlay" => tf(
            "player_error_cannot_play",
            &[("track", &field(event, "track")), ("cause", &cause)],
        ),
        "outputUnavailable" | "outputFailed" | "noFallbackOutput" if missing => {
            t("player_error_no_output_device")
        }
        "outputUnavailable" => tf("player_error_output_unavailable", &[("cause", &cause)]),
        "outputFailed" => with_device(
            "player_error_output_failed_device",
            "player_error_output_failed",
        ),
        "noFallbackOutput" => with_device(
            "player_error_no_fallback_device",
            "player_error_no_fallback",
        ),
        _ => tf("error_generic", &[("message", &cause)]),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use sonarune_core::error::AppError;

    use super::{key, player, text};

    #[test]
    fn codes_become_message_keys() {
        assert_eq!(key("sampleRate"), "error_sample_rate");
        assert_eq!(key("notConnected"), "player_error_cause_not_connected");
    }

    #[test]
    fn a_known_error_is_worded_and_an_unknown_one_is_not_lost() {
        assert_eq!(text(&AppError::NotConnected), "not connected to a server");
        assert_eq!(text(&AppError::Other("odd thing".into())), "odd thing");
        assert_eq!(
            text(&AppError::Server {
                status: 500,
                message: "boom".into()
            }),
            "the server answered with error 500 (boom)"
        );
    }

    #[test]
    fn a_player_error_names_the_track() {
        let event = json!({
            "code": "cannotPlay",
            "track": "Intro",
            "device": null,
            "cause": { "kind": "other", "code": "undecodable", "detail": "x" },
        });
        assert!(player(&event).starts_with("Cannot play \"Intro\": "));
    }
}
