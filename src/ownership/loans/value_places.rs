use super::body_builder::BodyBuilder;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use crate::types::{TypedArm, TypedExpr, TypedExprKind};

pub struct ValuePlaces<'w> {
    rules: &'w LoanRules<'w>,
}

impl<'w> ValuePlaces<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self { rules }
    }

    pub fn copied_by(&self, read: &TypedExpr, builder: &BodyBuilder<'_>) -> Option<LoanPlace> {
        let place = match &read.kind {
            TypedExprKind::Deref(reference) => LoanPlace::of(reference),
            _ => LoanPlace::of(read),
        }?;
        let is_copied = builder.may_have_lent_as_mut(&place)
            && !read.ty.is_reference()
            && !self.rules.moves(&read.ty);
        is_copied.then_some(place)
    }

    pub fn moved_by(&self, arm: &TypedArm, scrutinee: &TypedExpr) -> Option<LoanPlace> {
        let takes_a_value = arm
            .pattern
            .binders()
            .into_iter()
            .any(|binder| self.rules.moves(&binder.ty));
        LoanPlace::of(scrutinee).filter(|_| takes_a_value)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    #[test]
    fn a_copy_of_a_place_that_nothing_lent_as_mut_is_no_access() {
        let source = LoanSource::new(
            "(defn main ()\n  (local n 1)\n  (local r (ref n))\n  (println (+ n 1) (deref r)))",
        );
        assert!(!source.report().contains("copy `n`"));
    }

    #[test]
    fn a_copy_of_a_place_lent_as_mut_before_is_an_access() {
        let source = LoanSource::new(
            "(defn main ()\n  (local n 1)\n  (local r (mut n))\n  (println (+ n 1) (deref r)))",
        );
        assert!(source.line_of("copy `n`").ends_with("held by `r`"));
    }
}
