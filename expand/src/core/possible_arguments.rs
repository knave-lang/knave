use super::early_exit::EarlyExit;
use super::template_expression::TemplateExpression;

pub(super) struct PossibleArguments<'m> {
    mentioned: &'m [usize],
}

impl<'m> PossibleArguments<'m> {
    pub(super) fn among(mentioned: &'m [usize]) -> Self {
        Self { mentioned }
    }

    pub(super) fn of(&self, expression: &TemplateExpression) -> Vec<usize> {
        if EarlyExit::is_unread_macro(expression) {
            return self.mentioned.to_vec();
        }
        let macro_arguments = match expression {
            TemplateExpression::Macro(_, arguments) => arguments.as_deref().unwrap_or_default(),
            _ => &[],
        };
        let nested = (expression.children().into_iter().chain(macro_arguments))
            .flat_map(|part| self.of(part));
        Self::argument_at(expression)
            .into_iter()
            .chain(nested)
            .collect()
    }

    fn argument_at(expression: &TemplateExpression) -> Option<usize> {
        match expression {
            TemplateExpression::Placeholder(position) => Some(*position),
            _ => None,
        }
    }
}
