use super::drop_points::DropPoints;
use super::drop_scope::DropScope;
use super::lenders::Lenders;
use super::reached_value::ReachedValue;
use super::stored_views::StoredViews;
use super::text_references::TextReferences;
use super::walk_place::WalkPlace;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub(super) struct BuiltTemporaries<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    place: WalkPlace<'w, 'b, 'p, 'e>,
    pub scope: DropScope<'e>,
    views: StoredViews,
    text: TextReferences,
}

impl<'w, 'b, 'p, 'e> BuiltTemporaries<'w, 'b, 'p, 'e> {
    pub(super) fn new(
        lenders: &'w Lenders<'p>,
        place: WalkPlace<'w, 'b, 'p, 'e>,
        scope: DropScope<'e>,
    ) -> Self {
        Self {
            lenders,
            place,
            scope,
            views: StoredViews::Lent,
            text: TextReferences::Lent,
        }
    }

    pub(super) fn within(self, scope: DropScope<'e>) -> Self {
        Self { scope, ..self }
    }

    pub(super) fn drop_points(&self) -> Option<DropPoints<'w, 'p, 'e>> {
        self.place.has_drop_points().then_some(DropPoints {
            lenders: self.lenders,
            scope: self.scope,
        })
    }

    pub(super) fn read_from(self, holder: &TypedExpr) -> Self {
        Self {
            views: self.views.read_from(holder),
            text: TextReferences::ReadOutOfAHolder,
            ..self
        }
    }

    pub(super) fn dropped_with_the_template(
        &self,
        reference: &'e TypedExpr,
    ) -> Option<ReachedValue<'e>> {
        match &reference.kind {
            TypedExprKind::Borrow(_, value) if self.end_with(value) && value.ty != reference.ty => {
                self.dropped(value)
            }
            _ => None,
        }
    }

    fn end_with(&self, value: &TypedExpr) -> bool {
        self.end_before_the_result() || !self.scope.lifts(value, self.lenders.program)
    }

    pub(super) fn end_before_the_result(&self) -> bool {
        self.place.is_a_drop_point() || self.scope.ends_before_the_result()
    }

    pub(super) fn settle_what_they_enclose(&self) -> bool {
        matches!(self.views, StoredViews::Lent)
            && matches!(self.text, TextReferences::Lent)
            && self.place.drops_all_that_it_encloses()
    }

    pub(super) fn dropped(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let is_dropped = !self.views.are_copied_out_of(&value.ty)
            && !self.text.copy(&value.ty)
            && self.place.drops(value)
            && self.lenders.build_a_temporary(value);
        is_dropped.then(|| ReachedValue::of(value))
    }
}
