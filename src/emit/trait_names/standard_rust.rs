use knave_expand::rust_prelude::RustPrelude;

use crate::core::PrimitiveType;
use crate::emit::runtime::EmittedCode;

pub(super) struct StandardRust;

impl StandardRust {
    const PATH_SEPARATOR: &'static str = "::";
    const ASSOCIATED_TYPE_BINDING: char = '=';
    const BOUND_START: char = ':';
    const LIFETIME_START: char = '\'';
    const ROOTS: [&'static str; 3] = ["std", "core", "alloc"];
    const KEYWORDS: [&'static str; 10] = [
        "_", "as", "const", "dyn", "extern", "fn", "for", "impl", "mut", "unsafe",
    ];
    const MACROS: [&'static str; 20] = [
        "assert",
        "assert_eq",
        "assert_ne",
        "concat",
        "debug_assert",
        "env",
        "eprint",
        "eprintln",
        "format",
        "format_args",
        "matches",
        "option_env",
        "panic",
        "print",
        "println",
        "todo",
        "unreachable",
        "vec",
        "write",
        "writeln",
    ];

    pub fn surely_holds_all_of(text: &str) -> bool {
        text.split_inclusive(Self::ASSOCIATED_TYPE_BINDING)
            .map(Self::without_a_bound_associated_type)
            .flat_map(|part| part.split(Self::is_between_paths))
            .map(|path| path.trim_end_matches(Self::BOUND_START))
            .filter(|path| !path.is_empty())
            .all(Self::surely_holds)
    }

    pub fn surely_holds_each_path_of(text: &str) -> bool {
        text.split(Self::is_between_paths)
            .filter(|word| word.contains(Self::PATH_SEPARATOR))
            .all(Self::surely_holds)
    }

    pub fn is_a_root(word: &str) -> bool {
        Self::ROOTS.contains(&word)
    }

    pub fn is_the_runtime(word: &str) -> bool {
        word == EmittedCode::RUNTIME_MODULE
    }

    pub fn defines_the_macro(name: &str) -> bool {
        Self::MACROS.contains(&name)
    }

    pub fn words(text: &str) -> impl Iterator<Item = &str> {
        text.split(|character| !Self::is_in_a_word(character))
            .filter(|word| !word.is_empty())
    }

    pub fn last_word(text: &str) -> &str {
        text.rsplit(|character| !Self::is_in_a_word(character))
            .next()
            .unwrap_or_default()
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
        let root = path.split(Self::PATH_SEPARATOR).next().unwrap_or(path);
        path.starts_with(EmittedCode::RUNTIME_PATH)
            || Self::is_a_root(root)
            || Self::is_a_word_of_rust(root)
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
            "crate::Pattern",
            "Pattern",
            "Box<dyn Iterator<Item = Pattern>>",
            "<Vec<i64> as IntoIterator>::Item",
        ] {
            assert!(!StandardRust::surely_holds_all_of(text), "{text}");
        }
    }
}
