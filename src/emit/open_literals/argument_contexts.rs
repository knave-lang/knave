use super::callee_signatures::CalleeSignatures;
use crate::emit::generic_callees::GenericCallees;
use crate::emit::generic_positions::GenericPositions;
use crate::emit::type_anchor::TypeAnchor;
use crate::emit::untyped::{
    BranchContexts, GivenValues, LiteralContext, PassedValues, TypedValues,
};
use crate::types::{PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedProgram};

pub(super) struct ArgumentContexts<'a> {
    program: &'a TypedProgram,
    signatures: CalleeSignatures<'a>,
    anchor: TypeAnchor<'a>,
    typed_values: TypedValues<'a>,
}

impl<'a> ArgumentContexts<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        callees: &'a GenericCallees<'a>,
        typed_values: TypedValues<'a>,
    ) -> Self {
        Self {
            program,
            signatures: CalleeSignatures::new(callees),
            anchor: TypeAnchor::new(callees),
            typed_values,
        }
    }

    pub(super) fn typed_values(&self) -> &TypedValues<'a> {
        &self.typed_values
    }

    pub(super) fn are_read_by(&self, value: &TypedExpr) -> bool {
        LiteralContext::is_read_by(value)
            && !PassedCall::of(value).is_some_and(|call| {
                self.signatures
                    .is_a_definition_without_generics(call.callee)
            })
    }

    pub(super) fn beside(&self, value: &TypedExpr, parts: &[&TypedExpr]) -> LiteralContext {
        if parts.iter().any(|part| self.are_read_by(part)) {
            self.typed_values.beside(value)
        } else {
            LiteralContext::Known
        }
    }

    pub(super) fn of_call(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        context: LiteralContext,
    ) -> Vec<LiteralContext> {
        let mut contexts = match self.signatures.generic_positions(callee) {
            Some(positions) => self.of_generic_values(&positions, arguments, context),
            None if self.signatures.declares_its_types(callee) => {
                vec![LiteralContext::Known; arguments.len()]
            }
            None => self.of_undeclared_places(callee, arguments),
        };
        let conversions = self.program.templates.borrows.conversions(callee);
        for (position, conversion) in conversions.iter().flat_map(|passed| passed.iter()) {
            if conversion.leaves_argument_type_open() {
                contexts[*position] = LiteralContext::Unknown;
            }
        }
        contexts
    }

    fn of_undeclared_places(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Vec<LiteralContext> {
        match &callee.kind {
            TypedExprKind::Fn(closure) => (closure.params.iter())
                .map(|parameter| self.typed_values.beside_parameter(parameter))
                .collect(),
            _ => vec![LiteralContext::Presumed; arguments.len()],
        }
    }

    pub(super) fn of_generic_values(
        &self,
        positions: &GenericPositions,
        values: &(impl PassedValues + ?Sized),
        context: LiteralContext,
    ) -> Vec<LiteralContext> {
        let given = GivenValues::new(values, &self.anchor, &self.typed_values);
        positions.contexts(&given, context)
    }

    pub(super) fn of_branches(
        &self,
        tails: &[Option<&TypedExpr>],
        context: LiteralContext,
    ) -> Vec<LiteralContext> {
        BranchContexts::new(&self.anchor, &self.typed_values).contexts(tails, context)
    }
}
