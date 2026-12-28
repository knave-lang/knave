use super::drop_points::DropPoints;
use super::drop_scope::DropScope;
use super::lenders::Lenders;
use super::read::{Binding, BoundRead, Part, Read, ReadAs};
use super::read_back::ReadBack;
use super::walk_place::WalkPlace;
use crate::ownership::bound_locals::{BoundLocal, LoopBinder, TakenPart};
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::ownership::result_source::ResultSource;
use crate::types::{PositionTie, TypedBinder, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub(super) struct Reads<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    place: WalkPlace<'w, 'b, 'p, 'e>,
    scope: DropScope<'e>,
}

impl<'w, 'b, 'p, 'e> Reads<'w, 'b, 'p, 'e> {
    pub(super) fn new(
        lenders: &'w Lenders<'p>,
        place: WalkPlace<'w, 'b, 'p, 'e>,
        scope: DropScope<'e>,
    ) -> Self {
        Self {
            lenders,
            place,
            scope,
        }
    }

    pub(super) fn past(self, read: &Read<'e>) -> Self {
        let Read::Bound(BoundRead { bound, binding, .. }) = read else {
            return self;
        };
        let scope = match binding {
            Binding::Let => DropScope::LiftedFrom(bound),
            Binding::LoopStart => self.scope.at_a_loop_start(bound),
            Binding::Pattern(_) => self.scope,
        };
        Self { scope, ..self }
    }

    pub(super) fn drop_points(&self) -> Option<DropPoints<'w, 'p, 'e>> {
        (!self.place.is_a_drop_point()).then(|| DropPoints::new(self.lenders, self.scope))
    }

    pub(super) fn end_with(&self, temporary: &TypedExpr) -> bool {
        self.end_before_the_result() || !self.scope.lifts(temporary, self.lenders.program)
    }

    fn end_before_the_result(&self) -> bool {
        self.place.is_a_drop_point() || self.scope.ends_before_the_result()
    }

    pub(super) fn after(&self, read: Read<'e>) -> Vec<Read<'e>> {
        match read {
            Read::Source(source) => self.of_the_source(&source),
            Read::Lent((argument, wanted)) => vec![self.of_the_loan(argument, &wanted)],
            Read::Whole(argument) => self.of_the_whole(argument),
            Read::Behind(part) => self.behind(part).into_iter().collect(),
            Read::Held(part) | Read::Referent(part) => self.held_by(part).into_iter().collect(),
            Read::Built(part) => vec![self.of_the_built(part, Read::Held)],
            Read::Bound(bound) => vec![*bound.next],
            Read::Chosen(_, values) => values,
            Read::Call(call, sources) => (sources.into_iter().map(Read::Source))
                .chain([Read::DroppedEarly(call)])
                .collect(),
            Read::Parts(_, parts) => parts.into_iter().map(Read::Held).collect(),
            Read::Borrowed(_) | Read::DroppedEarly(_) => Vec::new(),
        }
    }

    fn of_the_source(&self, source: &ResultSource<'e>) -> Vec<Read<'e>> {
        let argument = source.argument();
        let part = (argument, source.wanted().clone());
        match source.tie() {
            PositionTie::Lent | PositionTie::LentOutermost => vec![Read::Lent(part)],
            PositionTie::Held | PositionTie::HeldBeneath if !self.outlive(source) => {
                vec![Read::Held(part)]
            }
            _ if argument.ty.is_reference() => vec![Read::Whole(argument)],
            _ => vec![Read::Whole(argument), Read::Held(part)],
        }
    }

    fn outlive(&self, source: &ResultSource) -> bool {
        source.lives_with_its_result() && self.end_before_the_result()
    }

    fn of_the_loan(&self, argument: &'e TypedExpr, wanted: &WantedSlots) -> Read<'e> {
        if let Some(read) = self.lenders.holders.reborrowed_read(argument) {
            let read_as = CoercedReferences::between(&read.ty, &argument.ty);
            Read::Behind((read, read_as.behind(wanted)))
        } else if wanted.take_the_reference() {
            Read::Whole(argument)
        } else {
            Self::beneath_the_loan(argument, wanted)
        }
    }

    fn beneath_the_loan(argument: &'e TypedExpr, wanted: &WantedSlots) -> Read<'e> {
        match &argument.kind {
            TypedExprKind::Borrow(_, value) if value.ty == argument.ty => {
                Read::Behind((value, wanted.clone()))
            }
            TypedExprKind::Borrow(_, value) => Read::Referent((value, wanted.of_the_referent())),
            _ if argument.ty.is_reference() => Read::Behind((argument, wanted.clone())),
            _ => Read::Held((argument, wanted.of_the_referent())),
        }
    }

    fn of_the_whole(&self, argument: &'e TypedExpr) -> Vec<Read<'e>> {
        let value = match &argument.kind {
            TypedExprKind::Borrow(_, value) => value,
            _ => argument,
        };
        let part = (value, WantedSlots::all());
        if let Some(followed) = self.followed(value) {
            return self
                .of_the_binding(followed, part, Read::Lent)
                .into_iter()
                .collect();
        }
        if value.ty.is_reference() {
            vec![Read::Behind(part), Read::Borrowed(argument)]
        } else {
            vec![Read::Borrowed(argument)]
        }
    }

    fn behind(&self, (reference, wanted): Part<'e>) -> Option<Read<'e>> {
        if let Some(value) = ReadBack::of(reference) {
            return Some(Read::Behind((value, wanted)));
        }
        if let Some(followed) = self.followed(reference) {
            return self.of_the_binding(followed, (reference, wanted), Read::Lent);
        }
        Some(match reference.kind {
            TypedExprKind::Borrow(..) => Read::Lent((reference, wanted)),
            _ => self.of_the_built((reference, wanted), Read::Lent),
        })
    }

    fn held_by(&self, (value, wanted): Part<'e>) -> Option<Read<'e>> {
        if wanted.is_empty() {
            return None;
        }
        if value.ty.is_reference() {
            return Some(Read::Behind((value, wanted)));
        }
        if !self.lenders.program.type_holds_borrow(&value.ty) {
            return None;
        }
        match self.followed(value) {
            Some(followed) => self.of_the_binding(followed, (value, wanted), Read::Held),
            None => Some(Read::Built((value, wanted))),
        }
    }

    fn of_the_built(&self, (value, wanted): Part<'e>, read_as: ReadAs<'e>) -> Read<'e> {
        if let Some(chosen) = self.lenders.chosen_values(value) {
            let values = (chosen.into_iter()).map(|chosen| {
                let coerced = CoercedReferences::between(&chosen.ty, &value.ty);
                read_as((chosen, coerced.behind(&wanted)))
            });
            Read::Chosen(value, values.collect())
        } else if let Some(sources) = self.lenders.sources.of(value, &wanted) {
            Read::Call(value, sources)
        } else {
            Read::Parts(value, self.parts_passed_on(value, &wanted))
        }
    }

    fn parts_passed_on(&self, holder: &'e TypedExpr, wanted: &WantedSlots) -> Vec<Part<'e>> {
        let parts = self.lenders.holders.of(holder, wanted);
        (parts.into_iter().enumerate())
            .filter(|(position, (part, _))| {
                let local = self.place.bound().of(part);
                !local.is_some_and(|local| local.is_passed_again((holder, *position)))
            })
            .map(|(_, part)| part)
            .collect()
    }

    fn followed(&self, value: &TypedExpr) -> Option<BoundLocal<'e>> {
        Some(match self.place.bound().of(value)? {
            BoundLocal::LoopBinder(looped) if self.owns_its_value(looped.binder) => {
                BoundLocal::Unresolved
            }
            BoundLocal::Untraced(taken) if !self.place.may_leave_a_pattern_on(taken.matched()) => {
                BoundLocal::Unresolved
            }
            bound => bound,
        })
    }

    fn owns_its_value(&self, binder: &TypedBinder) -> bool {
        !self.lenders.program.type_holds_borrow(&binder.ty)
    }

    fn of_the_binding(
        &self,
        followed: BoundLocal<'e>,
        (local, wanted): Part<'e>,
        read_as: ReadAs<'e>,
    ) -> Option<Read<'e>> {
        let (bound, binding, next) = match followed {
            BoundLocal::Value(bound) => (bound, Binding::Let, read_as((bound, wanted))),
            BoundLocal::LoopBinder(LoopBinder { start, .. }) => {
                (start, Binding::LoopStart, read_as((start, wanted)))
            }
            BoundLocal::Whole(_, taken)
            | BoundLocal::PartOf(_, taken)
            | BoundLocal::Untraced(taken) => (
                taken.matched(),
                Binding::Pattern(taken),
                self.of_the_match(taken, local, &wanted),
            ),
            BoundLocal::Unresolved => return None,
        };
        Some(Read::Bound(BoundRead {
            local,
            bound,
            binding,
            next: Box::new(next),
        }))
    }

    fn of_the_match(
        &self,
        taken: TakenPart<'e>,
        binder: &TypedExpr,
        wanted: &WantedSlots,
    ) -> Read<'e> {
        let wanted = (self.lenders.holders).of_the_match(taken, binder, wanted);
        Read::Held((taken.matched(), wanted))
    }
}
