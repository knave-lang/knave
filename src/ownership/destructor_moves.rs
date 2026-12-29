use std::cell::OnceCell;
use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::bound_part::BoundPart;
use super::destructor_move::DestructorMove;
use super::destructor_move_problems::DestructorMoveProblems;
use super::destructor_rules::DestructorRules;
use super::method_definitions::MethodDefinitions;
use super::move_reconciliation::FoundMove;
use super::moved_value_problems::CopyBound;
use super::part_borrow::PartBorrow;
use super::taken_parts::TakenParts;
use super::update_moves::UpdateMoves;
use super::updated_value::UpdatedValue;
use super::written_update::WrittenUpdate;
use super::written_updates::WrittenUpdates;
use crate::core::BindingId;
use crate::types::{
    GenericId, MutBorrows, NameDisplay, Type, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
    TypedProgram,
};

pub struct DestructorMoves<'p> {
    rules: DestructorRules<'p>,
    method_parameters: OnceCell<FxHashSet<GenericId>>,
}

impl<'p> DestructorMoves<'p> {
    pub fn among(program: &'p TypedProgram, destroyed: &'p FxHashSet<BindingId>) -> Option<Self> {
        (!destroyed.is_empty()).then(|| Self {
            rules: DestructorRules::new(program, destroyed),
            method_parameters: OnceCell::new(),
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
            owner: NameDisplay::new(&self.rules.program.bindings).show(taken.owner),
            span: taken.binder.span,
            written_match: (matched.value.span != expr.span).then_some(matched.value.span),
            borrow: self.part_borrow(&types),
            copy_bounds: &self.copy_bounds(&[&taken.binder.ty]),
        };
        Some(DestructorMove::new(
            FoundMove {
                diagnostic: DestructorMoveProblems::bound_part(&part),
                is_decided: taken.binder.ty.is_concrete(),
                moved_parameter: None,
            },
            vec![&matched.value],
        ))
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
            taken: &update.taken(NameDisplay::new(&self.rules.program.bindings)),
            span: update.reported_span(),
            fix: update.fix(),
            map: update.map(),
            copy_bounds: &self.copy_bounds(&types),
        };
        Some(DestructorMove::new(
            FoundMove {
                diagnostic: DestructorMoveProblems::updated_value(&updated),
                is_decided: types.iter().all(|ty| ty.is_concrete()),
                moved_parameter: None,
            },
            update.moves().iter().map(|moved| moved.base).collect(),
        ))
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
        let program = self.rules.program;
        (self.method_parameters)
            .get_or_init(|| MethodDefinitions::of(program).type_parameters(program))
            .contains(&generic)
    }

    fn name(&self, binding: BindingId) -> &str {
        self.rules.program.bindings.get(binding).name()
    }
}
