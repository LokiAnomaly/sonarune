//! Recent searches, per server and account.

use crate::backend::core;
use crate::pages::account_key;

const KEY: &str = "slint.search_history";
const MAX: usize = 8;

/// `term` first, without its earlier copies in any case.
fn with(mut list: Vec<String>, term: &str) -> Vec<String> {
    let term = term.trim();
    if term.is_empty() {
        return list;
    }
    list.retain(|t| t.to_lowercase() != term.to_lowercase());
    list.insert(0, term.to_string());
    list.truncate(MAX);
    list
}

pub fn searches() -> Vec<String> {
    core()
        .state
        .store
        .get(&account_key(KEY))
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

pub fn remember(term: &str) {
    if term.trim().is_empty() {
        return;
    }
    let list = with(searches(), term);
    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
    if let Err(e) = core().state.store.set(&account_key(KEY), &json) {
        tracing::warn!("saving the search history failed: {e}");
    }
}

pub fn forget() {
    if let Err(e) = core().state.store.delete(&account_key(KEY)) {
        tracing::warn!("clearing the search history failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::with;

    #[test]
    fn the_newest_search_comes_first_and_the_list_is_short() {
        let list = (0..10).fold(Vec::new(), |list, n| with(list, &n.to_string()));
        assert_eq!(list.len(), 8);
        assert_eq!(list[0], "9");
        let list = with(with(list, "Blue"), "blue ");
        assert_eq!(&list[..2], ["blue", "9"]);
        assert_eq!(with(list.clone(), "  "), list);
    }
}
