use super::index_problems::IndexProblems;
use super::returned_let::ReturnedLet;
use crate::core::{Conversion, Literal};
use crate::diagnostic::Diagnostics;
use crate::reader::{Number, NumberValue};
use crate::source::Span;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct NegativeIndexLiterals<'c> {
    conversions: &'c [(usize, Conversion)],
}

impl<'c> NegativeIndexLiterals<'c> {
    pub(in crate::types) fn new(conversions: &'c [(usize, Conversion)]) -> Self {
        Self { conversions }
    }

    pub(in crate::types) fn problems(&self, arguments: &[TypedArgument]) -> Diagnostics {
        let checked = self
            .conversions
            .iter()
            .filter(|(_, conversion)| conversion.rejects_negative_literal())
            .filter_map(|(position, _)| arguments.get(*position));
        Self::in_values(checked.map(|argument| &argument.value))
    }

    pub(in crate::types) fn in_values<'v>(
        values: impl IntoIterator<Item = &'v TypedExpr>,
    ) -> Diagnostics {
        let mut problems = Diagnostics::default();
        for value in values {
            Self::report_tails(value, &mut problems);
        }
        problems
    }

    fn report_tails(value: &TypedExpr, problems: &mut Diagnostics) {
        if let Some(bound) = ReturnedLet::new(value).value() {
            return Self::report_tails(bound, problems);
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                Self::report_literal(number, value.span, problems);
            }
            TypedExprKind::Control(control) => {
                for tail in control.results() {
                    Self::report_tails(tail, problems);
                }
            }
            _ => {}
        }
    }

    fn report_literal(number: &Number, span: Span, problems: &mut Diagnostics) {
        if matches!(number.value(), NumberValue::Integer(integer) if *integer < 0) {
            problems.push(IndexProblems::negative_index(number.text(), span));
        }
    }
}
