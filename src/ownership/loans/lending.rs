use super::access::Access;
use super::lent_place::LentPlace;
use super::loan_kind::LoanKind;
use super::loan_names::LoanNames;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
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
