use super::early_exit::EarlyExit;
use super::running_arguments::RunningArguments;
use super::template_expression::TemplateExpression;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AssignedArguments {
    place: Vec<usize>,
    value: Vec<usize>,
}

impl AssignedArguments {
    pub(super) fn of(expression: &TemplateExpression, mentioned: &[usize]) -> Option<Self> {
        match expression {
            TemplateExpression::Assignment(_, place, value) => Some(Self {
                place: RunningArguments::of(place).in_order().to_vec(),
                value: Self::possible_in(value, mentioned),
            }),
            _ => None,
        }
    }

    pub(super) fn anywhere_in(mentioned: &[usize]) -> Self {
        Self {
            place: mentioned.to_vec(),
            value: mentioned.to_vec(),
        }
    }

    pub(super) fn overtakes(&self, earlier: usize, later: usize) -> bool {
        earlier < later && self.place.contains(&earlier) && self.value.contains(&later)
    }

    fn possible_in(value: &TemplateExpression, mentioned: &[usize]) -> Vec<usize> {
        if EarlyExit::is_unread_macro(value) {
            return mentioned.to_vec();
        }
        let macro_arguments = match value {
            TemplateExpression::Macro(_, arguments) => arguments.as_deref().unwrap_or_default(),
            _ => &[],
        };
        let nested = (value.children().into_iter().chain(macro_arguments))
            .flat_map(|part| Self::possible_in(part, mentioned));
        Self::argument_at(value).into_iter().chain(nested).collect()
    }

    fn argument_at(expression: &TemplateExpression) -> Option<usize> {
        match expression {
            TemplateExpression::Placeholder(position) => Some(*position),
            _ => None,
        }
    }
}
