use rustc_hash::FxHashSet;

use super::named_closures::NamedClosures;
use super::straight_path::StraightPath;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::moved_place::MovedPlace;
use crate::ownership::moved_value_problems::{MoveSpans, MovedValueProblems};
use crate::ownership::owned_functions::OwnedFunctions;
use crate::ownership::problems::OwnershipProblems;
use crate::source::Span;
use crate::types::{
    Borrow, ClosureKind, DefinitionTable, ImplSelection, PassedCall, Type, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct PassedFunctions<'s, 'p> {
    program: &'p TypedProgram,
    definitions: &'s DefinitionTable<'p>,
    function: &'p TypedLambda,
    parameters: FxHashSet<BindingId>,
}

impl<'s, 'p> PassedFunctions<'s, 'p> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'s DefinitionTable<'p>,
        function: &'p TypedLambda,
    ) -> Self {
        let owned = OwnedFunctions::except(&program.ownership.stored_function_parameters);
        Self {
            program,
            definitions,
            function,
            parameters: owned.passed_to(function).collect(),
        }
    }

    pub fn found(&self) -> Vec<Diagnostic> {
        if self.parameters.is_empty() {
            return Vec::new();
        }
        let path = StraightPath::through(&self.function.body);
        let closures = NamedClosures::of(self.function);
        let kept = (path.calls()).filter_map(|call| self.kept_by_a_method(&call, &closures));
        let again = (closures.names_of(|closure| self.moved_by(closure).is_some()))
            .filter_map(|name| self.called_again(name, &path));
        kept.chain(again).collect()
    }

    fn kept_by_a_method(
        &self,
        call: &PassedCall<'_>,
        closures: &NamedClosures<'_>,
    ) -> Option<Diagnostic> {
        if !Self::is_written_method(call.callee) {
            return None;
        }
        (call.arguments.iter().zip(call.callee.ty.parameters()?))
            .filter(|(_, parameter)| matches!(parameter, Type::Function(ClosureKind::Fn, ..)))
            .map(|(argument, _)| &argument.value)
            .find_map(|value| {
                let closure =
                    (value.lambda_value()).or_else(|| closures.closure(value.place_root()?))?;
                Some(self.runs_once(value.span, self.moved_by(closure)?))
            })
    }

    fn runs_once(&self, closure: Span, (function, moved): (BindingId, Span)) -> Diagnostic {
        OwnershipProblems::closure_kind_mismatch(
            ClosureKind::FnOnce,
            ClosureKind::Fn,
            Some(&MovedPlace::whole(self.name(function)).owned()),
            None,
            closure,
            Some(moved),
        )
    }

    fn called_again(&self, closure: BindingId, path: &StraightPath<'_>) -> Option<Diagnostic> {
        let mut calls = (path.calls())
            .filter(|call| call.callee.place_root() == Some(closure))
            .map(|call| call.callee.span);
        let (moved, used) = (calls.next()?, calls.next()?);
        let again =
            MovedValueProblems::use_after_move(self.name(closure), MoveSpans { used, moved });
        Some(OwnershipProblems::closure_move_help(again))
    }

    fn name(&self, local: BindingId) -> &'p str {
        self.program.bindings.get(local).name()
    }

    fn moved_by(&self, closure: &TypedLambda) -> Option<(BindingId, Span)> {
        (StraightPath::through(&closure.body).calls()).find_map(|call| self.passed_in(&call))
    }

    fn passed_in(&self, call: &PassedCall<'_>) -> Option<(BindingId, Span)> {
        let taken = (call.callee.ty.parameters()).filter(|_| self.takes_by_value(call.callee))?;
        (call.arguments.iter().zip(taken))
            .filter(|(argument, _)| argument.borrow == Borrow::None)
            .filter(|(_, parameter)| matches!(parameter, Type::Function(..)))
            .filter_map(|(argument, _)| Some((argument.value.place_root()?, argument.value.span)))
            .find(|(function, _)| self.parameters.contains(function))
    }

    fn takes_by_value(&self, callee: &TypedExpr) -> bool {
        let is_written_in_knave = || {
            (self.definitions.called_definition(callee))
                .is_some_and(|definition| definition.with_lambda().is_some())
        };
        Self::is_written_method(callee) || is_written_in_knave()
    }

    fn is_written_method(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(_, Some(ImplSelection::Written(_))))
        )
    }
}
