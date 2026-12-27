use super::running_arguments::RunningArguments;
use super::template_expression::TemplateExpression;
use super::template_operation::TemplateOperation;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssignedArguments {
    place: RunningArguments,
    value: RunningArguments,
}

impl AssignedArguments {
    pub fn all_in(operation: &TemplateOperation) -> Vec<Self> {
        match operation.expression() {
            Ok(expression) if !operation.may_exit_early() => Self::in_expression(expression),
            _ => Vec::new(),
        }
    }

    pub fn overtakes(&self, earlier: usize, later: usize) -> bool {
        earlier < later
            && self.place.in_order().contains(&earlier)
            && self.value.in_order().contains(&later)
    }

    fn in_expression(expression: &TemplateExpression) -> Vec<Self> {
        let parts = RunningArguments::parts_that_always_run(expression);
        let nested = parts.into_iter().flat_map(Self::in_expression);
        Self::of(expression).into_iter().chain(nested).collect()
    }

    fn of(expression: &TemplateExpression) -> Option<Self> {
        match expression {
            TemplateExpression::Assignment(_, place, value) => Some(Self {
                place: RunningArguments::of(place),
                value: RunningArguments::of(value),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AssignedArguments;
    use crate::core::ParsedTemplate;

    struct AssignmentFixture;

    impl AssignmentFixture {
        const POSITIONS: std::ops::Range<usize> = 0..4;

        fn overtaken(text: &str) -> Vec<(usize, usize)> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let assignments = AssignedArguments::all_in(&template.operation());
            Self::POSITIONS
                .flat_map(|earlier| Self::POSITIONS.map(move |later| (earlier, later)))
                .filter(|(earlier, later)| {
                    (assignments.iter()).any(|assignment| assignment.overtakes(*earlier, *later))
                })
                .collect()
        }
    }

    #[test]
    fn an_assigned_value_overtakes_the_arguments_of_its_place() {
        for (text, overtaken) in [
            ("{0}[{1}] = {2}", vec![(0, 2), (1, 2)]),
            ("{0}[{index 1}] += {2}", vec![(0, 2), (1, 2)]),
            (
                "{0}[{1}] = max({2}, {3})",
                vec![(0, 2), (0, 3), (1, 2), (1, 3)],
            ),
            ("*{0}.entry({1}).or_default() = {2}", vec![(0, 2), (1, 2)]),
            ("{{ {0}[{1}] = {2}; {3} }}", vec![(0, 2), (1, 2)]),
        ] {
            assert_eq!(AssignmentFixture::overtaken(text), overtaken, "{text}");
        }
    }

    #[test]
    fn no_argument_is_overtaken_outside_an_assignment_that_always_runs() {
        for text in [
            "{0}.insert({1}, {2})",
            "{0}[{1}] == {2}",
            "{{ let value = {1}; {0} + value }}",
            "{2}[{1}] = {0}",
            "if {0} {{ {1}[{2}] = {3} }}",
            "{0}.each(|| {1} = {2})",
            "return {0}[{1}] = {2}",
            "{{ bail!(); {0}[{1}] = {2}; }}",
        ] {
            assert!(AssignmentFixture::overtaken(text).is_empty(), "{text}");
        }
    }
}
