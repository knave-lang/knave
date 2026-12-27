use rustc_hash::FxHashSet;

use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::coerced_parameters::CoercedParameters;
use super::generic_callees::GenericCallees;
use super::let_binder::LetBinder;
use super::place::Place;
use super::type_context::TypeContext;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    Type, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub(super) struct DeclaredPlaces<'a> {
    callees: &'a GenericCallees<'a>,
    stated_locals: FxHashSet<BindingId>,
    functions: FxHashSet<BindingId>,
}

impl<'a> DeclaredPlaces<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self {
            callees,
            stated_locals: FxHashSet::default(),
            functions: FxHashSet::default(),
        }
    }

    pub(super) fn declare_parameters(&mut self, lambda: &TypedLambda) {
        for param in &lambda.params {
            self.stated_locals.insert(param.binding);
            self.functions.insert(param.binding);
        }
    }

    pub(super) fn declare_local(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if self.of_let(binder, value) == Place::Stated {
            self.stated_locals.insert(binder.binding);
        }
        let bound = value.let_block_value().unwrap_or(value);
        if matches!(bound.kind, TypedExprKind::Fn(_)) {
            self.functions.insert(binder.binding);
        }
    }

    pub(super) fn of_let(&self, binder: &TypedBinder, value: &TypedExpr) -> Place {
        let binders = LetBinder::new(self.callees.program(), self.callees.plan());
        match binders.context(binder, value) {
            TypeContext::Known if !binder.ty.holds_function() => Place::Stated,
            _ => Place::Open,
        }
    }

    pub(super) fn of_parameter(&self, callee: &TypedExpr, position: usize) -> Place {
        match &callee.kind {
            TypedExprKind::Fn(_) => Place::Stated,
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.functions.contains(local) => {
                Place::Stated
            }
            _ if self.is_declared_parameter(callee, position) => Place::Stated,
            _ => Place::Open,
        }
    }

    fn is_declared_parameter(&self, callee: &TypedExpr, position: usize) -> bool {
        let plan = self.callees.plan();
        let definition = CalleeDefinitions::new(plan).of(callee);
        matches!(definition, CalleeDefinition::Function)
            && CoercedParameters::new(plan).declares_concrete_parameter(callee, position)
    }

    pub(super) fn of_assigned(&self, target: &TypedExpr) -> Place {
        match &target.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.stated_locals.contains(local) => {
                Place::Stated
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                (self.declared_field(&owner.ty, label)).map_or(Place::Open, Place::of_declared)
            }
            _ => Place::Open,
        }
    }

    fn declared_field(&self, owner: &Type, label: &FieldLabel) -> Option<&'a Type> {
        let Type::Named(binding, _) = owner.innermost_referent() else {
            return None;
        };
        let structs = self.callees.program().declarations.types().structs();
        structs.get(*binding)?.field(&label.name)
    }
}
