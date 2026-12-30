use super::body_flows::BodyFlows;
use super::borrow_reach::BorrowReach;
use super::known_functions::KnownFunctions;
use super::lending_closures::LendingClosures;
use super::region_rules::RegionRules;
use super::storing_types::StoringTypes;
use super::user_rust::UserRust;
use crate::core::BindingId;
use crate::types::{
    Parameterized, PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct TracedUses<'r> {
    rules: &'r dyn RegionRules,
    lending: &'r LendingClosures,
    captures: &'r BorrowReach<'r>,
    storing: StoringTypes<'r>,
    known: &'r KnownFunctions<'r>,
}

impl<'r> TracedUses<'r> {
    pub(super) fn new(
        known: &'r KnownFunctions<'r>,
        lending: &'r LendingClosures,
        captures: &'r BorrowReach<'r>,
    ) -> Self {
        let rules = captures.rules();
        Self {
            rules,
            lending,
            captures,
            storing: StoringTypes::new(rules),
            known,
        }
    }

    pub(super) fn include(&self, expr: &TypedExpr, closure: &TypedLambda) -> bool {
        if self.computes_a_store(expr) {
            return false;
        }
        match &expr.kind {
            TypedExprKind::Leaf(_) => self.is_traced_leaf(expr, closure),
            TypedExprKind::Call(..) => self.is_traced_call(expr),
            TypedExprKind::Struct(_) | TypedExprKind::Control(_) => !self.takes_a_borrow(&expr.ty),
            TypedExprKind::Fn(_)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Try { .. }
            | TypedExprKind::Infer(_)
            | TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_) => true,
            TypedExprKind::TraitObject(value, _) => !self.storing.may_keep_a_borrow(&value.ty),
        }
    }

    fn is_traced_leaf(&self, leaf: &TypedExpr, closure: &TypedLambda) -> bool {
        !self.takes_a_borrow(&leaf.ty) || self.is_traced_function(leaf, closure)
    }

    fn is_traced_call(&self, call: &TypedExpr) -> bool {
        !self.takes_a_borrow(&call.ty) && !self.passes_a_borrow_to_user_rust(call)
    }

    fn computes_a_store(&self, expr: &TypedExpr) -> bool {
        !Self::names_a_place(expr) && self.storing.include(&expr.ty)
    }

    fn names_a_place(expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Borrow(_, place) => place.is_place(),
            _ => expr.is_place(),
        }
    }

    fn takes_a_borrow(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(_, parameters, _) => parameters
                .iter()
                .any(|parameter| self.storing.may_keep_a_borrow(parameter)),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.takes_a_borrow(inner),
            _ => false,
        }
    }

    fn is_traced_function(&self, function: &TypedExpr, closure: &TypedLambda) -> bool {
        if self.returns_a_trait_object(&function.ty) {
            return false;
        }
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(name, _)) => self.known.include(function, *name),
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => {
                !UserRust::of(self.rules.program()).writes_template(function)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.captures.is_the_source(*local) => {
                self.is_traced_capture(function)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.is_traced_local(function, *local, closure)
            }
            _ => false,
        }
    }

    fn returns_a_trait_object(&self, ty: &Type) -> bool {
        matches!(ty, Type::Function(_, _, result) if self.storing.may_hold_a_trait_object(result))
    }

    fn is_traced_capture(&self, captured: &TypedExpr) -> bool {
        let bound = self.known.resolve(captured);
        match &bound.kind {
            TypedExprKind::Fn(used) => self.lending.may_tie(used.as_ref()),
            TypedExprKind::Leaf(TypedLeaf::Global(name, _)) => self.known.include(bound, *name),
            _ => false,
        }
    }

    fn is_traced_local(
        &self,
        function: &TypedExpr,
        local: BindingId,
        closure: &TypedLambda,
    ) -> bool {
        let bound = self.known.resolve(function);
        match &bound.kind {
            TypedExprKind::Fn(used) => {
                self.lending.may_tie(used.as_ref())
                    || BodyFlows::of(self.rules, used, None).flows.is_empty()
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => {
                closure.parameter_bindings().any(|param| param == local)
            }
            _ => self.is_traced_function(bound, closure),
        }
    }

    fn passes_a_borrow_to_user_rust(&self, expr: &TypedExpr) -> bool {
        let Some(call) = PassedCall::of(expr) else {
            return false;
        };
        let values = || call.arguments.iter().map(|argument| &argument.value.ty);
        values().any(|ty| self.storing.include_user_rust(ty))
            && values()
                .filter(|ty| self.storing.may_keep_a_borrow(ty))
                .count()
                > 1
    }
}
