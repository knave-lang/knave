use super::possible_arguments::PossibleArguments;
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
                value: PossibleArguments::among(mentioned).of(value),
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
}
