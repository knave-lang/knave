use super::lent_extent::LentExtent;
use super::loan_origin::LoanOrigin;
use super::loan_place::LoanPlace;
use super::loan_terms::LoanTerms;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Clone, Copy)]
pub struct LentPlace<'l> {
    place: &'l LoanPlace,
    terms: LoanTerms,
    span: Span,
}

impl<'l> LentPlace<'l> {
    pub fn new(place: &'l LoanPlace, terms: LoanTerms, span: Span) -> Self {
        Self { place, terms, span }
    }

    pub fn origin(&self) -> LoanOrigin {
        self.terms.origin
    }

    pub fn named(&self, bindings: &BindingArena) -> String {
        self.place.named(bindings)
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn overlaps(&self, place: &LoanPlace) -> bool {
        self.place.overlaps(place)
    }

    pub fn needs(&self, local: &TypedBinder) -> bool {
        self.terms.extent == LentExtent::Place
            && self.root() == local.binding
            && !self.is_reached_through(local)
    }

    fn is_reached_through(&self, local: &TypedBinder) -> bool {
        local.ty.is_reference() && !self.place.path().is_whole()
    }

    pub fn root(&self) -> BindingId {
        self.place.root()
    }
}

#[cfg(test)]
mod tests {
    use super::LentPlace;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::lent_extent::LentExtent;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::ownership::loans::loan_terms::LoanTerms;
    use crate::types::{TypedControl, TypedExprKind};

    struct ArmPlace;

    impl ArmPlace {
        fn needs_its_binder(scrutinee: &str, body: &str) -> bool {
            Self::needs_its_binder_for(LentExtent::Place, scrutinee, body)
        }

        fn needs_its_binder_for(extent: LentExtent, scrutinee: &str, body: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "(defstruct car :make string)\n\n(defn main ()\n  (local owned (->car :make (str \"a\")))\n  (local m (match {scrutinee} (c {body})))\n  (prn m))",
            ));
            let TypedExprKind::Control(TypedControl::Match(matched)) = &source.bound("m").kind
            else {
                unreachable!("the value is a match")
            };
            let arm = &matched.arms[0];
            let binders = arm.pattern.binders();
            let argument = arm.body.tail().expect("a tail").children();
            let lent = argument.last().expect("an argument");
            let place = LoanPlace::of(lent).expect("a place");
            let terms = LoanTerms {
                extent,
                ..LoanTerms::default()
            };
            LentPlace::new(&place, terms, lent.span).needs(binders[0])
        }
    }

    #[test]
    fn a_field_of_an_owned_binder_needs_it() {
        assert!(ArmPlace::needs_its_binder("owned", "(len (:make c))"));
    }

    #[test]
    fn a_field_behind_a_reference_binder_does_not_need_it() {
        assert!(!ArmPlace::needs_its_binder(
            "(ref owned)",
            "(len (:make c))"
        ));
    }

    #[test]
    fn a_reference_binder_needs_itself() {
        assert!(ArmPlace::needs_its_binder("(ref owned)", "(ref c)"));
    }

    #[test]
    fn what_a_reference_binder_refers_to_does_not_need_it() {
        assert!(!ArmPlace::needs_its_binder_for(
            LentExtent::Referent,
            "(ref owned)",
            "(ref c)"
        ));
    }
}
