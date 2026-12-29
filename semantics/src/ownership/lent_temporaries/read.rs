use super::passed::Passed;
use crate::ownership::bound_locals::TakenPart;
use crate::ownership::loan_slots::WantedSlots;
use crate::ownership::result_source::ResultSource;
use crate::types::TypedExpr;

pub(super) type Part<'e> = (&'e TypedExpr, WantedSlots);

pub(super) enum Read<'e> {
    Source(ResultSource<'e>),
    Lent(Part<'e>),
    Whole(&'e TypedExpr),
    Borrowed(&'e TypedExpr),
    Behind(Part<'e>),
    Referent(Part<'e>),
    Held(Part<'e>),
    Built(Part<'e>),
    Bound(BoundRead<'e>),
    Chosen(&'e TypedExpr, Vec<Read<'e>>),
    Call(&'e TypedExpr, Vec<ResultSource<'e>>),
    DroppedEarly(&'e TypedExpr),
    Parts(&'e TypedExpr, Vec<Part<'e>>),
}

#[derive(Clone, Copy)]
pub(super) enum Step<'e> {
    Binding(&'e TypedExpr, &'e TypedExpr),
    View(&'e TypedExpr),
    Same,
}

pub(super) struct BoundRead<'e> {
    pub local: &'e TypedExpr,
    pub bound: &'e TypedExpr,
    pub binding: Binding<'e>,
    pub next: Box<Read<'e>>,
}

#[derive(Clone, Copy)]
pub(super) enum Binding<'e> {
    Let,
    LoopStart,
    Pattern(TakenPart<'e>),
}

pub(super) type ReadAs<'e> = fn(Part<'e>) -> Read<'e>;

impl<'e> Read<'e> {
    pub(super) fn of(value: &'e TypedExpr, wanted: WantedSlots) -> Self {
        if value.ty.is_reference() {
            Self::Lent((value, wanted))
        } else {
            Self::Held((value, wanted))
        }
    }

    pub(super) fn step(&self) -> Step<'e> {
        match self {
            Self::Bound(BoundRead { local, bound, .. }) => Step::Binding(local, bound),
            Self::Call(call, _) => Step::View(call),
            _ => Step::Same,
        }
    }

    pub(super) fn passing(&self, passed: Passed) -> Passed {
        match self {
            Self::Source(source) => Passed::ByCoercion(source.coerced_references()),
            Self::Bound(BoundRead {
                binding: Binding::Let,
                ..
            }) => Passed::ToALet,
            Self::Bound(_) | Self::Referent(_) | Self::Parts(..) => Passed::AS_IT_IS,
            _ => passed,
        }
    }
}
