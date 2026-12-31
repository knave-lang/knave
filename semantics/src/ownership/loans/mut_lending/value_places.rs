use super::possible_mut_loans::PossibleMutLoans;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::loan_rules::LoanRules;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub struct ValuePlaces<'w> {
    rules: &'w LoanRules<'w>,
}

impl<'w> ValuePlaces<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self { rules }
    }

    pub fn copied_by(
        &self,
        read: &TypedExpr,
        lent: &PossibleMutLoans<'_, '_>,
    ) -> Option<LoanPlace> {
        let place = match &read.kind {
            TypedExprKind::Deref(reference) => LoanPlace::of(reference),
            TypedExprKind::Leaf(TypedLeaf::Local(_))
            | TypedExprKind::Struct(TypedStructExpr::Field(..)) => LoanPlace::of(read),
            _ => None,
        }?;
        let is_copied = lent.may_include(&place)
            && !read.ty.is_reference()
            && !self.rules.owned_types().move_when_read(&read.ty);
        is_copied.then_some(place)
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
