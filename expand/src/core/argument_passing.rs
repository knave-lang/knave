use super::access::Access;
use super::expression_operators::UnaryOperator;
use super::passing_difference::PassingAspect;
use super::passing_relaxation::PassingRelaxation;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ArgumentPassing<'t> {
    accesses: Vec<Access>,
    writes: bool,
    receives: bool,
    indexes: bool,
    dereferences: bool,
    called: Option<Vec<&'t str>>,
    operand: bool,
}

impl<'t> ArgumentPassing<'t> {
    pub(super) fn of(template: &'t ParsedTemplate, argument: usize) -> Self {
        let accesses: Vec<Access> = template
            .pieces()
            .iter()
            .filter_map(|piece| piece.access_for(argument))
            .collect();
        let operation = template.operation();
        let expression = operation.expression();
        let receives_first = template.receives(argument) && !template.borrows(argument);
        let receives_by_value = !accesses.contains(&Access::Borrowed)
            && expression.is_ok_and(|expression| Self::receives_in(expression, argument));
        let operand = expression.is_ok_and(|expression| Self::is_operand_in(expression, argument));
        let writes = expression.is_ok_and(|expression| Self::writes_in(expression, argument));
        Self {
            accesses,
            writes,
            receives: receives_first || receives_by_value,
            indexes: template.indexes(argument),
            dereferences: template.dereferences(argument),
            called: template.called_arguments(argument),
            operand,
        }
    }

    fn receives_in(expression: &TemplateExpression, argument: usize) -> bool {
        expression.any(&|node| {
            matches!(node, TemplateExpression::MethodCall(receiver, _)
                if receiver.placeholder() == Some(argument))
        })
    }

    fn writes_in(expression: &TemplateExpression, argument: usize) -> bool {
        expression.any(&|node| match node {
            TemplateExpression::Reference {
                mutable: true,
                value: place,
            }
            | TemplateExpression::Assignment(_, place, _) => {
                Self::place_root(place) == Some(argument)
            }
            _ => false,
        })
    }

    fn place_root(place: &TemplateExpression) -> Option<usize> {
        match place.unwrapped() {
            TemplateExpression::Index(inner, _)
            | TemplateExpression::Field(inner)
            | TemplateExpression::Unary(UnaryOperator::Dereference, inner) => {
                Self::place_root(inner)
            }
            other => other.placeholder(),
        }
    }

    fn is_operand_in(expression: &TemplateExpression, argument: usize) -> bool {
        expression.any(&|node| match node {
            TemplateExpression::Reference { mutable, value } => {
                !mutable && Self::indexed_placeholder(value) == Some(argument)
            }
            _ => node
                .operator_operands()
                .iter()
                .any(|operand| operand.placeholder() == Some(argument)),
        })
    }

    fn indexed_placeholder(value: &TemplateExpression) -> Option<usize> {
        match value.unwrapped() {
            TemplateExpression::Index(indexed, _) => Self::indexed_placeholder(indexed),
            other => other.placeholder(),
        }
    }

    pub(super) fn relaxed(self, relaxation: PassingRelaxation) -> Self {
        match relaxation {
            PassingRelaxation::Operand => self.without_operand(),
            PassingRelaxation::OperandSharedReference => self.without_operand().without_receiver(),
            PassingRelaxation::SharedReference => self.without_receiver(),
            PassingRelaxation::Exact => self,
        }
    }

    fn without_receiver(self) -> Self {
        Self {
            receives: false,
            ..self
        }
    }

    fn without_operand(self) -> Self {
        Self {
            operand: false,
            ..self
        }
    }

    pub(super) fn becomes_operand_in(&self, clause: &ArgumentPassing) -> bool {
        !self.operand && clause.operand
    }

    pub(super) fn stops_being_operand_in(&self, clause: &ArgumentPassing) -> bool {
        self.operand && !clause.operand
    }

    pub(super) fn differs_as_operand(&self, clause: &ArgumentPassing) -> bool {
        self.operand != clause.operand
    }

    pub(super) fn differing_aspect(&self, clause: &ArgumentPassing) -> Option<PassingAspect> {
        [
            (
                PassingAspect::Use,
                self.accesses.is_empty() != clause.accesses.is_empty(),
            ),
            (
                PassingAspect::Borrow,
                self.accesses != clause.accesses || self.writes != clause.writes,
            ),
            (PassingAspect::Receiver, self.receives != clause.receives),
            (PassingAspect::Index, self.indexes != clause.indexes),
            (
                PassingAspect::Dereference,
                self.dereferences != clause.dereferences,
            ),
            (PassingAspect::Call, self.called != clause.called),
            (PassingAspect::Operand, self.operand != clause.operand),
        ]
        .into_iter()
        .find_map(|(aspect, differs)| differs.then_some(aspect))
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentPassing;
    use crate::core::ParsedTemplate;

    struct PassingFixture;

    impl PassingFixture {
        fn operand(text: &str, argument: usize) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            ArgumentPassing::of(&template, argument).operand
        }

        fn receives(text: &str, argument: usize) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            ArgumentPassing::of(&template, argument).receives
        }
    }

    #[test]
    fn finds_an_argument_an_operator_reads() {
        for text in [
            "{0} == {1}",
            "-{0}",
            "({0}) == {1}",
            "-({0}) + 1",
            "{0} == 1",
            "{0} <= 1",
            "x <<= {0}",
            "{0} /* {1} */ % 2",
            "&{0} == &{1}",
        ] {
            assert!(PassingFixture::operand(text, 0), "{text}");
        }
    }

    #[test]
    fn finds_no_operand_in_a_written_place_a_receiver_or_a_cast() {
        for text in [
            "{0} += 1",
            "({0}) += 1",
            "{0} = 1",
            "{0} <<= 1",
            "{0}.len() % 2 == 0",
            "0 == {0}.len() % 2",
            "{0} as i64",
            "({0}, {1} + 1)",
            "\"{0}\" == \"a\"",
        ] {
            assert!(!PassingFixture::operand(text, 0), "{text}");
        }
    }

    #[test]
    fn finds_a_receiver_on_either_side_of_an_operator() {
        for text in [
            "{0}.len() % 2 == 0",
            "0 == {0}.len() % 2",
            "() == {0}.make_ascii_uppercase()",
            "{0}.make_ascii_uppercase() == ()",
        ] {
            assert!(PassingFixture::receives(text, 0), "{text}");
        }
        assert!(!PassingFixture::receives("{&0}.len() + 1", 0));
        assert!(!PassingFixture::receives("{&0}.len()", 0));
        assert!(PassingFixture::receives("{0}.eq({&0})", 0));
        assert!(!PassingFixture::receives("crate::rt::is_even({0})", 0));
    }
}
