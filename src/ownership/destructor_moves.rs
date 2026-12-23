use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::destructor_move_problems::{
    BoundPart, DestructorMoveProblems, PartBorrow, UpdatedValue,
};
use super::destructor_rules::DestructorRules;
use super::move_problem::MoveProblem;
use super::moved_value_problems::CopyBound;
use super::names::ChangingFunctionNames;
use super::taken_parts::TakenParts;
use super::update_moves::UpdateMoves;
use super::written_updates::{WrittenUpdate, WrittenUpdates};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::{
    GenericId, MutBorrows, Type, TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedProgram,
};

pub struct DestructorMoves<'p> {
    rules: DestructorRules<'p>,
}

pub struct DestructorMove<'p> {
    diagnostic: Diagnostic,
    moved: Vec<&'p TypedExpr>,
    is_decided: bool,
}

impl DestructorMove<'_> {
    pub fn explains(&self, problem: &MoveProblem) -> bool {
        (problem.moved).is_some_and(|moved| self.moved.iter().any(|taken| moved.is(taken)))
    }

    pub fn is_decided(&self) -> bool {
        self.is_decided
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        self.diagnostic
    }
}

impl<'p> DestructorMoves<'p> {
    pub fn among(program: &'p TypedProgram, destroyed: &'p FxHashSet<BindingId>) -> Option<Self> {
        (!destroyed.is_empty()).then(|| Self {
            rules: DestructorRules::new(program, destroyed),
        })
    }

    pub fn check(&self, value: &'p TypedExpr) -> Vec<DestructorMove<'p>> {
        let mut moves = Vec::new();
        let mut updates = WrittenUpdates::new(UpdateMoves::new(&self.rules));
        self.walk(value, &mut moves, &mut updates);
        moves.extend((updates.all()).filter_map(|update| self.updated_value(update)));
        moves
    }

    fn walk(
        &self,
        expr: &'p TypedExpr,
        moves: &mut Vec<DestructorMove<'p>>,
        updates: &mut WrittenUpdates<'_, 'p>,
    ) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind {
            moves.extend(self.matched_part(expr, matched));
        }
        updates.add(expr);
        for child in expr.children() {
            self.walk(child, moves, updates);
        }
    }

    fn matched_part(
        &self,
        expr: &TypedExpr,
        matched: &'p TypedMatch,
    ) -> Option<DestructorMove<'p>> {
        let parts =
            TakenParts::new(self.rules.program, &self.rules.copy, self.rules.destroyed).of(matched);
        let taken = parts.first()?;
        let types: Vec<&Type> = parts.iter().map(|part| &part.binder.ty).collect();
        let part = BoundPart {
            name: self.name(taken.binder.binding),
            owner: self.name(taken.owner),
            span: taken.binder.span,
            written_match: (matched.value.span != expr.span).then_some(matched.value.span),
            borrow: self.part_borrow(&types),
            copy_bounds: &self.copy_bounds(&[&taken.binder.ty]),
        };
        Some(DestructorMove {
            diagnostic: DestructorMoveProblems::bound_part(&part),
            moved: vec![&matched.value],
            is_decided: taken.binder.ty.is_concrete(),
        })
    }

    fn part_borrow(&self, types: &[&Type]) -> PartBorrow {
        let mut_borrows = MutBorrows::new(self.rules.program.declarations.types());
        if types.iter().any(|ty| mut_borrows.are_held_by(ty)) {
            return PartBorrow::Mutable;
        }
        match types.iter().all(|ty| self.rules.clone.is_clone(ty)) {
            true => PartBorrow::SharedWithClones,
            false => PartBorrow::Shared,
        }
    }

    fn updated_value(&self, update: &WrittenUpdate<'p>) -> Option<DestructorMove<'p>> {
        if update.moves().is_empty() {
            return None;
        }
        let types: Vec<&Type> = (update.moves().iter())
            .flat_map(|moved| &moved.types)
            .collect();
        let updated = UpdatedValue {
            taken: &update.taken(&self.rules.program.bindings),
            span: update.reported_span(),
            fix: update.fix(),
            map: update.map(),
            copy_bounds: &self.copy_bounds(&types),
        };
        Some(DestructorMove {
            diagnostic: DestructorMoveProblems::updated_value(&updated),
            moved: update.moves().iter().map(|moved| moved.base).collect(),
            is_decided: types.iter().all(|ty| ty.is_concrete()),
        })
    }

    fn copy_bounds(&self, moved: &[&Type]) -> Vec<CopyBound<'_>> {
        let copy_trait = self
            .rules
            .copy
            .copy_trait_name(&self.rules.program.bindings);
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
                Some(&self.rules.program.generics.get(generic)?.name)
            }
            _ => None,
        }
    }

    fn is_of_a_method(&self, generic: GenericId) -> bool {
        let impl_methods = ChangingFunctionNames::impl_methods(self.rules.program);
        let default_methods = ChangingFunctionNames::default_methods(self.rules.program);
        (self.rules.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| {
                impl_methods.contains(&definition.binding)
                    || default_methods.contains(&definition.binding)
            })
            .flat_map(|method| &method.scheme.params)
            .any(|parameter| parameter.id == generic)
    }

    fn name(&self, binding: BindingId) -> &str {
        self.rules.program.bindings.get(binding).name()
    }
}
