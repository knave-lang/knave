use rustc_hash::FxHashSet;

use super::PassedCall;
use super::changed_positions::ChangedPositions;
use crate::core::{BindingId, ReferenceKind};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(super) type ChangingFunction<'d> = (BindingId, &'d TypedLambda);

pub(super) struct ChangeWalk<'c, 'd> {
    known: &'c ChangedPositions,
    group: &'c [ChangingFunction<'d>],
    roots: FxHashSet<BindingId>,
    calls_the_group: bool,
}

impl<'c, 'd> ChangeWalk<'c, 'd> {
    pub(super) fn new(known: &'c ChangedPositions, group: &'c [ChangingFunction<'d>]) -> Self {
        Self {
            known,
            group,
            roots: FxHashSet::default(),
            calls_the_group: false,
        }
    }

    pub(super) fn calls_the_group(&self) -> bool {
        self.calls_the_group
    }

    pub(super) fn positions_changed_in(&mut self, lambda: &TypedLambda) -> FxHashSet<usize> {
        self.roots.clear();
        for expr in lambda.body.expressions() {
            self.visit(expr);
        }
        (lambda.params.iter().enumerate())
            .filter(|(_, parameter)| self.roots.contains(&parameter.binding))
            .map(|(position, _)| position)
            .collect()
    }

    fn visit(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(_) => {}
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => {
                self.roots.extend(place.place_root());
                self.visit(place);
            }
            _ => match PassedCall::of(expr) {
                Some(call) => self.visit_call(call),
                None => (expr.children().into_iter()).for_each(|child| self.visit(child)),
            },
        }
    }

    fn visit_call(&mut self, call: PassedCall<'_>) {
        self.calls_the_group |= self.is_in_the_group(call.callee);
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        let changed = self.known.changed_by(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            let changes_as_written = matches!(parameters.get(position), Some(Type::Mut(..)));
            if changes_as_written || changed.is_some_and(|changed| changed.contains(&position)) {
                self.roots.extend(argument.value.place_root());
            }
            self.visit(&argument.value);
        }
        if !matches!(call.callee.kind, TypedExprKind::Leaf(_)) {
            self.visit(call.callee);
        }
    }

    fn is_in_the_group(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(function, _))
            if self.group.iter().any(|(member, _)| *member == function))
    }
}
