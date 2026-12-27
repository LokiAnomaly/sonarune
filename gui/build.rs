//! Turns the messages the WebView app already has (`messages/*.json`) into the
//! `Tr` global: every `Tr.<key>` named in `ui/` becomes a property, filled per
//! locale at runtime.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

fn scan(dir: &Path, keys: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan(&path, keys);
        } else if path.extension().is_some_and(|e| e == "slint") {
            let text = std::fs::read_to_string(&path).unwrap();
            for part in text.split("Tr.").skip(1) {
                let key: String = part
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !key.is_empty() {
                    keys.insert(key);
                }
            }
        }
    }
}

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let load = |locale: &str| -> BTreeMap<String, String> {
        let path = format!("../messages/{locale}.json");
        println!("cargo:rerun-if-changed={path}");
        let value: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        value
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
            .collect()
    };
    let (en, de) = (load("en"), load("de"));
    println!("cargo:rerun-if-changed=ui");
    let mut keys = BTreeSet::new();
    scan(Path::new("ui"), &mut keys);

    let mut slint = String::from("export global Tr {\n");
    let mut rust = String::from("fn apply_tr(tr: &crate::Tr, german: bool) {\n");
    for key in &keys {
        let english = en
            .get(key)
            .unwrap_or_else(|| panic!("messages/en.json has no \"{key}\""));
        let german = de.get(key).unwrap_or(english);
        let literal = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
        };
        writeln!(
            slint,
            "    in property <string> {key}: \"{}\";",
            literal(english)
        )
        .unwrap();
        if german == english {
            writeln!(rust, "    tr.set_{key}({english:?}.into());").unwrap();
        } else {
            writeln!(
                rust,
                "    tr.set_{key}(if german {{ {german:?} }} else {{ {english:?} }}.into());"
            )
            .unwrap();
        }
    }
    slint.push_str("}\n");
    rust.push_str("}\n");
    // Plurals and messages with parameters are formatted in Rust.
    rust.push_str("fn message(key: &str, german: bool) -> Option<&'static str> {\n");
    rust.push_str("    Some(match (key, german) {\n");
    for (key, english) in &en {
        let german = de.get(key).unwrap_or(english);
        writeln!(rust, "        ({key:?}, false) => {english:?},").unwrap();
        writeln!(rust, "        ({key:?}, true) => {german:?},").unwrap();
    }
    rust.push_str("        _ => return None,\n    })\n}\n");

    std::fs::write(format!("{out}/tr.slint"), slint).unwrap();
    std::fs::write(format!("{out}/tr.rs"), rust).unwrap();

    let config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![out.into()])
        .with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/main.slint", config).unwrap();
}
