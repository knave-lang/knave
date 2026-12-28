use super::access::Access;
use super::lent_extent::LentExtent;
use super::lent_place::LentPlace;
use super::loan_kind::LoanKind;
use super::loan_names::LoanNames;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Clone)]
pub struct Lending {
    place: LoanPlace,
    kind: &'static dyn LoanKind,
    span: Span,
    extent: LentExtent,
}

impl PartialEq for Lending {
    fn eq(&self, other: &Self) -> bool {
        self.place == other.place
            && self.kind.is_exclusive() == other.kind.is_exclusive()
            && self.span == other.span
    }
}

impl Lending {
    pub fn new(place: LoanPlace, kind: &'static dyn LoanKind, span: Span) -> Self {
        Self {
            place,
            kind,
            span,
            extent: LentExtent::Place,
        }
    }

    pub fn over(self, extent: LentExtent) -> Self {
        Self { extent, ..self }
    }

    pub fn needs(&self, local: &TypedBinder) -> bool {
        self.extent == LentExtent::Place && self.place.is_part_of(local)
    }

    pub fn lent(&self) -> LentPlace<'_> {
        LentPlace::new(&self.place, self.kind, self.span)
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
