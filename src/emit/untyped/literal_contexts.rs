use super::certain_types::CertainTypes;
use super::literal_context::LiteralContext;
use super::passed_values::PassedValues;
use crate::core::Conversion;
use crate::emit::generic_positions::GenericPositions;
use crate::emit::type_anchor::TypeAnchor;
use crate::types::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::emit) struct LiteralContexts<'s> {
    anchor: &'s TypeAnchor<'s>,
    certain: &'s CertainTypes<'s>,
}

impl<'s> LiteralContexts<'s> {
    pub(in crate::emit) fn new(anchor: &'s TypeAnchor<'s>, certain: &'s CertainTypes<'s>) -> Self {
        Self { anchor, certain }
    }

    pub(in crate::emit) fn of_plain_arguments(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Vec<LiteralContext> {
        let by_the_callee = self.certain.beside(callee);
        match (&callee.kind, arguments) {
            (TypedExprKind::Fn(closure), _) => (closure.params.iter())
                .map(|parameter| self.certain.beside_local(parameter.binding))
                .collect(),
            (TypedExprKind::Leaf(TypedLeaf::Rust(_)), [receiver, ..]) => {
                let by_the_receiver = self.certain.beside(&receiver.value);
                vec![by_the_callee.min(by_the_receiver); arguments.len()]
            }
            _ => vec![by_the_callee; arguments.len()],
        }
    }

    pub(in crate::emit) fn of_generic_values(
        &self,
        positions: &GenericPositions,
        values: &(impl PassedValues + ?Sized),
        context: LiteralContext,
    ) -> Vec<LiteralContext> {
        self.certain.contexts(positions, values, context)
    }

    pub(in crate::emit) fn opened(
        mut contexts: Vec<LiteralContext>,
        conversions: &[(usize, Conversion)],
    ) -> Vec<LiteralContext> {
        let open = conversions
            .iter()
            .filter(|(_, conversion)| conversion.leaves_argument_type_open());
        for (position, _) in open {
            if let Some(context) = contexts.get_mut(*position) {
                *context = LiteralContext::Unknown;
            }
        }
        contexts
    }

    pub(in crate::emit) fn of_branches(
        &self,
        tails: &[Option<&TypedExpr>],
        outer: LiteralContext,
    ) -> Vec<LiteralContext> {
        let is_settled = outer == LiteralContext::Known
            || !(tails.iter().flatten()).any(|tail| LiteralContext::is_read_by(tail));
        if is_settled {
            return vec![outer; tails.len()];
        }
        let anchor =
            TypeAnchor::among(tails.iter().enumerate().filter_map(|(branch, tail)| {
                tail.map(|tail| (branch, self.anchor.certainty(tail)))
            }));
        let beside = (tails.iter().flatten())
            .map(|tail| self.certain.beside(tail))
            .min()
            .unwrap_or(LiteralContext::Presumed);
        (0..tails.len())
            .map(|branch| {
                if anchor == Some(branch) {
                    outer
                } else {
                    outer.min(beside)
                }
            })
            .collect()
    }
}
