use crate::core::ParsedTemplate;
use crate::core::macro_arguments::MacroArguments;
use crate::core::primitive::PrimitiveType;
use crate::core::template_expression::TemplateExpression;
use crate::rust_prelude::RustPrelude;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateEnd {
    GoesOn,
    Stops,
    Unknown,
}

impl TemplateEnd {
    const STOPPING_MACROS: [&'static str; 4] = ["panic", "todo", "unimplemented", "unreachable"];
    const STOPPING_FUNCTIONS: [[&'static str; 2]; 6] = [
        ["process", "exit"],
        ["process", "abort"],
        ["panic", "resume_unwind"],
        ["panic", "panic_any"],
        ["alloc", "handle_alloc_error"],
        ["hint", "unreachable_unchecked"],
    ];
    const RUNTIME: [&'static str; 2] = ["crate", "rt"];

    pub fn may_stop(text: &str) -> bool {
        text.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
            .any(Self::names_a_stop)
    }

    fn names_a_stop(word: &str) -> bool {
        Self::STOPPING_MACROS.contains(&word)
            || (Self::STOPPING_FUNCTIONS.iter()).any(|[_, function]| *function == word)
    }

    pub fn of(template: &ParsedTemplate) -> Self {
        (template.operation().expression()).map_or(Self::Unknown, Self::of_expression)
    }

    fn of_expression(expression: &TemplateExpression) -> Self {
        match expression.unwrapped() {
            TemplateExpression::Macro(path, _) => Self::of_macro(path),
            TemplateExpression::Call(callee, _) => Self::of_call(callee),
            TemplateExpression::Block(statements) => {
                (statements.last()).map_or(Self::GoesOn, Self::of_expression)
            }
            _ => Self::GoesOn,
        }
    }

    fn of_macro(path: &[&str]) -> Self {
        let name = MacroArguments::standard_name(path);
        if name.is_some_and(|name| Self::STOPPING_MACROS.contains(&name)) {
            Self::Stops
        } else if MacroArguments::evaluates_each(path) {
            Self::GoesOn
        } else {
            Self::Unknown
        }
    }

    fn of_call(callee: &TemplateExpression) -> Self {
        match callee.unwrapped() {
            TemplateExpression::Path(path) => Self::of_function(path),
            _ => Self::GoesOn,
        }
    }

    fn of_function(path: &[&str]) -> Self {
        match path {
            [library, inside @ ..] if MacroArguments::CRATES.contains(library) => {
                Self::of_standard_function(inside)
            }
            _ if path.starts_with(&Self::RUNTIME) || Self::is_known_to_return(path) => Self::GoesOn,
            _ => Self::Unknown,
        }
    }

    fn of_standard_function(inside: &[&str]) -> Self {
        if Self::STOPPING_FUNCTIONS.iter().any(|name| name == inside) {
            Self::Stops
        } else {
            Self::GoesOn
        }
    }

    fn is_known_to_return(path: &[&str]) -> bool {
        let [first, .., last] = path else {
            return path.iter().copied().any(Self::names_a_constructor);
        };
        Self::names_a_constructor(last)
            || RustPrelude::holds(first)
            || PrimitiveType::named_in_rust(first).is_some()
    }

    fn names_a_constructor(name: &str) -> bool {
        name.starts_with(char::is_uppercase)
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateEnd;
    use crate::core::ParsedTemplate;

    struct EndFixture;

    impl EndFixture {
        fn end_of(text: &str) -> TemplateEnd {
            TemplateEnd::of(&ParsedTemplate::parse(text).expect("a valid template"))
        }

        fn each_ends(end: TemplateEnd, texts: &[&str]) {
            for text in texts {
                assert_eq!(Self::end_of(text), end, "{text}");
                assert!(end != TemplateEnd::Stops || TemplateEnd::may_stop(text));
            }
        }
    }

    #[test]
    fn each_macro_and_function_of_the_list_stops() {
        EndFixture::each_ends(
            TemplateEnd::Stops,
            &[
                "panic!(\"no\")",
                "todo!()",
                "unimplemented!()",
                "unreachable!()",
                "std::process::exit({0})",
                "std::process::abort()",
                "std::panic::resume_unwind({0})",
                "std::panic::panic_any({0})",
                "std::alloc::handle_alloc_error({0})",
                "unsafe {{ std::hint::unreachable_unchecked() }}",
            ],
        );
    }

    #[test]
    fn a_text_may_stop_only_if_a_whole_word_names_a_stop() {
        assert!(TemplateEnd::may_stop("{0}.unwrap_or_else(|_| panic!())"));
        for text in ["", "{0}.exit_code()", "panicked({0})", "to_exit!({0})"] {
            assert!(!TemplateEnd::may_stop(text), "{text}");
        }
    }

    #[test]
    fn a_stopping_macro_or_function_stops_through_each_standard_crate() {
        EndFixture::each_ends(
            TemplateEnd::Stops,
            &[
                "std::panic!()",
                "core::panic!()",
                "core::panic::panic_any(1)",
            ],
        );
    }

    #[test]
    fn the_last_expression_of_a_block_decides_how_the_block_ends() {
        EndFixture::each_ends(
            TemplateEnd::Stops,
            &[
                "{{ println!(\"bye\"); std::process::exit(1) }}",
                "{{ panic!(\"no\"); }}",
                "({{ {{ todo!() }} }})",
            ],
        );
        EndFixture::each_ends(TemplateEnd::GoesOn, &["{{ }}", "{{ {0}; {1} }}"]);
    }

    #[test]
    fn a_function_that_is_not_known_to_return_has_an_unknown_end() {
        EndFixture::each_ends(
            TemplateEnd::Unknown,
            &[
                "stop()",
                "process::exit(1)",
                "outside::stop({0})",
                "crate::outside::stop()",
                "<i64 as outside::Stop>::stop()",
                "{{ outside::stop(); }}",
            ],
        );
    }

    #[test]
    fn a_macro_that_is_not_known_to_return_has_an_unknown_end() {
        EndFixture::each_ends(
            TemplateEnd::Unknown,
            &["bail!({0})", "outside::panic!()", "outside::println!({0})"],
        );
    }

    #[test]
    fn a_template_that_knave_cannot_read_has_an_unknown_end() {
        EndFixture::each_ends(
            TemplateEnd::Unknown,
            &[
                "return",
                "loop {{}}",
                "{{ use std::process::exit; exit(1) }}",
            ],
        );
    }

    #[test]
    fn a_template_that_returns_goes_on() {
        EndFixture::each_ends(
            TemplateEnd::GoesOn,
            &[
                "{0}.len()",
                "{0}()",
                "{0}.unwrap_or_else(|| panic!())",
                "if {0} {{ panic!() }}",
                "println!(\"{{}}\", {0})",
                "std::fs::write({0}, {1})",
                "std::process::id()",
                "crate::rt::exit({0})",
                "Some({0})",
                "outside::Wrapper({0})",
                "String::from({0})",
                "Vec::from({0})",
                "i64::from({0})",
            ],
        );
    }
}
