use super::template_places::TemplatePlaces;
use crate::core::TemplateExpression;
use crate::types::PassedCall;

pub struct ExitTemplates<'d> {
    templates: TemplatePlaces<'d>,
}

impl<'d> ExitTemplates<'d> {
    const EXIT_MACROS: [&'static str; 4] = ["panic", "todo", "unimplemented", "unreachable"];
    const EXIT_FUNCTIONS: [[&'static str; 2]; 2] = [["process", "abort"], ["process", "exit"]];

    pub fn new(templates: TemplatePlaces<'d>) -> Self {
        Self { templates }
    }

    pub fn are_run_by(&self, call: PassedCall<'_>) -> bool {
        let mut exits = false;
        self.templates
            .for_each_expression(call, |expression| exits |= Self::is_an_exit(expression));
        exits
    }

    fn is_an_exit(expression: &TemplateExpression<'_>) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Macro(path, _) => {
                (path.last()).is_some_and(|name| Self::EXIT_MACROS.contains(name))
            }
            TemplateExpression::Call(called, _) => Self::names_an_exit(called),
            _ => false,
        }
    }

    fn names_an_exit(called: &TemplateExpression<'_>) -> bool {
        matches!(
            called,
            TemplateExpression::Path(path)
                if Self::EXIT_FUNCTIONS.iter().any(|exit| path.ends_with(exit))
        )
    }
}
