use super::built_temporaries::BuiltTemporaries;
use super::drop_point::DropPoint;
use super::drop_points::DropPoints;
use super::drop_scope::DropScope;
use super::lenders::Lenders;
use super::local_owners::LocalOwners;
use super::passed::Passed;
use super::reached_value::ReachedValue;
use super::read_back::ReadBack;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals, LoopBinder, TakenPart};
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::ownership::owned_parameters::OwnedParameters;
use crate::ownership::result_source::ResultSource;
use crate::types::{PositionTie, TypedExpr, TypedExprKind};

pub struct ArgumentWalk<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    owners: LocalOwners<'w, 'b, 'p, 'e>,
    temporaries: BuiltTemporaries<'w, 'b, 'p, 'e>,
    passed: Passed,
}

type Follow<'w, 'b, 'p, 'e> =
    fn(&ArgumentWalk<'w, 'b, 'p, 'e>, &'e TypedExpr, &WantedSlots) -> Option<ReachedValue<'e>>;

impl<'w, 'b, 'p, 'e> ArgumentWalk<'w, 'b, 'p, 'e> {
    pub(super) fn among(owners: LocalOwners<'w, 'b, 'p, 'e>, scope: DropScope<'e>) -> Self {
        Self {
            lenders: owners.lenders,
            owners,
            temporaries: BuiltTemporaries::new(owners.lenders, owners.place, scope),
            passed: Passed::AS_IT_IS,
        }
    }

    fn within(&self, scope: DropScope<'e>) -> Self {
        Self {
            temporaries: self.temporaries.within(scope),
            ..*self
        }
    }

    pub(super) fn passing(&self, passed: Passed) -> Self {
        Self { passed, ..*self }
    }

    fn reached_from(&self, value: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        if value.ty.is_reference() {
            self.lent_by(value, wanted)
        } else {
            self.held_in(value, wanted)
        }
    }

    fn lent_by(&self, argument: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        if let Some(read) = self.lenders.holders.reborrowed_read(argument) {
            let read_as = CoercedReferences::between(&read.ty, &argument.ty);
            self.borrowed_through(read, &read_as.behind(wanted))
        } else if wanted.take_the_reference() {
            self.borrowed_whole(argument)
        } else {
            self.held_behind(argument, wanted)
        }
    }

    fn held_behind(
        &self,
        argument: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        match &argument.kind {
            TypedExprKind::Borrow(_, value) if value.ty == argument.ty => {
                self.borrowed_through(value, wanted)
            }
            TypedExprKind::Borrow(_, value) => {
                (self.passing(Passed::AS_IT_IS)).held_in(value, &wanted.of_the_referent())
            }
            _ if argument.ty.is_reference() => self.borrowed_through(argument, wanted),
            _ => self.held_in(argument, &wanted.of_the_referent()),
        }
    }

    fn borrowed_whole(&self, argument: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let value = match &argument.kind {
            TypedExprKind::Borrow(_, value) => value,
            _ => argument,
        };
        if let Some(owned) = self.owners.borrowed_by(argument) {
            return Some(owned);
        }
        let wanted = WantedSlots::all();
        if let Some(found) = self.through_bound(value, &wanted, Self::lent_by) {
            return found;
        }
        if value.ty.is_reference() {
            return (self.borrowed_through(value, &wanted))
                .or_else(|| self.temporaries.dropped_with_the_template(argument));
        }
        (self.owners.owned_parameter(value)).or_else(|| self.temporaries.dropped(value))
    }

    fn dropped_at(
        &self,
        points: impl FnOnce(DropPoints<'w, 'p, 'e>) -> Vec<DropPoint<'w, 'p, 'e>>,
    ) -> Option<ReachedValue<'e>> {
        let points = points(self.temporaries.drop_points()?);
        points.iter().find_map(|point| {
            (point.values().iter()).find_map(|(value, wanted)| {
                let owners = LocalOwners::at_a_drop_point(point, self.lenders);
                ArgumentWalk::among(owners, DropScope::LiftedFrom(value))
                    .reached_from(value, wanted)
            })
        })
    }

    fn held_in(&self, value: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        if wanted.is_empty() {
            return None;
        }
        if value.ty.is_reference() {
            return self.borrowed_through(value, wanted);
        }
        if !self.lenders.program.type_holds_borrow(&value.ty) {
            return None;
        }
        if let Some(found) = self.through_bound(value, wanted, Self::held_in) {
            return found;
        }
        if let Some(dropped) = self.dropped_at(|points| points.at_the_owner(value)) {
            return Some(dropped);
        }
        if let Some(found) = self.kept_by_a_call(value, wanted) {
            return found;
        }
        if let Some(chosen) = self.lenders.chosen_values(value) {
            return self.first_chosen((value, chosen), wanted, Self::held_in);
        }
        self.first_held(value, wanted)
    }

    fn borrowed_through(
        &self,
        reference: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        if let Some(value) = ReadBack::of(reference) {
            return self.borrowed_through(value, wanted);
        }
        if let Some(read) = self.owners.kept_read(reference, wanted) {
            return Some(read);
        }
        if let Some(found) = self.through_bound(reference, wanted, Self::lent_by) {
            return found;
        }
        if let TypedExprKind::Borrow(..) = reference.kind {
            return self.lent_by(reference, wanted);
        }
        if let Some(chosen) = self.lenders.chosen_values(reference) {
            return self.first_chosen((reference, chosen), wanted, Self::lent_by);
        }
        if let Some(found) = self.kept_by_a_call(reference, wanted) {
            return found;
        }
        self.first_held(reference, wanted)
    }

    fn first_chosen(
        &self,
        (block, chosen): (&'e TypedExpr, Vec<&'e TypedExpr>),
        wanted: &WantedSlots,
        follow: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<ReachedValue<'e>> {
        let dropped = self.dropped_at(|points| points.at_the_end_of(block, self.passed));
        dropped.or_else(|| {
            chosen.into_iter().find_map(|value| {
                let coerced = CoercedReferences::between(&value.ty, &block.ty);
                follow(self, value, &coerced.behind(wanted))
            })
        })
    }

    fn first_held(&self, holder: &'e TypedExpr, wanted: &WantedSlots) -> Option<ReachedValue<'e>> {
        let part_walk = Self {
            temporaries: self.temporaries.read_from(holder),
            ..self.passing(Passed::AS_IT_IS)
        };
        (self.owners.parts_passed_on(holder, wanted))
            .find_map(|(part, wanted)| part_walk.held_in(part, &wanted))
    }

    fn through_bound(
        &self,
        value: &'e TypedExpr,
        wanted: &WantedSlots,
        same_mode: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<Option<ReachedValue<'e>>> {
        match self.owners.followed(value)? {
            BoundLocal::Value(bound) => {
                let initializer = self.within(DropScope::LiftedFrom(bound));
                let bound = (value, bound, Passed::ToALet);
                Some(initializer.through_statement(bound, wanted, same_mode))
            }
            BoundLocal::LoopBinder(LoopBinder { start, .. }) => {
                let initializer = self.within(self.temporaries.scope.at_a_loop_start(start));
                let bound = (value, start, Passed::AS_IT_IS);
                Some(initializer.through_statement(bound, wanted, same_mode))
            }
            BoundLocal::Whole(_, taken)
            | BoundLocal::PartOf(_, taken)
            | BoundLocal::Untraced(taken) => Some(self.through_pattern((value, taken), wanted)),
            BoundLocal::Unresolved => Some(None),
        }
    }

    fn through_pattern(
        &self,
        (binder, taken): (&'e TypedExpr, TakenPart<'e>),
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        let dropped = self.dropped_at(|points| points.at_the_head_of(taken, binder));
        let wanted = self.lenders.holders.of_the_match(taken, binder, wanted);
        let matched = (binder, taken.matched(), Passed::AS_IT_IS);
        dropped.or_else(|| self.through_local(matched, &wanted, Self::held_in))
    }

    fn through_statement(
        &self,
        (local, bound, passed): (&'e TypedExpr, &'e TypedExpr, Passed),
        wanted: &WantedSlots,
        follow: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<ReachedValue<'e>> {
        self.dropped_at(|points| points.at_the_statement_of(bound))
            .or_else(|| self.through_local((local, bound, passed), wanted, follow))
    }

    fn through_local(
        &self,
        (local, bound, passed): (&'e TypedExpr, &'e TypedExpr, Passed),
        wanted: &WantedSlots,
        follow: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<ReachedValue<'e>> {
        follow(&self.passing(passed), bound, wanted).map(|reached| reached.bound_to(local, bound))
    }

    fn kept_by_a_call(
        &self,
        call: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<Option<ReachedValue<'e>>> {
        let sources = self.lenders.sources.of(call, wanted)?;
        let reached = (self.first_temporary(sources)).or_else(|| self.dropped_early_by(call));
        Some(reached.map(|reached| reached.viewed_by(call)))
    }

    fn dropped_early_by(&self, call: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let points = self.temporaries.drop_points()?;
        if !points.scope.ends_before_the_result() {
            return None;
        }
        let in_the_call = BoundLocals::in_value(call, self.lenders.parts);
        let owned_parameters = OwnedParameters::default();
        let locals = (&in_the_call, &in_the_call);
        let owners = LocalOwners::of_a_call(self.lenders, &owned_parameters, locals);
        ArgumentWalk::among(owners, DropScope::Call)
            .first_temporary(self.lenders.sources.dropped_early(call))
    }

    pub(super) fn first_temporary(
        &self,
        sources: impl IntoIterator<Item = ResultSource<'e>>,
    ) -> Option<ReachedValue<'e>> {
        sources.into_iter().find_map(|source| {
            let passed = Passed::ByCoercion(source.coerced_references());
            self.passing(passed).reached_through(&source)
        })
    }

    pub(super) fn reached_through(&self, source: &ResultSource<'e>) -> Option<ReachedValue<'e>> {
        let clone = self.lenders.clones.lent_by(source);
        if let Some(clone) = clone.and_then(|clone| self.temporaries.dropped(clone)) {
            return Some(clone);
        }
        let outlived = source.lives_with_its_result() && self.temporaries.end_before_the_result();
        let argument = outlived.then(|| self.borrowed_whole(source.argument()));
        argument.flatten().or_else(|| match source.tie() {
            PositionTie::Lent | PositionTie::LentOutermost => {
                self.lent_by(source.argument(), source.wanted())
            }
            PositionTie::Held | PositionTie::HeldBeneath => {
                self.held_in(source.argument(), source.wanted())
            }
        })
    }
}
