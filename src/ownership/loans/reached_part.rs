use std::borrow::Cow;
use std::rc::Rc;

use super::capture_holding::CaptureHolding;
use super::capture_uses::CaptureUse;
use super::loan_place::LoanPlace;
use super::type_moves::TypeMoves;
use crate::core::ReferenceKind;
use crate::ownership::captured_extent::CapturedExtent;
use crate::ownership::matched_place::{MatchedPlace, PartReading};
use crate::ownership::part_types::PartTypes;
use crate::source::Span;
use crate::types::{FieldPlace, Type};

#[derive(Clone)]
pub struct ReachedPart<'l> {
    place: LoanPlace,
    captured: Cow<'l, Type>,
    kind: ReferenceKind,
    span: Span,
    holding: CaptureHolding,
}

impl ReachedPart<'_> {
    pub fn held_as(self, holding: CaptureHolding) -> Self {
        Self { holding, ..self }
    }

    pub fn into_place(self) -> LoanPlace {
        self.place
    }

    pub fn place(&self) -> &LoanPlace {
        &self.place
    }

    pub fn captured(&self) -> &Type {
        &self.captured
    }

    pub fn is_changed(&self) -> bool {
        self.kind == ReferenceKind::Mutable
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn holding(&self) -> CaptureHolding {
        self.holding
    }
}

struct CapturedValue<'l> {
    place: LoanPlace,
    ty: Cow<'l, Type>,
}

pub struct ReachedParts<'r, 'l> {
    rules: &'r TypeMoves<'r>,
    used: &'r CaptureUse<'l>,
}

impl<'r, 'l> ReachedParts<'r, 'l> {
    pub fn new(rules: &'r TypeMoves<'r>, used: &'r CaptureUse<'l>) -> Self {
        Self { rules, used }
    }

    pub fn borrowed(&self) -> Vec<ReachedPart<'l>> {
        let captured = self.captured();
        if captured.ty.is_reference() {
            vec![self.part(self.used.place.clone(), captured.ty)]
        } else {
            self.parts_of(captured, |_| true)
        }
    }

    pub fn taken_when_made(&self) -> Vec<ReachedPart<'l>> {
        self.undivided(self.parts_of(self.captured(), |_| true))
    }

    pub fn taken_by_a_call(&self) -> Vec<ReachedPart<'l>> {
        let taken = |reading| reading == PartReading::Taken;
        self.undivided(self.parts_of(self.captured(), taken))
    }

    fn captured(&self) -> CapturedValue<'l> {
        let whole = CapturedValue {
            place: self.used.place.clone(),
            ty: Cow::Borrowed(&self.used.read.ty),
        };
        match self.used.read.field_place() {
            Some(place) if place.reads_field() => self.captured_field(&place).unwrap_or(whole),
            _ => whole,
        }
    }

    fn captured_field(&self, place: &FieldPlace<'_>) -> Option<CapturedValue<'l>> {
        let parts = PartTypes::new(self.rules.types());
        let mut ty = place.root_type.clone();
        let mut depth = 0;
        while let Some(label) = place.path.get(depth).filter(|_| !ty.is_reference()) {
            ty = parts.at(&ty, label)?;
            depth += 1;
        }
        Some(CapturedValue {
            place: self.used.place.at(self.used.place.path().around(depth)),
            ty: Cow::Owned(ty),
        })
    }

    fn parts_of(
        &self,
        captured: CapturedValue<'l>,
        include: impl Fn(PartReading) -> bool,
    ) -> Vec<ReachedPart<'l>> {
        match self.used.extent {
            CapturedExtent::Whole => vec![self.part(captured.place, captured.ty)],
            CapturedExtent::Updated(fields) => (self.rules.update_bases())
                .unlisted_fields(&captured.ty, fields)
                .into_iter()
                .map(|(name, field)| self.part_within(&[name], field))
                .collect(),
            CapturedExtent::Matched(matched) => (MatchedPlace::of(matched, self.rules.types()))
                .into_parts()
                .filter(|part| include(part.reading))
                .map(|part| self.part_within(&part.path, part.part_type))
                .collect(),
        }
    }

    fn undivided(&self, parts: Vec<ReachedPart<'l>>) -> Vec<ReachedPart<'l>> {
        (parts.into_iter())
            .map(|part| match self.rules.moving(&part.captured) {
                Some(_) => self.with_its_undivided_owner(part),
                None => part,
            })
            .collect()
    }

    fn with_its_undivided_owner(&self, part: ReachedPart<'l>) -> ReachedPart<'l> {
        let used = self.used.place.path().fields().len();
        let within = (part.place.path().fields().get(used..)).unwrap_or_default();
        match self.rules.undivided_depth(self.used.read, within) {
            Some(depth) => ReachedPart {
                place: part.place.at(part.place.path().around(depth)),
                ..part
            },
            None => part,
        }
    }

    fn part_within(&self, path: &[Rc<str>], captured: Type) -> ReachedPart<'l> {
        self.part(
            self.used.place.at(self.used.place.path().joined(path)),
            Cow::Owned(captured),
        )
    }

    fn part(&self, place: LoanPlace, captured: Cow<'l, Type>) -> ReachedPart<'l> {
        ReachedPart {
            place,
            captured,
            kind: self.used.kind,
            span: self.used.read.span,
            holding: CaptureHolding::Borrowed,
        }
    }
}
