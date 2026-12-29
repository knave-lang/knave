use super::lenders::Lenders;
use super::question::Question;
use super::reached_value::ReachedValue;
use super::read::Read;
use super::stored_views::StoredViews;
use super::text_references::TextReferences;
use super::walk_place::WalkPlace;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub(super) struct BuiltTemporaries<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    place: WalkPlace<'w, 'b, 'p, 'e>,
    views: StoredViews,
    text: TextReferences,
}

impl<'w, 'b, 'p, 'e> BuiltTemporaries<'w, 'b, 'p, 'e> {
    pub(super) fn new(lenders: &'w Lenders<'p>, place: WalkPlace<'w, 'b, 'p, 'e>) -> Self {
        Self {
            lenders,
            place,
            views: StoredViews::Lent,
            text: TextReferences::Lent,
        }
    }

    pub(super) fn past(self, read: &Read<'e>) -> Self {
        let Read::Parts(holder, _) = read else {
            return self;
        };
        Self {
            views: self.views.read_from(holder),
            text: TextReferences::ReadOutOfAHolder,
            ..self
        }
    }

    pub(super) fn question_of(&self, read: &Read<'e>) -> Option<Question> {
        (self.place.is_a_drop_point())
            .then(|| Question::asked_by(read, (self.views, self.text)))
            .flatten()
    }

    pub(super) fn settle_what_they_enclose(&self) -> bool {
        self.place.drops_all_that_it_encloses()
    }

    pub(super) fn dropped(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let is_dropped = !self.views.are_copied_out_of(&value.ty)
            && !self.text.copy(&value.ty)
            && self.place.drops(value)
            && self.lenders.build_a_temporary(value);
        is_dropped.then(|| ReachedValue::of(value))
    }
}
