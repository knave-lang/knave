use knave_expand::rust_prelude::RustPrelude;

use crate::core::PrimitiveType;

pub(super) struct StandardRust;

impl StandardRust {
    const PATH_SEPARATOR: &'static str = "::";
    const ASSOCIATED_TYPE_BINDING: char = '=';
    const BOUND_START: char = ':';
    const LIFETIME_START: char = '\'';
    const ROOTS: [&'static str; 4] = ["std", "core", "alloc", "crate"];
    const KEYWORDS: [&'static str; 9] = [
        "as", "const", "dyn", "extern", "fn", "for", "impl", "mut", "unsafe",
    ];

    pub fn surely_holds_all_of(text: &str) -> bool {
        text.split_inclusive(Self::ASSOCIATED_TYPE_BINDING)
            .map(Self::without_a_bound_associated_type)
            .flat_map(|part| part.split(Self::is_between_paths))
            .map(|path| path.trim_end_matches(Self::BOUND_START))
            .filter(|path| !path.is_empty())
            .all(Self::surely_holds)
    }

    fn without_a_bound_associated_type(part: &str) -> &str {
        part.strip_suffix(Self::ASSOCIATED_TYPE_BINDING)
            .map_or(part, |before| {
                before.trim_end().trim_end_matches(Self::is_in_a_word)
            })
    }

    fn is_between_paths(character: char) -> bool {
        !Self::is_in_a_word(character)
            && ![Self::BOUND_START, Self::LIFETIME_START].contains(&character)
    }

    fn is_in_a_word(character: char) -> bool {
        character.is_alphanumeric() || character == '_'
    }

    fn surely_holds(path: &str) -> bool {
        let path = path.strip_prefix(Self::PATH_SEPARATOR).unwrap_or(path);
        match path.split_once(Self::PATH_SEPARATOR) {
            Some((root, _)) => Self::ROOTS.contains(&root),
            None => Self::is_a_word_of_rust(path),
        }
    }

    fn is_a_word_of_rust(word: &str) -> bool {
        word.starts_with(|first: char| first == Self::LIFETIME_START || first.is_ascii_digit())
            || Self::KEYWORDS.contains(&word)
            || RustPrelude::holds(word)
            || PrimitiveType::named_in_rust(word).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::StandardRust;

    #[test]
    fn a_text_of_the_standard_library_surely_names_it() {
        for text in [
            "Vec<>",
            "(, )",
            "[u8; 4]",
            "std::time::Duration",
            "std::collections::hash_map::HashMap<i64, i64>",
            "::core::cell::Cell<i64>",
            "Box<dyn Fn(&'static str) -> String>",
            "crate::rt::Number",
            "Box<dyn Iterator<Item = i64>>",
            "std::ops::Range<i64>: Iterator<Item = i64>",
        ] {
            assert!(StandardRust::surely_holds_all_of(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_names_a_crate_or_an_unknown_word_is_not_surely_standard() {
        for text in [
            "finder::Pattern",
            "::finder::Pattern",
            "std::sync::Arc<finder::Pattern>",
            "Pattern",
            "Box<dyn Iterator<Item = Pattern>>",
            "<Vec<i64> as IntoIterator>::Item",
        ] {
            assert!(!StandardRust::surely_holds_all_of(text), "{text}");
        }
    }
}
