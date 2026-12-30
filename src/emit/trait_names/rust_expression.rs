use super::standard_rust::StandardRust;
use crate::core::{ParsedTemplate, Piece};

pub(super) struct RustExpression {
    text: String,
}

impl RustExpression {
    const FILLED_PLACEHOLDER: &'static str = "_";
    const TURBOFISH_START: &'static str = "::<";
    const TYPE_ARGUMENTS_START: &'static str = "<";
    const MACRO_CALL: char = '!';
    const MACRO_INPUT_STARTS: [char; 3] = ['(', '[', '{'];
    const IMPORT_KEYWORD: &'static str = "use";
    const CRATE_KEYWORD: &'static str = "crate";
    const METHOD_DEFINERS: [&'static str; 3] = ["impl", "macro_rules", "trait"];

    pub fn of(template: &str) -> Self {
        let template = ParsedTemplate::parse(template).expect("the expansion checked the template");
        let pieces = template.pieces().iter().map(|piece| match piece {
            Piece::Literal(text) => text.as_str(),
            _ => Self::FILLED_PLACEHOLDER,
        });
        let text: String = pieces.collect();
        Self {
            text: text.replace(Self::TURBOFISH_START, Self::TYPE_ARGUMENTS_START),
        }
    }

    pub fn is_surely_standard(&self) -> bool {
        self.surely_defines_no_method()
            && self.surely_imports_only_the_standard_library()
            && StandardRust::surely_holds_each_path_of(&self.text)
            && self.called_macros().all(StandardRust::defines_the_macro)
    }

    fn surely_defines_no_method(&self) -> bool {
        !self
            .words()
            .any(|word| Self::METHOD_DEFINERS.contains(&word))
    }

    fn surely_imports_only_the_standard_library(&self) -> bool {
        let next_words = self.words().skip(1);
        self.words().zip(next_words).all(|(word, next)| match word {
            Self::IMPORT_KEYWORD => next == Self::CRATE_KEYWORD || StandardRust::is_a_root(next),
            Self::CRATE_KEYWORD => StandardRust::is_the_runtime(next),
            _ => true,
        })
    }

    fn called_macros(&self) -> impl Iterator<Item = &str> {
        (self.text.match_indices(Self::MACRO_CALL))
            .filter(|(position, call)| {
                self.text[position + call.len()..].starts_with(Self::MACRO_INPUT_STARTS)
            })
            .map(|(position, _)| StandardRust::last_word(&self.text[..position]))
            .filter(|name| !name.is_empty())
    }

    fn words(&self) -> impl Iterator<Item = &str> {
        StandardRust::words(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::RustExpression;

    #[test]
    fn a_template_of_the_standard_library_is_surely_standard() {
        for text in [
            "{0} + {1}",
            "!{0}",
            "!({0} > {1})",
            "{0} != {1}",
            "{0}.grow({1})",
            "{0}.parse::<i64>()",
            "{a}::from({0})",
            "String::new()",
            "std::process::exit(2)",
            "crate::rt::length({0})",
            "vec![{0}; 2]",
            "println!(\"hello! {{}}\", {0})",
            "std::format!(\"<{{}}>\", {0})",
            "{{ use std::fmt::{{self, Write}}; {0} }}",
            "{{ use ::core::fmt::*; {0} }}",
            "{{ use crate::rt::Shown; {0} }}",
        ] {
            assert!(RustExpression::of(text).is_surely_standard(), "{text}");
        }
    }

    #[test]
    fn a_template_that_may_name_a_crate_is_not_surely_standard() {
        for text in [
            "finder::Marked::mark(&{0})",
            "finder :: mark({0})",
            "{0}.collect::<finder::Marks>()",
            "{{ use finder::Marked; {0} }}",
            "{{ use finder::{{Marked}}; {0} }}",
            "{{ use {{finder::Marked}}; {0} }}",
            "{{ use finder::*; {0} }}",
            "{{ use finder as std; {0} }}",
            "{{ use crate::*; {0} }}",
            "{{ use super::*; {0} }}",
            "{{ extern crate finder as std; {0} }}",
            "finder::marked!({0})",
            "marked!({0})",
            "include!(\"marked.rs\")",
        ] {
            assert!(!RustExpression::of(text).is_surely_standard(), "{text}");
        }
    }

    #[test]
    fn a_template_that_defines_a_method_is_not_surely_standard() {
        for text in [
            "{{ macro_rules! own {{ () => {{ {0} }} }} own!() }}",
            "{{ trait Own {{ fn own(&self) {{}} }} {0} }}",
            "{{ impl Parcel {{ fn own(&self) {{}} }} {0} }}",
        ] {
            assert!(!RustExpression::of(text).is_surely_standard(), "{text}");
        }
    }
}
