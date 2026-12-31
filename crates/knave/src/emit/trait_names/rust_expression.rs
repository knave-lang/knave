use super::filled_template::FilledTemplate;
use super::standard_rust::StandardRust;
use crate::core::{ParsedTemplate, RustNames};

pub(super) struct RustExpression {
    text: String,
}

impl RustExpression {
    const METHOD_DEFINERS: [&'static str; 3] = ["impl", "macro_rules", "trait"];

    pub fn of(template: &str) -> Self {
        let template = ParsedTemplate::parse(template).expect("the expansion checked the template");
        Self {
            text: FilledTemplate::text(&template),
        }
    }

    pub fn is_surely_standard(&self) -> bool {
        RustNames::of(&self.text).is_ok_and(|names| {
            Self::surely_defines_no_method(&names)
                && Self::surely_names_only_the_standard_library(&names)
        })
    }

    fn surely_defines_no_method(names: &RustNames) -> bool {
        !(Self::METHOD_DEFINERS.iter()).any(|definer| names.include_the_word(definer))
    }

    fn surely_names_only_the_standard_library(names: &RustNames) -> bool {
        let mut paths = names.in_paths();
        let mut macros = names.of_called_macros();
        paths.all(|name| StandardRust::surely_holds(&name))
            && macros.all(StandardRust::holds_all_code_of_the_macro)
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
            "{{ use core::fmt::*; {0} }}",
            "{{ use crate::rt::Shown; {0} }}",
            "{{ use std::{{fmt::Write, io}}; {0} }}",
            "std::mem::size_of::<Parcel>()",
            "dbg!({0})",
            "unimplemented!()",
            "std::thread_local! {{ static HELD: i64 = 1 }}",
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
            "marked! ({0})",
            "include!(\"marked.rs\")",
            "include! (\"marked.rs\")",
            "println!(\"{{}}\", finder::mark({0}))",
            "println!(\"{{}}\", {{ use finder::Marked; {0} }})",
            "Vec::<finder::Tag>::new()",
            "Vec::<Tag>::new()",
            "<i64 as finder::Marked>::mark({0})",
            "<i64 as Marked>::mark({0})",
            "{{ use std::fmt; use finder::Marked; {0} }}",
            "{{ use {{std::fmt, finder}}; {0} }}",
            "crate::Marked::mark({0})",
            "f(['\\x00','\"'], {{ use finder::Marked; {0} }}, ['\\x00','\"'])",
        ] {
            assert!(!RustExpression::of(text).is_surely_standard(), "{text}");
        }
    }

    #[test]
    fn a_template_whose_separator_follows_no_segment_is_not_surely_standard() {
        for text in [
            "{{ use ::{{finder::Marked}}; {0} }}",
            "{{ use ::core::fmt::*; {0} }}",
            "Vec::<i64>::new()",
            "<i64 as Default>::default()",
        ] {
            assert!(!RustExpression::of(text).is_surely_standard(), "{text}");
        }
    }

    #[test]
    fn a_string_and_a_comment_name_no_crate() {
        for text in [
            "{0}.expect(\"use a number\")",
            "{0}.expect(\"no impl\")",
            "{0}.expect(\"a::b\")",
            "{0} /* use this */",
        ] {
            assert!(RustExpression::of(text).is_surely_standard(), "{text}");
        }
    }

    #[test]
    fn a_template_that_the_lexer_cannot_read_is_not_surely_standard() {
        for text in ["{0}.expect(\"a", "{0} /* a"] {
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
