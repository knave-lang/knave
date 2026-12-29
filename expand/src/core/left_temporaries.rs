use super::expression_operators::UnaryOperator;
use super::macro_arguments::MacroArguments;
use super::placeholder_value::PlaceholderValue;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct LeftTemporaries {
    values: Vec<PlaceholderValue>,
    literal: PlaceholderValue,
}

impl LeftTemporaries {
    pub fn with_a_drop() -> Self {
        Self {
            values: Vec::new(),
            literal: PlaceholderValue::Place,
        }
    }

    pub fn that_lend_beside(values: Vec<PlaceholderValue>) -> Self {
        Self {
            values,
            literal: PlaceholderValue::Literal,
        }
    }

    pub fn may_follow(&self, template: &ParsedTemplate) -> bool {
        let written = Self {
            values: self.values_written_in(template),
            literal: self.literal,
        };
        !(template.operation().expression())
            .is_ok_and(|expression| written.passes_each_value_on(expression))
    }

    fn values_written_in(&self, template: &ParsedTemplate) -> Vec<PlaceholderValue> {
        (self.values.iter().enumerate())
            .map(|(argument, value)| value.written_in(template, argument))
            .collect()
    }

    fn passes_each_value_on(&self, expression: &TemplateExpression) -> bool {
        matches!(
            expression,
            TemplateExpression::Path(_) | TemplateExpression::Placeholder(_)
        ) || self.is_a_place(expression)
            || (Self::taken_by_value(expression)).is_some_and(|taken| {
                (taken.into_iter()).all(|value| self.passes_each_value_on(value))
            })
            || self.reads_only_places(expression)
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

    fn reads_only_places(&self, expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Reference {
                mutable: false,
                value,
            } => self.may_be_shared(value),
            TemplateExpression::Reference { value, .. } => self.may_be_changed(value),
            TemplateExpression::MethodCall(receiver, arguments) => {
                self.may_be_called_on(receiver, arguments)
            }
            TemplateExpression::Binary(..) => self.are_places(expression.children()),
            TemplateExpression::Macro(path, Ok(arguments)) => {
                MacroArguments::evaluates_each(path) && self.are_places(arguments)
            }
            _ => false,
        }
    }

    fn may_be_shared(&self, expression: &TemplateExpression) -> bool {
        self.is_a_place(expression) && self.value_of(expression).lasts_while_shared()
    }

    fn may_be_called_on(
        &self,
        receiver: &TemplateExpression,
        arguments: &[TemplateExpression],
    ) -> bool {
        self.may_be_changed(receiver) && self.are_places(arguments)
    }

    fn may_be_changed(&self, expression: &TemplateExpression) -> bool {
        self.is_a_place(expression) && self.value_of(expression).lasts_while_changed()
    }

    fn are_places<'e, 't: 'e>(
        &self,
        expressions: impl IntoIterator<Item = &'e TemplateExpression<'t>>,
    ) -> bool {
        (expressions.into_iter()).all(|expression| self.is_a_place(expression))
    }

    fn is_a_place(&self, expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Placeholder(_) | TemplateExpression::Literal(_) => {
                self.value_of(expression) != PlaceholderValue::Computed
            }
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

    fn value_of(&self, expression: &TemplateExpression) -> PlaceholderValue {
        match expression.unwrapped() {
            TemplateExpression::Literal(_) => self.literal,
            TemplateExpression::Placeholder(argument) => (self.values.get(*argument))
                .copied()
                .unwrap_or(PlaceholderValue::Place),
            _ => PlaceholderValue::Place,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LeftTemporaries;
    use crate::core::{ParsedTemplate, PlaceholderValue};

    struct TextFixture;

    impl TextFixture {
        fn may_leave_a_temporary(text: &str) -> bool {
            Self::may_be_left(text, &LeftTemporaries::with_a_drop())
        }

        fn may_leave_a_computed_argument(text: &str) -> bool {
            Self::may_be_left_beside(PlaceholderValue::Computed, text)
        }

        fn may_be_left_beside(value: PlaceholderValue, text: &str) -> bool {
            Self::may_be_left(text, &LeftTemporaries::that_lend_beside(vec![value]))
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
            "\"abc\".to_string()",
            "&mut 5",
            "f(5, &5)",
            "{0}.join(\"abc\")",
            "{0} == 5",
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

    #[test]
    fn a_literal_lasts_only_under_a_shared_borrow_or_when_passed_on() {
        for text in [
            "&mut 5",
            "&mut (5)",
            "f(&mut 5)",
            "Some(&mut 5).unwrap()",
            "5.max(6)",
            "\"abc\".trim()",
            "&mut {0}",
            "f(&mut {0})",
            "{0}.max(6)",
            "({0}).max(6)",
        ] {
            let left = TextFixture::may_be_left_beside(PlaceholderValue::Literal, text);
            assert!(left, "{text}");
        }
        for text in [
            "&5",
            "f(5, &(5))",
            "&{0}",
            "f(&{0})",
            "f({0})",
            "{&0}.trim()",
            "{1}.get({0})",
        ] {
            let left = TextFixture::may_be_left_beside(PlaceholderValue::Literal, text);
            assert!(!left, "{text}");
        }
    }

    #[test]
    fn a_text_that_borrows_a_written_borrow_leaves_it() {
        for text in [
            "&{0}",
            "f(&{0})",
            "&mut {0}",
            "{1}.max({0}.id())",
            "f({0}.id(), {0})",
        ] {
            let left = TextFixture::may_be_left_beside(PlaceholderValue::Borrow, text);
            assert!(left, "{text}");
        }
        for text in [
            "{0}",
            "f({0})",
            "&*{0}",
            "&{0}.id",
            "&{0}[1]",
            "{0}.trim()",
            "{&0}.trim()",
            "{1}.get({0})",
            "{&0} == {&1}",
        ] {
            let left = TextFixture::may_be_left_beside(PlaceholderValue::Borrow, text);
            assert!(!left, "{text}");
        }
    }
}
