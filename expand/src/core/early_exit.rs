use super::PromotedCalls;
use super::macro_arguments::MacroArguments;
use super::template_expression::TemplateExpression;
use super::template_tokens::Unsupported;

pub(super) struct EarlyExit;

impl EarlyExit {
    pub(super) fn may_happen_in(expression: &Result<TemplateExpression, Unsupported>) -> bool {
        expression
            .as_ref()
            .map_or(true, Self::calls_an_unknown_macro)
    }

    fn calls_an_unknown_macro(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Macro(path, arguments, _) => {
                !Self::is_known(path, expression)
                    || arguments.as_ref().map_or(true, |arguments| {
                        arguments.iter().any(Self::calls_an_unknown_macro)
                    })
            }
            _ => expression
                .children()
                .into_iter()
                .any(Self::calls_an_unknown_macro),
        }
    }

    fn is_known(path: &[&str], call: &TemplateExpression) -> bool {
        MacroArguments::evaluates_each(path) || PromotedCalls::value(call).is_some()
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ParsedTemplate;

    struct ExitFixture;

    impl ExitFixture {
        fn may_exit(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            template.operation().may_exit_early()
        }
    }

    #[test]
    fn a_template_that_knave_reads_never_exits() {
        for text in [
            "{0} + {1}",
            "{0}.max({1})",
            "std::format!(\"{{}}?\", {0})",
            "vec![{0}, {1}]",
            "stringify!({0})",
            "stringify!({0}?)",
        ] {
            assert!(!ExitFixture::may_exit(text), "{text}");
        }
    }

    #[test]
    fn a_template_that_may_leave_the_function_exits() {
        for text in [
            "return {0}",
            "vec![return {0}]",
            "{{ if {0} {{ break }} 1 }}",
            "{{ if {0} {{ continue }} 1 }}",
            "{0}?",
            "vec![{0}?; 2]",
            "vec![{0}; 2]",
            "vec![return_early!({0}); 2]",
            "vec![bail!({0})]",
            "{{ let x = {0}; bail!(x) }}",
            "{{ while {0} {{}} }}",
        ] {
            assert!(ExitFixture::may_exit(text), "{text}");
        }
    }
}
