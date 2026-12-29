use super::drop_effect::DropEffect;
use super::value_parts::ValueParts;
use crate::emit::owner_rules::OwnerRules;
use crate::types::TypedExpr;
use crate::types::owners::ReferencedResults;

#[derive(Clone, Copy)]
pub struct ReferencedBorrow<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ReferencedBorrow<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_a_result_anywhere_in(self, form: &TypedExpr) -> bool {
        self.is_a_result_of(form)
            || (form.children().into_iter()).any(|part| self.is_a_result_anywhere_in(part))
    }

    pub fn is_a_result_within(self, value: &TypedExpr) -> bool {
        ValueParts::any_within(value, &|form| self.is_a_result_of(form))
    }

    fn is_a_result_of(self, form: &TypedExpr) -> bool {
        let effect = DropEffect::new(self.rules);
        ReferencedResults::borrows_given_by(form)
            .any(|borrow| effect.parts_with_one(borrow).next().is_some())
    }
}
