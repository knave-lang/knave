use rustc_hash::FxHashSet;

use super::searched_function::SearchedFunction;
use super::straight_path::StraightPath;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::moved_place::MovedPlace;
use crate::ownership::moved_value_problems::{MoveSpans, MovedValueProblems};
use crate::ownership::owned_functions::OwnedFunctions;
use crate::ownership::problems::OwnershipProblems;
use crate::source::Span;
use crate::types::{
    Borrow, ClosureKind, ImplSelection, PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf,
};

pub struct PassedFunctions<'s, 'p> {
    searched: &'s SearchedFunction<'s, 'p>,
    parameters: FxHashSet<BindingId>,
}

impl<'s, 'p> PassedFunctions<'s, 'p> {
    pub fn new(searched: &'s SearchedFunction<'s, 'p>) -> Self {
        let stored = &searched.program.ownership.stored_function_parameters;
        let owned = OwnedFunctions::except(stored);
        Self {
            searched,
            parameters: owned.passed_to(searched.lambda).collect(),
        }
    }

    pub fn found(&self) -> Vec<Diagnostic> {
        if self.parameters.is_empty() {
            return Vec::new();
        }
        let kept =
            (self.searched.path.values.iter()).filter_map(|value| self.kept_by_a_method(value));
        let again = (self.searched.named())
            .filter(|(_, closure)| self.moved_by(closure).is_some())
            .filter(|(name, _)| !self.searched.gives_a_new_closure_to(*name))
            .filter_map(|(name, _)| self.called_again(name));
        kept.chain(again).collect()
    }

    fn kept_by_a_method(&self, value: &TypedExpr) -> Option<Diagnostic> {
        let call = PassedCall::of(value).filter(|call| Self::is_written_method(call.callee))?;
        (call.arguments.iter().zip(call.callee.ty.parameters()?))
            .filter(|(_, parameter)| matches!(parameter, Type::Function(ClosureKind::Fn, ..)))
            .find_map(|(argument, _)| {
                let (function, moved) = self.moved_by(self.closure_at(&argument.value)?)?;
                let function = MovedPlace::whole(self.searched.name(function));
                Some(OwnershipProblems::closure_kind_mismatch(
                    ClosureKind::FnOnce,
                    ClosureKind::Fn,
                    Some(&function.owned()),
                    None,
                    argument.value.span,
                    Some(moved),
                ))
            })
    }

    fn closure_at<'e>(&'e self, value: &'e TypedExpr) -> Option<&'e TypedLambda> {
        (value.lambda_value()).or_else(|| self.searched.closure_named(value.place_root()?))
    }

    fn moved_by(&self, closure: &TypedLambda) -> Option<(BindingId, Span)> {
        (StraightPath::through_block(&closure.body).values.iter())
            .filter_map(|value| PassedCall::of(value))
            .find_map(|call| self.passed_in(&call))
    }

    fn passed_in(&self, call: &PassedCall<'_>) -> Option<(BindingId, Span)> {
        let is_taken = Self::is_written_method(call.callee)
            || self.searched.places.called_function(call.callee).is_some();
        let taken = call.callee.ty.parameters().filter(|_| is_taken)?;
        (call.arguments.iter().zip(taken))
            .filter(|(argument, _)| argument.borrow == Borrow::None)
            .filter(|(_, parameter)| matches!(parameter, Type::Function(..)))
            .filter_map(|(argument, _)| Some((argument.value.place_root()?, argument.value.span)))
            .find(|(function, _)| self.parameters.contains(function))
    }

    fn is_written_method(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(_, Some(ImplSelection::Written(_))))
        )
    }

    fn called_again(&self, closure: BindingId) -> Option<Diagnostic> {
        let mut calls = (self.searched.path.values.iter())
            .filter_map(|value| PassedCall::of(value))
            .filter(|call| call.callee.place_root() == Some(closure))
            .map(|call| call.callee.span);
        let (moved, used) = (calls.next()?, calls.next()?);
        let name = self.searched.name(closure);
        let again = MovedValueProblems::use_after_move(name, MoveSpans { used, moved });
        Some(OwnershipProblems::closure_move_help(again))
    }
}
