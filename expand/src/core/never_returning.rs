use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct NeverReturning;

impl NeverReturning {
    const MACRO_MARK: char = '!';
    const MACROS: [&'static str; 4] = ["panic", "todo", "unimplemented", "unreachable"];
    const EXIT: [&'static str; 3] = ["std", "process", "exit"];

    pub fn may_be_written_in(text: &str) -> bool {
        Self::names_a_macro(text) || text.contains(Self::EXIT[2])
    }

    pub fn is_written_in(template: &ParsedTemplate) -> bool {
        (template.operation().expression()).is_ok_and(Self::is)
    }

    fn names_a_macro(text: &str) -> bool {
        text.contains(Self::MACRO_MARK) && Self::MACROS.iter().any(|name| text.contains(name))
    }

    fn is(expression: &TemplateExpression) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Macro(path, ..) => Self::is_macro(path),
            TemplateExpression::Call(callee, _) => Self::is_exit(callee.unwrapped()),
            TemplateExpression::Block(statements) => statements.iter().any(Self::is),
            TemplateExpression::If(_, then, Some(otherwise)) => {
                Self::is(then) && Self::is(otherwise)
            }
            TemplateExpression::Match(_, arms) => arms.iter().all(Self::is),
            _ => false,
        }
    }

    fn is_exit(callee: &TemplateExpression) -> bool {
        matches!(callee, TemplateExpression::Path(path) if *path == Self::EXIT)
    }

    fn is_macro(path: &[&str]) -> bool {
        match path {
            [name] | ["std" | "core", name] => Self::MACROS.contains(name),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NeverReturning;
    use crate::core::ParsedTemplate;

    struct WrittenTemplate;

    impl WrittenTemplate {
        fn never_returns(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let is_written = NeverReturning::is_written_in(&template);
            assert!(!is_written || NeverReturning::may_be_written_in(text));
            is_written
        }
    }

    #[test]
    fn a_macro_that_panics_and_the_exit_of_the_process_never_return() {
        for text in [
            "panic!()",
            "panic!(\"{{}}\", {0})",
            "unreachable!()",
            "todo!()",
            "unimplemented!()",
            "std::panic!()",
            "core::panic!()",
            "std::process::exit({0})",
            "(panic!())",
        ] {
            assert!(WrittenTemplate::never_returns(text), "{text}");
        }
    }

    #[test]
    fn another_macro_or_call_may_return() {
        for text in [
            "println!()",
            "other::panic!()",
            "crate::rt::exit({0})",
            "exit({0})",
            "{0}",
            "|| panic!()",
            "Some(panic!())",
        ] {
            assert!(!WrittenTemplate::never_returns(text), "{text}");
        }
    }

    #[test]
    fn a_block_never_returns_when_one_of_its_statements_does_not() {
        assert!(WrittenTemplate::never_returns(
            "{{ eprintln!(\"a\"); std::process::exit(2) }}"
        ));
        assert!(!WrittenTemplate::never_returns("{{ eprintln!(\"a\"); 2 }}"));
    }

    #[test]
    fn a_branch_never_returns_when_no_arm_does() {
        for text in [
            "if {0} {{ panic!() }} else {{ todo!() }}",
            "match {0} {{ 0 => panic!(), _ => todo!() }}",
        ] {
            assert!(WrittenTemplate::never_returns(text), "{text}");
        }
        for text in [
            "if {0} {{ panic!() }}",
            "if {0} {{ panic!() }} else {{ 1 }}",
            "if {0} {{ 1 }} else {{ panic!() }}",
            "match {0} {{ 0 => panic!(), _ => 1 }}",
        ] {
            assert!(!WrittenTemplate::never_returns(text), "{text}");
        }
    }

    #[test]
    fn a_text_without_a_macro_that_panics_or_an_exit_needs_no_reading() {
        for text in ["{0}.len() + 1", "vec![{0}]", "panic_count({0})"] {
            assert!(!NeverReturning::may_be_written_in(text), "{text}");
        }
    }

    #[test]
    fn a_template_that_the_parser_cannot_read_may_return() {
        assert!(!WrittenTemplate::never_returns("loop {{ panic!() }}"));
    }
}
