use rustc_hash::FxHashSet;

use super::{MovedField, MovedValues};
use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::{
    TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLambda, WholeWrite,
};

pub struct FirstValueMoves<'e> {
    first_values: &'e [TypedArgument],
    moved: MovedValues,
}

impl<'e> FirstValueMoves<'e> {
    pub fn new(first_values: &'e [TypedArgument], moved: MovedValues) -> Self {
        Self {
            first_values,
            moved,
        }
    }

    pub fn closures(&self) -> impl Iterator<Item = &'e TypedLambda> + use<'e> {
        (self.first_values.iter()).filter_map(|argument| match &argument.value.kind {
            TypedExprKind::Fn(closure) => Some(&**closure),
            _ => None,
        })
    }

    pub fn repeated_by(&self, body: &MovedValues) -> MovedValues {
        let repeated = self.moved.moved_again_by(body);
        if repeated.is_empty() {
            return repeated;
        }
        self.surely_repeated_by(body.clone())
    }

    fn surely_repeated_by(&self, mut body: MovedValues) -> MovedValues {
        let refilled = self.locals(Self::refilled_local);
        let matched = self.locals(Self::matched_local);
        body.retain(|local, field| {
            let may_take_another_part =
                matched.contains(&local) && field.is_some_and(MovedField::is_captured_part);
            !refilled.contains(&local) && !may_take_another_part
        });
        self.moved.moved_again_by(&body)
    }

    pub fn into_moved(self) -> MovedValues {
        self.moved
    }

    fn locals(&self, named_by: fn(&TypedExpr) -> Option<BindingId>) -> FxHashSet<BindingId> {
        self.first_values
            .iter()
            .flat_map(|argument| Subtree::of(&argument.value))
            .filter_map(named_by)
            .collect()
    }

    fn refilled_local(expr: &TypedExpr) -> Option<BindingId> {
        match &expr.kind {
            TypedExprKind::Assign(assignment) => {
                Some(WholeWrite::of(assignment)?.replaced_place()?.root)
            }
            _ => None,
        }
    }

    fn matched_local(expr: &TypedExpr) -> Option<BindingId> {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                Some(matched.value.field_place()?.root)
            }
            _ => None,
        }
    }
}
