//! Comma-separated names in the metadata editor (the WebView app's
//! `lib/metadataNames.ts`): a name the item already has stays whole, comma and
//! all; everything else is split on commas.

pub fn split(text: &str, known: &[String]) -> Vec<String> {
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    let mut whole: Vec<(&str, Vec<&str>)> = known
        .iter()
        .map(|name| {
            let name = name.trim();
            (name, name.split(',').map(str::trim).collect::<Vec<_>>())
        })
        .filter(|(_, pieces)| pieces.len() > 1)
        .collect();
    // The longest first, so that the one covering most of the text wins.
    whole.sort_by_key(|(_, pieces)| std::cmp::Reverse(pieces.len()));

    let mut names: Vec<String> = Vec::new();
    let mut index = 0;
    while index < parts.len() {
        let found = whole
            .iter()
            .find(|(_, pieces)| parts[index..].starts_with(pieces));
        let (name, used) = found.map_or((parts[index], 1), |(name, pieces)| (*name, pieces.len()));
        let lower = name.to_lowercase();
        if !name.is_empty() && !names.iter().any(|n| n.to_lowercase() == lower) {
            names.push(name.to_string());
        }
        index += used;
    }
    names
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn commas_separate_unless_the_item_has_the_name() {
        assert_eq!(
            split(" Rock,Jazz , ,rock, Blues ", &[]),
            ["Rock", "Jazz", "Blues"]
        );
        let known = ["Earth, Wind & Fire".to_string()];
        assert_eq!(
            split("Earth, Wind & Fire, Ramsey Lewis", &known),
            ["Earth, Wind & Fire", "Ramsey Lewis"]
        );
        assert_eq!(split("Earth, Wind & Fire", &[]), ["Earth", "Wind & Fire"]);
        assert!(split("", &known).is_empty());
    }
}
