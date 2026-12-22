use super::{
    CalleeParameterFacts, ChildTyping, ExpectedChildTyping, LiteralDefaultNotes, TypeFitting,
    UnexplainedFitting, UnknownResolution,
};
use crate::core::{BindingId, Expr, ExprKind, Leaf};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::expectation::Expectation;
use crate::types::passing::ParameterSlot;
use crate::types::problems::MismatchContext;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct FunctionAlias<'e> {
    name: &'e Expr,
    lambda: &'e Expr,
    expected: &'e Type,
    reason: MismatchContext,
}

impl<'e> FunctionAlias<'e> {
    pub(in crate::types) fn new(
        name: &'e Expr,
        lambda: &'e Expr,
        expectation: Expectation<'e>,
    ) -> Self {
        Self {
            name,
            lambda,
            expected: expectation.expected,
            reason: expectation.context,
        }
    }

    pub(in crate::types) fn type_with<C>(&self, context: &mut C) -> Result<TypedExpr, Diagnostic>
    where
        C: ChildTyping
            + ExpectedChildTyping
            + TypeFitting
            + UnexplainedFitting
            + UnknownResolution
            + CalleeParameterFacts
            + LiteralDefaultNotes,
    {
        match context.type_child_against(self.lambda, self.expectation()) {
            Err(problem) if problem.code() == Some(&DiagnosticCode::MISMATCHED_TYPES) => {
                let function = context.type_child(self.name)?;
                Err((self.function_mismatch(context, &function.ty)).unwrap_or(problem))
            }
            typed => typed,
        }
    }

    fn expectation(&self) -> Expectation<'e> {
        Expectation::new(self.expected, self.reason.clone())
    }

    fn function_mismatch<C>(&self, context: &mut C, found: &Type) -> Option<Diagnostic>
    where
        C: TypeFitting
            + UnexplainedFitting
            + UnknownResolution
            + CalleeParameterFacts
            + LiteralDefaultNotes,
    {
        let span = self.name.span();
        let unexplained = (context.fit_unexplained(self.expectation(), found, span)).err()?;
        match self.defaulted_parameter(context, found) {
            Some(slot) => Some(context.note_literal_default(slot, unexplained)),
            None => context.fit(self.expectation(), found, span).err(),
        }
    }

    fn defaulted_parameter<C>(&self, context: &C, found: &Type) -> Option<ParameterSlot>
    where
        C: UnknownResolution + CalleeParameterFacts,
    {
        let function = self.function()?;
        let (Type::Function(_, expected, _), Type::Function(_, found, _)) =
            (context.resolve(self.expected), context.resolve(found))
        else {
            return None;
        };
        (expected.iter().zip(&found).enumerate())
            .filter(|(_, (expected, found))| expected != found)
            .map(|(position, _)| ParameterSlot { function, position })
            .find(|slot| (context.literal_default(slot.function, slot.position)).is_some())
    }

    fn function(&self) -> Option<BindingId> {
        match self.name.kind() {
            ExprKind::Leaf(Leaf::Var(function)) => Some(*function),
            _ => None,
        }
    }
}
