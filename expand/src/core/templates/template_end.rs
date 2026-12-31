use crate::core::ParsedTemplate;
use crate::core::expression_operators::BinaryOperator;
use crate::core::macro_arguments::MacroArguments;
use crate::core::primitive::PrimitiveType;
use crate::core::template_expression::TemplateExpression;
use crate::rust_prelude::RustPrelude;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TemplateEnd {
    GoesOn,
    Unknown,
    Stops,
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
        Self::may_call_a_stopping_macro(text) || Self::may_name_a_stopping_function(text)
    }

    fn may_call_a_stopping_macro(text: &str) -> bool {
        text.match_indices('!').any(|(at, _)| {
            let before = text[..at].trim_end();
            (Self::STOPPING_MACROS.iter()).any(|name| before.ends_with(name))
        })
    }

    fn may_name_a_stopping_function(text: &str) -> bool {
        text.match_indices(':').any(|(at, _)| {
            let after = text[at + 1..].trim_start();
            (Self::STOPPING_FUNCTIONS.iter()).any(|[_, name]| after.starts_with(name))
        })
    }

    pub fn of(template: &ParsedTemplate) -> Self {
        (template.operation().expression()).map_or(Self::Unknown, Self::of_expression)
    }

    fn of_expression(expression: &TemplateExpression) -> Self {
        match expression {
            TemplateExpression::Placeholder(_)
            | TemplateExpression::Literal(_)
            | TemplateExpression::Path(_)
            | TemplateExpression::Closure(_) => Self::GoesOn,
            TemplateExpression::Reference { .. }
            | TemplateExpression::Unary(..)
            | TemplateExpression::Cast(..)
            | TemplateExpression::Field(_)
            | TemplateExpression::Group(_)
            | TemplateExpression::Let(_)
            | TemplateExpression::Index(..)
            | TemplateExpression::Assignment(..)
            | TemplateExpression::Block(_)
            | TemplateExpression::Tuple(_)
            | TemplateExpression::Array(_) => Self::of_each(expression.children()),
            TemplateExpression::Binary(operator, left, right) => {
                let right = Self::of_operand(*operator, right);
                Self::of_expression(left).max(right)
            }
            TemplateExpression::Call(callee, _) => {
                Self::of_callee(callee).max(Self::of_each(expression.children()))
            }
            TemplateExpression::MethodCall(..) => {
                Self::Unknown.max(Self::of_each(expression.children()))
            }
            TemplateExpression::Macro(path, arguments) => {
                let evaluated = arguments.as_deref().map_or(Self::Unknown, Self::of_each);
                Self::of_macro(path).max(evaluated)
            }
            TemplateExpression::If(condition, ..) | TemplateExpression::Match(condition, _) => {
                Self::of_expression(condition).max(Self::of_branches(expression))
            }
        }
    }

    fn of_branches(choice: &TemplateExpression) -> Self {
        let without_else = matches!(choice, TemplateExpression::If(_, _, None));
        let branches = choice.children().into_iter().skip(1);
        let ends: Vec<Self> = (branches.map(Self::of_expression))
            .chain(without_else.then_some(Self::GoesOn))
            .collect();
        Self::of_one_among(&ends)
    }

    fn of_operand(operator: BinaryOperator, right: &TemplateExpression) -> Self {
        let right = Self::of_expression(right);
        if operator.short_circuits() {
            Self::of_one_among(&[right, Self::GoesOn])
        } else {
            right
        }
    }

    fn of_each<'e, 't: 'e>(parts: impl IntoIterator<Item = &'e TemplateExpression<'t>>) -> Self {
        (parts.into_iter().map(Self::of_expression).max()).unwrap_or(Self::GoesOn)
    }

    fn of_one_among(branches: &[Self]) -> Self {
        if branches.iter().all(|end| *end == Self::Stops) {
            Self::Stops
        } else if branches.contains(&Self::Unknown) {
            Self::Unknown
        } else {
            Self::GoesOn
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

    fn of_callee(callee: &TemplateExpression) -> Self {
        match callee.unwrapped() {
            TemplateExpression::Path(path) => Self::of_function(path),
            _ => Self::Unknown,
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
    fn a_text_may_stop_only_if_it_may_call_a_stop() {
        for text in ["{0}.or_else(|_| panic !())", "std::process:: exit(1)"] {
            assert!(TemplateEnd::may_stop(text), "{text}");
        }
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
    fn a_statement_that_stops_ends_its_block_at_any_place() {
        EndFixture::each_ends(
            TemplateEnd::Stops,
            &[
                "{{ println!(\"bye\"); std::process::exit(1) }}",
                "{{ panic!(\"no\"); }}",
                "({{ {{ todo!() }} }})",
                "{{ panic!(\"x\"); 0 }}",
                "{{ let x = panic!(\"x\"); x }}",
                "{{ outside::log(); panic!() }}",
                "{{ panic!(); outside::log() }}",
            ],
        );
        EndFixture::each_ends(TemplateEnd::GoesOn, &["{{ }}", "{{ {0}; {1} }}"]);
    }

    #[test]
    fn a_part_that_always_runs_gives_its_end_to_the_whole() {
        for (part, end) in [
            ("todo!()", TemplateEnd::Stops),
            ("outside::stop()", TemplateEnd::Unknown),
            ("{1}", TemplateEnd::GoesOn),
        ] {
            let texts = [
                format!("&{part}"),
                format!("-{part}"),
                format!("{part} as i64"),
                format!("{part}.0"),
                format!("({part})"),
                format!("{part} + {{0}}"),
                format!("{{0}} + {part}"),
                format!("{part} && {{0}}"),
                format!("{part}[{{0}}]"),
                format!("{{0}}[{part}]"),
                format!("{{0}} = {part}"),
                format!("*{part} = {{0}}"),
                format!("({{0}}, {part})"),
                format!("[{{0}}, {part}]"),
                format!("Some({part})"),
                format!("println!(\"{{{{}}}}\", {part})"),
                format!("if {part} {{{{ 1 }}}} else {{{{ 2 }}}}"),
                format!("match {part} {{{{ _ => 1 }}}}"),
            ];
            EndFixture::each_ends(end, &texts.each_ref().map(String::as_str));
        }
    }

    #[test]
    fn a_text_stops_after_a_choice_only_if_every_branch_stops() {
        EndFixture::each_ends(
            TemplateEnd::Stops,
            &[
                "if {0} {{ std::process::exit(0) }} else {{ std::process::exit(1) }}",
                "if {0} {{ todo!() }} else if {1} {{ todo!() }} else {{ todo!() }}",
                "match {0} {{ true => panic!(\"a\"), false => panic!(\"b\") }}",
            ],
        );
        EndFixture::each_ends(
            TemplateEnd::GoesOn,
            &[
                "if {0} {{ panic!() }}",
                "if {0} {{ panic!() }} else {{ 1 }}",
                "if {0} {{ 1 }} else {{ panic!() }}",
                "match {0} {{ 0 => panic!(), _ => 1 }}",
                "{0} && panic!()",
                "{0} || panic!()",
            ],
        );
    }

    #[test]
    fn a_choice_with_an_unknown_branch_has_an_unknown_end() {
        EndFixture::each_ends(
            TemplateEnd::Unknown,
            &[
                "if {0} {{ outside::stop() }}",
                "if {0} {{ outside::stop() }} else {{ panic!() }}",
                "if {0} {{ 1 }} else {{ outside::stop() }}",
                "match {0} {{ 0 => outside::stop(), _ => 1 }}",
                "{0} && outside::stop()",
            ],
        );
    }

    #[test]
    fn a_call_through_a_value_has_an_unknown_end() {
        EndFixture::each_ends(
            TemplateEnd::Unknown,
            &["{0}.stop()", "{0}.len()", "{0}()", "(|| panic!())()"],
        );
        EndFixture::each_ends(
            TemplateEnd::Stops,
            &["{0}.push(panic!())", "panic!().len()", "(todo!())({0})"],
        );
    }

    #[test]
    fn arguments_that_knave_cannot_read_have_an_unknown_end() {
        EndFixture::each_ends(TemplateEnd::Unknown, &["vec![{0}; 2]"]);
        EndFixture::each_ends(TemplateEnd::Stops, &["panic!(\"{{x}}\", x = {0})"]);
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
                "|| panic!()",
                "std::iter::once_with(|| panic!())",
                "std::f64::consts::PI",
                "-1.5",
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
