use super::access::Access;
use super::lent_place::LentPlace;
use super::loan_kind::LoanKind;
use super::loan_names::LoanNames;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use crate::core::ReferenceKind;
use crate::source::Span;

#[derive(Clone)]
pub struct Lending {
    place: LoanPlace,
    kind: &'static dyn LoanKind,
    span: Span,
}

impl PartialEq for Lending {
    fn eq(&self, other: &Self) -> bool {
        self.place == other.place
            && self.span == other.span
            && self.kind.is_exclusive() == other.kind.is_exclusive()
    }
}

impl Eq for Lending {}

impl From<&Lending> for ReferenceKind {
    fn from(lending: &Lending) -> Self {
        if lending.kind.is_exclusive() {
            Self::Mutable
        } else {
            Self::Shared
        }
    }
}

impl Lending {
    pub fn new(place: LoanPlace, kind: &'static dyn LoanKind, span: Span) -> Self {
        Self { place, kind, span }
    }

    pub fn lent(&self) -> LentPlace<'_> {
        LentPlace::new(&self.place, self.span)
    }

    pub fn excluding(&self, access: &PlaceAccess) -> Option<&'static dyn Access> {
        access.excluding(&self.place, self.kind)
    }

    pub fn overlaps(&self, place: &LoanPlace) -> bool {
        self.place.overlaps(place)
    }

    pub fn access(&self) -> PlaceAccess {
        PlaceAccess::new(self.place.clone(), self.kind.access(), self.span)
    }

    pub fn source_order(&self) -> (usize, usize) {
        (self.span.source().index(), self.span.range().start)
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        format!(
            "{}`{}` lent at {}",
            self.kind.written_prefix(),
            self.place.named(names.bindings()),
            names.position(self.span)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Lending;
    use crate::core::ReferenceKind;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::loan_kind::LoanKind;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::types::TypedExpr;

    struct LendingFixture {
        source: LambdaSource,
    }

    impl LendingFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main ()\n  (local v (vec 1))\n  (local a (len v))\n  (local w (ref v))\n  (local x (ref a))\n  (println (len w) x))",
                ),
            }
        }

        fn borrowed(&self, name: &str) -> &TypedExpr {
            self.source.bound(name).children()[0]
        }

        fn lending(&self, place: &str, span: &str, kind: ReferenceKind) -> Lending {
            Lending::new(
                LoanPlace::of(self.borrowed(place)).expect("a local is a place"),
                <dyn LoanKind>::of(kind),
                self.borrowed(span).span,
            )
        }
    }

    #[test]
    fn two_lendings_are_equal_only_with_the_same_place_span_and_kind() {
        let fixture = LendingFixture::new();
        let lending = fixture.lending("w", "w", ReferenceKind::Shared);
        assert!(lending == fixture.lending("w", "w", ReferenceKind::Shared));
        assert!(lending != fixture.lending("x", "w", ReferenceKind::Shared));
        assert!(lending != fixture.lending("w", "x", ReferenceKind::Shared));
        assert!(lending != fixture.lending("w", "w", ReferenceKind::Mutable));
    }
}
