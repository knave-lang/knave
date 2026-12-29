use super::expression_operators::UnaryOperator;
use super::macro_arguments::MacroArguments;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct LeftTemporaries {
    computed_arguments: Vec<usize>,
}

impl LeftTemporaries {
    pub fn beside_places() -> Self {
        Self::beside_computed(Vec::new())
    }

    pub fn beside_computed(computed_arguments: Vec<usize>) -> Self {
        Self { computed_arguments }
    }

    pub fn may_follow(&self, template: &ParsedTemplate) -> bool {
        !(template.operation().expression())
            .is_ok_and(|expression| self.passes_each_value_on(expression))
    }

    fn passes_each_value_on(&self, expression: &TemplateExpression) -> bool {
        matches!(
            expression,
            TemplateExpression::Path(_) | TemplateExpression::Placeholder(_)
        ) || self.is_a_place(expression)
            || (Self::taken_by_value(expression)).is_some_and(|taken| {
                (taken.into_iter()).all(|value| self.passes_each_value_on(value))
            })
            || (Self::read_as_places(expression))
                .is_some_and(|read| read.into_iter().all(|value| self.is_a_place(value)))
    }

    fn taken_by_value<'e, 't>(
        expression: &'e TemplateExpression<'t>,
    ) -> Option<Vec<&'e TemplateExpression<'t>>> {
        match expression {
            TemplateExpression::Group(_)
            | TemplateExpression::Cast(..)
            | TemplateExpression::Tuple(_)
            | TemplateExpression::Unary(UnaryOperator::Negate | UnaryOperator::Not, _) => {
                Some(expression.children())
            }
            TemplateExpression::Binary(operator, ..) if operator.takes_its_operands() => {
                Some(expression.children())
            }
            TemplateExpression::Call(callee, arguments)
                if matches!(callee.unwrapped(), TemplateExpression::Path(_)) =>
            {
                Some(arguments.iter().collect())
            }
            _ => None,
        }
    }

    fn read_as_places<'e, 't>(
        expression: &'e TemplateExpression<'t>,
    ) -> Option<Vec<&'e TemplateExpression<'t>>> {
        match expression {
            TemplateExpression::Binary(..)
            | TemplateExpression::MethodCall(..)
            | TemplateExpression::Reference { .. } => Some(expression.children()),
            TemplateExpression::Macro(path, Ok(arguments))
                if MacroArguments::evaluates_each(path) =>
            {
                Some(arguments.iter().collect())
            }
            _ => None,
        }
    }

    fn is_a_place(&self, expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Placeholder(argument) => {
                !self.computed_arguments.contains(argument)
            }
            TemplateExpression::Literal(_) => true,
            TemplateExpression::Group(value)
            | TemplateExpression::Field(value)
            | TemplateExpression::Unary(UnaryOperator::Dereference, value) => {
                self.is_a_place(value)
            }
            TemplateExpression::Index(value, index) => {
                self.is_a_place(value) && self.is_a_place(index)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LeftTemporaries;
    use crate::core::ParsedTemplate;

    struct TextFixture;

    impl TextFixture {
        fn may_leave_a_temporary(text: &str) -> bool {
            Self::may_be_left(text, &LeftTemporaries::beside_places())
        }

        fn may_leave_a_computed_argument(text: &str) -> bool {
            Self::may_be_left(text, &LeftTemporaries::beside_computed(vec![0]))
        }

        fn may_be_left(text: &str, left: &LeftTemporaries) -> bool {
            left.may_follow(&ParsedTemplate::parse(text).expect("a valid template"))
        }
    }

    #[test]
    fn a_text_that_passes_each_value_on_leaves_none() {
        for text in [
            "{0}",
            "7",
            "std::convert::identity",
            "make({0})",
            "crate::rt::length({0}.len())",
            "f(g({0}), -h({1}), !h({1}))",
            "f({0}) + g({1}) * 2",
            "(f({0}) as i64) << 1",
            "{0}.max({1})",
            "\"abc\".len()",
            "({0}.inner).len()",
            "(*{0}).id",
            "*{0}",
            "&{0}[{index 1}]",
            "&mut {0}.items",
            "{0} == {1}.0",
            "{0}..{1}",
            "({0}.len(), f({1}))",
            "println!(\"{{}}\", {0})",
            "vec![{0}, {1}]",
        ] {
            assert!(!TextFixture::may_leave_a_temporary(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_uses_a_computed_value_as_a_place_may_leave_one() {
        for text in [
            "{0}.to_uppercase().as_str()",
            "make({0}).id",
            "(make({0})).id",
            "make({0})[0]",
            "{0}[make({1}).id]",
            "{0}[f({1})]",
            "*{0}.borrow()",
            "&{0}.borrow()",
            "&mut {0}.borrow_mut()",
            "f({0}) == {1}",
            "{0} < f({1})",
            "f({0})..{1}",
            "println!(\"{{}}\", f({0}))",
            "vec![{0}].as_mut()",
            "({0}, 1).0",
            "LIMIT.id",
        ] {
            assert!(TextFixture::may_leave_a_temporary(text), "{text}");
        }
    }

    #[test]
    fn a_value_passed_on_may_hold_a_text_that_leaves_one() {
        for text in [
            "f(make({0}).id)",
            "-make({0}).id",
            "make({0}).id as i64",
            "make({0}).id + 1",
            "1 + make({0}).id",
            "(1, make({0}).id)",
        ] {
            assert!(TextFixture::may_leave_a_temporary(text), "{text}");
        }
    }

    #[test]
    fn a_form_that_is_not_known_to_leave_none_may_leave_one() {
        for text in [
            "{0}.push(f({1}))",
            "{0}.map(|x| x)",
            "{0}({1})",
            "measured!({0})",
            "vec![{0}; 2]",
            "[{0}, {1}]",
            "{{ {0} }}",
            "{{ let x = {0}; x }}",
            "if {0} {{ 1 }} else {{ 2 }}",
            "match {0} {{ _ => 1 }}",
            "{0} = {1}",
            "{0}?",
            "@map-update",
        ] {
            assert!(TextFixture::may_leave_a_temporary(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_uses_a_computed_argument_as_a_place_leaves_it() {
        for text in [
            "{0}.as_str()",
            "{&0}.as_str()",
            "({0}).as_str()",
            "{0}.name",
            "{0}[0]",
            "{1}[{0}]",
            "&{0}",
            "&mut {0}",
            "*{0}",
            "{0} == {1}",
            "println!(\"{{}}\", {0})",
            "f({0}.as_str())",
            "f(&{0})",
            "{{ {0} }}",
            "{0}?",
        ] {
            assert!(TextFixture::may_leave_a_computed_argument(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_passes_a_computed_argument_on_leaves_none() {
        for text in [
            "{0}",
            "({0})",
            "f({0})",
            "f(g({0}), {1}.as_str())",
            "({0}, 1)",
            "{0} + 1",
            "-{0} as f64",
            "{1}.len()",
            "&{1}",
        ] {
            assert!(!TextFixture::may_leave_a_computed_argument(text), "{text}");
        }
    }
}
