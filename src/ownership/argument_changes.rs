use super::changed_places::ChangedPlaces;
use super::loans::LoanPlace;
use super::place_origins::PlaceOrigins;
use super::subtree::Subtree;
use crate::types::{ChangedRoot, TypedArgument, TypedExpr, TypedExprKind};

pub struct ArgumentChanges {
    places: Vec<LoanPlace>,
}

impl ArgumentChanges {
    pub fn made_by(arguments: &[TypedArgument]) -> Self {
        let places = (arguments.iter())
            .flat_map(Self::changed_by)
            .flat_map(PlaceOrigins::of)
            .collect();
        Self { places }
    }

    pub fn reach(&self, read: &TypedExpr) -> bool {
        LoanPlace::of(Self::dereferenced(read))
            .is_some_and(|read| self.places.iter().any(|changed| changed.overlaps(&read)))
    }

    pub fn reads_in<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if self.reach(expr) {
            return vec![expr];
        }
        (expr.children().into_iter())
            .flat_map(|child| self.reads_in(child))
            .collect()
    }

    pub fn meet_a_change_in(&self, closure: &TypedExpr) -> bool {
        Self::changed_in(closure)
            .into_iter()
            .flat_map(PlaceOrigins::of)
            .any(|other| self.places.iter().any(|changed| changed.overlaps(&other)))
    }

    fn changed_by(argument: &TypedArgument) -> Vec<&TypedExpr> {
        let mut changed = Self::changed_in(&argument.value);
        changed.extend(ChangedRoot::place_changed_by(argument, None));
        changed
    }

    fn changed_in(value: &TypedExpr) -> Vec<&TypedExpr> {
        (Subtree::of(value).into_iter())
            .flat_map(ChangedPlaces::of)
            .collect()
    }

    fn dereferenced(read: &TypedExpr) -> &TypedExpr {
        match &read.kind {
            TypedExprKind::Deref(place) => place,
            _ => read,
        }
    }
}
