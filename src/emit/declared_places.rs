use rustc_hash::{FxHashMap, FxHashSet};

use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::coerced_parameters::CoercedParameters;
use super::let_binder::LetBinder;
use super::place::Place;
use super::plan::EmitPlan;
use super::type_context::TypeContext;
use super::written_types::WrittenTypes;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    Type, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub(super) struct DeclaredPlaces<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    stated_locals: FxHashSet<BindingId>,
    closures: FxHashMap<BindingId, Vec<Place>>,
}

impl<'a> DeclaredPlaces<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            stated_locals: FxHashSet::default(),
            closures: FxHashMap::default(),
        }
    }

    pub(super) fn declare_parameters(&mut self, lambda: &TypedLambda, places: &[Place]) {
        let stated =
            (lambda.params.iter().zip(places)).filter(|(_, place)| **place == Place::Stated);
        self.stated_locals
            .extend(stated.map(|(param, _)| param.binding));
    }

    pub(super) fn declare_local(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if self.of_let(binder, value) == Place::Stated {
            self.stated_locals.insert(binder.binding);
        }
        let bound = value.let_block_value().unwrap_or(value);
        if let TypedExprKind::Fn(closure) = &bound.kind {
            let parameters = self.written().of_closure_parameters(closure);
            self.closures.insert(binder.binding, parameters);
        }
    }

    pub(super) fn of_let(&self, binder: &TypedBinder, value: &TypedExpr) -> Place {
        let binders = LetBinder::new(self.program, self.plan);
        match binders.context(binder, value) {
            TypeContext::Known if !binder.ty.holds_function() => self.written().of_type(&binder.ty),
            _ => Place::Open,
        }
    }

    pub(super) fn of_parameter(&self, callee: &TypedExpr, position: usize) -> Place {
        match &callee.kind {
            TypedExprKind::Fn(closure) => {
                self.written().of_called_literal(callee, closure)[position]
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => (self.closures.get(local))
                .map_or_else(|| self.of_local(*local), |parameters| parameters[position]),
            _ if self.is_declared_parameter(callee, position) => Place::Stated,
            _ => Place::Open,
        }
    }

    fn is_declared_parameter(&self, callee: &TypedExpr, position: usize) -> bool {
        let definition = CalleeDefinitions::new(self.plan).of(callee);
        matches!(definition, CalleeDefinition::Function)
            && CoercedParameters::new(self.program, self.plan)
                .declares_concrete_parameter(callee, position)
    }

    pub(super) fn of_assigned(&self, target: &TypedExpr) -> Place {
        match &target.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.of_local(*local),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                (self.declared_field(&owner.ty, label)).map_or(Place::Open, Place::of_declared)
            }
            _ => Place::Open,
        }
    }

    fn of_local(&self, local: BindingId) -> Place {
        if self.stated_locals.contains(&local) {
            Place::Stated
        } else {
            Place::Open
        }
    }

    fn written(&self) -> WrittenTypes<'a> {
        WrittenTypes::new(self.program)
    }

    fn declared_field(&self, owner: &Type, label: &FieldLabel) -> Option<&'a Type> {
        let Type::Named(binding, _) = owner.innermost_referent() else {
            return None;
        };
        let structs = self.program.declarations.types().structs();
        structs.get(*binding)?.field(&label.name)
    }
}
