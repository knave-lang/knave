use super::filled_template::FilledTemplate;
use super::standard_rust::StandardRust;
use crate::core::{ParsedTemplate, RustNames};

pub(super) struct RustTypeText {
    text: String,
}

impl RustTypeText {
    pub fn of(template: &ParsedTemplate) -> Self {
        Self {
            text: FilledTemplate::text(template),
        }
    }

    pub fn of_path(path: &str) -> Self {
        Self {
            text: path.to_string(),
        }
    }

    pub fn is_surely_standard(&self) -> bool {
        RustNames::of(&self.text)
            .is_ok_and(|names| names.all().all(|name| StandardRust::surely_holds(&name)))
    }
}

#[cfg(test)]
mod tests {
    use super::RustTypeText;
    use crate::core::ParsedTemplate;

    #[test]
    fn a_text_of_the_standard_library_surely_names_it() {
        for text in [
            "Vec<{0}>",
            "({0}, {1})",
            "[u8; 4]",
            "std::time::Duration",
            "std::collections::hash_map::HashMap<i64, i64>",
            "Box<dyn Fn(&'static str) -> String>",
            "extern \"C\" fn(i64) -> i64",
            "crate::rt::Number",
            "Box<dyn Iterator<Item = i64>>",
            "std::ops::Range<i64>: Iterator<Item = i64>",
            "Vec<i64 /* finder::Pattern */>",
        ] {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            assert!(RustTypeText::of(&template).is_surely_standard(), "{text}");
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
            "Box<dyn Fn() -> ::finder::Pattern>",
            "<finder::Patterns as IntoIterator>::Item",
            "<Vec<i64> as finder::Held>::Item",
            "&'static (dyn for<'a> ::finder::Held<'a>)",
            "Box<dyn for<'a> Fn(&'a ::finder::Guard)>",
            "[u8; (i64::MAX < 3 && 4 > ::finder::LOW) as usize]",
            "::core::cell::Cell<i64>",
            "<Vec<i64> as IntoIterator>::Item",
            "Vec<i64> /* finder",
        ] {
            assert!(!RustTypeText::of_path(text).is_surely_standard(), "{text}");
        }
    }
}
