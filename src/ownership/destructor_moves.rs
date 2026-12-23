use std::collections::BTreeSet;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::destructor_move_problems::{
    BoundPart, CarriedFields, DestructorMoveProblems, UpdatedField,
};
use super::field_owners::FieldOwners;
use super::move_problem::MoveProblem;
use super::moved_value_problems::CopyBound;
use super::names::ChangingFunctionNames;
use super::taken_parts::TakenParts;
use super::update_bases::UpdateBases;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::{
    CopyRules, Destructors, GenericId, MutBorrows, Type, TypedControl, TypedExpr, TypedExprKind,
    TypedMatch, TypedProgram, TypedStructExpr,
};

pub struct DestructorMoves<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
    destroyed: FxHashSet<BindingId>,
}

pub struct DestructorMove<'p> {
    diagnostic: Diagnostic,
    moved: &'p TypedExpr,
    is_decided: bool,
}

struct Update<'p> {
    expr: &'p TypedExpr,
    owner: BindingId,
    base: &'p TypedExpr,
    fields: &'p [(FieldLabel, TypedExpr)],
}

impl DestructorMove<'_> {
    pub fn explains(&self, problem: &MoveProblem) -> bool {
        problem.moved.is_some_and(|moved| moved.is(self.moved))
    }

    pub fn is_decided(&self) -> bool {
        self.is_decided
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        self.diagnostic
    }
}

impl<'p> DestructorMoves<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
            destroyed: Destructors::new(program.declarations.traits()).types(),
        }
    }

    pub fn check(&self, value: &'p TypedExpr) -> Vec<DestructorMove<'p>> {
        let mut moves = Vec::new();
        if !self.destroyed.is_empty() {
            self.walk(value, &mut moves);
        }
        moves
    }

    fn walk(&self, expr: &'p TypedExpr, moves: &mut Vec<DestructorMove<'p>>) {
        moves.extend(self.move_of(expr));
        for child in expr.children() {
            self.walk(child, moves);
        }
    }

    fn move_of(&self, expr: &'p TypedExpr) -> Option<DestructorMove<'p>> {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched_part(matched),
            TypedExprKind::Struct(TypedStructExpr::Update(owner, base, fields)) => self
                .updated_struct(&Update {
                    expr,
                    owner: *owner,
                    base,
                    fields,
                }),
            TypedExprKind::Assoc(base, ..) => self.updated_field(base, &[&base.ty]),
            _ => None,
        }
    }

    fn matched_part(&self, matched: &'p TypedMatch) -> Option<DestructorMove<'p>> {
        let parts = TakenParts::new(self.program, &self.copy, &self.destroyed).of(matched);
        let taken = parts.first()?;
        let part = BoundPart {
            name: self.name(taken.binder.binding),
            owner: self.name(taken.owner),
            span: taken.binder.span,
            is_beside_mut_borrow: (parts.iter()).any(|part| self.holds_mut_borrow(&part.binder.ty)),
            copy_bounds: &self.copy_bounds(&[&taken.binder.ty]),
        };
        let diagnostic = DestructorMoveProblems::bound_part(&part, matched.value.span);
        Some(DestructorMove {
            diagnostic,
            moved: &matched.value,
            is_decided: taken.binder.ty.is_concrete(),
        })
    }

    fn updated_struct(&self, update: &Update<'p>) -> Option<DestructorMove<'p>> {
        let bases = UpdateBases::new(self.program.declarations.types().structs(), &self.copy);
        let (names, types): (Vec<_>, Vec<_>) = bases
            .unlisted_fields(update.expr, update.fields)
            .into_iter()
            .filter(|field| bases.moves(field))
            .unzip();
        if names.is_empty() {
            return None;
        }
        let types: Vec<&Type> = types.iter().collect();
        if self.destroyed.contains(&update.owner) {
            return Some(self.carried_fields(update, &names, &types));
        }
        self.updated_field(update.base, &types)
    }

    fn carried_fields(
        &self,
        update: &Update<'p>,
        names: &[Rc<str>],
        types: &[&Type],
    ) -> DestructorMove<'p> {
        let carried = CarriedFields {
            names,
            owner: self.name(update.owner),
            span: update.expr.span,
            hold_mut_borrow: types.iter().any(|ty| self.holds_mut_borrow(ty)),
            copy_bounds: &self.copy_bounds(types),
        };
        DestructorMove {
            diagnostic: DestructorMoveProblems::carried_fields(&carried),
            moved: update.base,
            is_decided: types.iter().all(|ty| ty.is_concrete()),
        }
    }

    fn updated_field(&self, base: &'p TypedExpr, moved: &[&Type]) -> Option<DestructorMove<'p>> {
        let structs = self.program.declarations.types().structs();
        let taken = FieldOwners::new(structs, &self.destroyed).destroyed_owner_of(base)?;
        let updated = UpdatedField {
            name: &taken.label.name,
            owner: self.name(taken.owner),
            span: base.span,
            holds_mut_borrow: self.holds_mut_borrow(&base.ty),
            copy_bounds: &self.copy_bounds(moved),
        };
        Some(DestructorMove {
            diagnostic: DestructorMoveProblems::updated_field(&updated),
            moved: base,
            is_decided: moved.iter().all(|ty| ty.is_concrete()),
        })
    }

    fn holds_mut_borrow(&self, ty: &Type) -> bool {
        MutBorrows::new(self.program.declarations.types()).are_held_by(ty)
    }

    fn copy_bounds(&self, moved: &[&Type]) -> Vec<CopyBound<'_>> {
        let copy_trait = self.copy.copy_trait_name(&self.program.bindings);
        let parameters: Option<BTreeSet<&str>> =
            moved.iter().map(|ty| self.type_parameter(ty)).collect();
        (parameters.into_iter().flatten())
            .map(|parameter| CopyBound {
                parameter,
                copy_trait,
            })
            .collect()
    }

    fn type_parameter(&self, ty: &Type) -> Option<&str> {
        match ty {
            Type::Generic(generic) if !self.is_of_a_method(*generic) => {
                Some(&self.program.generics.get(generic)?.name)
            }
            _ => None,
        }
    }

    fn is_of_a_method(&self, generic: GenericId) -> bool {
        let impl_methods = ChangingFunctionNames::impl_methods(self.program);
        let default_methods = ChangingFunctionNames::default_methods(self.program);
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| {
                impl_methods.contains(&definition.binding)
                    || default_methods.contains(&definition.binding)
            })
            .flat_map(|method| &method.scheme.params)
            .any(|parameter| parameter.id == generic)
    }

    fn name(&self, binding: BindingId) -> &str {
        self.program.bindings.get(binding).name()
    }
}
