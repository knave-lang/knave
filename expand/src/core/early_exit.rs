use super::PromotedCalls;
use super::macro_arguments::MacroArguments;
use super::template_expression::TemplateExpression;
use super::template_tokens::Unsupported;

pub(super) struct EarlyExit;

impl EarlyExit {
    pub(super) fn may_happen_in(expression: &Result<TemplateExpression, Unsupported>) -> bool {
        (expression.as_ref()).map_or(true, |expression| expression.any(&Self::may_happen_at))
    }

    pub(super) fn may_leave_the_template(expression: &TemplateExpression) -> bool {
        !matches!(expression, TemplateExpression::Closure(_))
            && (Self::may_happen_at(expression)
                || (expression.children().into_iter()).any(Self::may_leave_the_template))
    }

    pub(super) fn is_unread_macro(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Macro(path, arguments) => {
                !Self::is_known(path, expression) || arguments.is_err()
            }
            _ => false,
        }
    }

    fn may_happen_at(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Exit(_) => true,
            TemplateExpression::Macro(_, arguments) => {
                Self::is_unread_macro(expression)
                    || (arguments.iter().flatten())
                        .any(|argument| argument.any(&Self::may_happen_at))
            }
            _ => false,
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
            "vec![{0}; 2]",
            "{0}[..]",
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
            "{{ {0} = 1; return; }}",
            "vec![{0}?]",
            "vec![for _ in {0} {{}}]",
            "vec![{0}?; 2]",
            "vec![return_early!({0}); 2]",
            "vec![bail!({0})]",
            "{{ let x = {0}; bail!(x) }}",
            "{{ while {0} {{}} }}",
        ] {
            assert!(ExitFixture::may_exit(text), "{text}");
        }
    }
}
