use rustc_hash::FxHashSet;

use crate::core::{BindingId, ReferenceKind, StructDerives};
use crate::types::{
    AccessStep, Borrow, PassedCall, Type, TypedAssignment, TypedExpr, TypedExprKind, TypedProgram,
    TypedStructExpr, WholeWrite,
};

pub struct InPlaceChanges;

impl InPlaceChanges {
    pub fn of(program: &TypedProgram) -> FxHashSet<BindingId> {
        let mut changed = FxHashSet::default();
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            Self::written_mut_types(&definition.scheme.body, &mut changed);
            Self::expression(&definition.value, &mut changed);
        }
        changed.retain(|binding| {
            program
                .declarations
                .types()
                .structs()
                .get(*binding)
                .is_some()
                || program.declarations.types().enums().get(*binding).is_some()
        });
        changed
    }

    pub fn losing_inferred_copy(program: &TypedProgram) -> FxHashSet<BindingId> {
        let mut changed = Self::of(program);
        changed.retain(|binding| Self::infers_copy(program, *binding));
        changed
    }

    pub(super) fn infers_copy(program: &TypedProgram, binding: BindingId) -> bool {
        let types = program.declarations.types();
        let derives = match types.structs().get(binding) {
            Some(definition) => Some((&definition.written_derive, &definition.derives)),
            None => (types.enums().get(binding))
                .map(|definition| (&definition.written_derive, &definition.derives)),
        };
        derives.is_some_and(|(written, inferred)| {
            written.is_none() && inferred.contains(&StructDerives::COPY)
        })
    }

    fn expression(expr: &TypedExpr, changed: &mut FxHashSet<BindingId>) {
        Self::written_types(expr, changed);
        match &expr.kind {
            TypedExprKind::Assign(assignment) if WholeWrite::of(assignment).is_some() => {
                Self::whole_write(assignment, changed);
            }
            TypedExprKind::Assign(assignment) => {
                let steps = assignment.path.steps().iter();
                changed.extend(steps.filter_map(AccessStep::field_owner));
                Self::changing_expression(expr, changed);
            }
            _ => Self::changing_expression(expr, changed),
        }
    }

    fn written_types(expr: &TypedExpr, changed: &mut FxHashSet<BindingId>) {
        Self::written_mut_types(&expr.ty, changed);
        for binder in expr.binders() {
            Self::written_mut_types(&binder.ty, changed);
        }
    }

    fn changing_expression(expr: &TypedExpr, changed: &mut FxHashSet<BindingId>) {
        Self::mutable_arguments(expr, changed);
        if let TypedExprKind::Borrow(ReferenceKind::Mutable, value) = &expr.kind {
            Self::place(value, changed);
        }
        for child in expr.children() {
            Self::expression(child, changed);
        }
    }

    fn mutable_arguments(expr: &TypedExpr, changed: &mut FxHashSet<BindingId>) {
        let arguments = match &expr.kind {
            TypedExprKind::Recur(arguments) => arguments.as_slice(),
            _ => PassedCall::of(expr).map_or(&[][..], |call| call.arguments),
        };
        for argument in arguments {
            if matches!(argument.borrow, Borrow::Mutable | Borrow::Reborrow) {
                Self::place(&argument.value, changed);
            }
        }
    }

    fn whole_write(assignment: &TypedAssignment, changed: &mut FxHashSet<BindingId>) {
        let place = &assignment.place().value;
        if let TypedExprKind::Struct(TypedStructExpr::Field(..)) = place.kind {
            Self::place(place, changed);
        }
        for argument in &assignment.arguments {
            Self::expression(&argument.value, changed);
        }
    }

    fn place(place: &TypedExpr, changed: &mut FxHashSet<BindingId>) {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                Self::changed_type(&owner.ty, changed);
                Self::place(owner, changed);
            }
            _ => Self::changed_type(&place.ty, changed),
        }
    }

    fn written_mut_types(ty: &Type, changed: &mut FxHashSet<BindingId>) {
        if let Type::Mut(_, inner) = ty {
            Self::changed_type(inner, changed);
        }
        for part in ty.parts() {
            Self::written_mut_types(part, changed);
        }
    }

    fn changed_type(ty: &Type, changed: &mut FxHashSet<BindingId>) {
        let mut resolved = ty;
        while let Type::Ref(_, inner) | Type::Mut(_, inner) = resolved {
            resolved = inner;
        }
        if let Type::Named(binding, _) = resolved {
            changed.insert(*binding);
        }
    }
}
