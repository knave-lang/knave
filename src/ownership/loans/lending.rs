use super::access::Access;
use super::lent_place::LentPlace;
use super::loan_kind::LoanKind;
use super::loan_names::LoanNames;
use super::loan_origin::LoanOrigin;
use super::loan_place::LoanPlace;
use super::loan_terms::LoanTerms;
use super::place_access::PlaceAccess;
use crate::source::Span;

pub struct Lending {
    place: LoanPlace,
    kind: &'static dyn LoanKind,
    span: Span,
    terms: LoanTerms,
}

impl Lending {
    pub fn new(place: LoanPlace, kind: &'static dyn LoanKind, span: Span) -> Self {
        Self {
            place,
            kind,
            span,
            terms: LoanTerms::default(),
        }
    }

    pub fn on(self, terms: LoanTerms) -> Self {
        Self { terms, ..self }
    }

    pub fn lent(&self) -> LentPlace<'_> {
        LentPlace::new(&self.place, self.terms, self.span)
    }

    pub fn excluding(&self, access: &PlaceAccess) -> Option<&'static dyn Access> {
        access.excluding(&self.place, self.kind).filter(|excluded| {
            self.terms.origin == LoanOrigin::Capture
                || !excluded.spares_all_but_borrowing_captures()
        })
    }

    pub fn access(&self) -> PlaceAccess {
        PlaceAccess::new(self.place.clone(), self.kind.access(), self.span)
    }

    pub fn is_exclusive(&self) -> bool {
        self.kind.is_exclusive()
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
