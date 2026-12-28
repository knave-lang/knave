use super::built_temporaries::BuiltTemporaries;
use super::drop_point::DropPoint;
use super::drop_points::DropPoints;
use super::drop_scope::DropScope;
use super::early_drop_searches::EarlyDropSearches;
use super::lenders::Lenders;
use super::local_owners::LocalOwners;
use super::passed::Passed;
use super::reached_value::ReachedValue;
use super::read_back::ReadBack;
use super::settled_questions::{Question, SettledQuestions};
use crate::ownership::bound_locals::{BoundLocal, LoopBinder, TakenPart};
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::ownership::result_source::ResultSource;
use crate::types::{PositionTie, TypedExpr, TypedExprKind};

pub struct ArgumentWalk<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    owners: LocalOwners<'w, 'b, 'p, 'e>,
    temporaries: BuiltTemporaries<'w, 'b, 'p, 'e>,
    passed: Passed,
    settled: &'w SettledQuestions,
    early_drops: &'w EarlyDropSearches<'w, 'p>,
}

type Follow<'w, 'b, 'p, 'e> =
    fn(&ArgumentWalk<'w, 'b, 'p, 'e>, &'e TypedExpr, &WantedSlots) -> Option<ReachedValue<'e>>;

impl<'w, 'b, 'p, 'e> ArgumentWalk<'w, 'b, 'p, 'e> {
    pub(super) fn new(
        owners: LocalOwners<'w, 'b, 'p, 'e>,
        scope: DropScope<'e>,
        (early_drops, settled): (&'w EarlyDropSearches<'w, 'p>, &'w SettledQuestions),
    ) -> Self {
        Self {
            lenders: owners.lenders,
            owners,
            temporaries: BuiltTemporaries::new(owners.lenders, owners.place, scope),
            passed: Passed::AS_IT_IS,
            settled,
            early_drops,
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
        self.unless_settled(
            Question::what_lends,
            (argument, wanted),
            Self::read_or_borrowed,
        )
    }

    fn unless_settled(
        &self,
        question: fn(&TypedExpr, &WantedSlots) -> Question,
        (value, wanted): (&'e TypedExpr, &WantedSlots),
        follow: Follow<'w, 'b, 'p, 'e>,
    ) -> Option<ReachedValue<'e>> {
        if !self.owners.place.is_a_drop_point() {
            return follow(self, value, wanted);
        }
        let question = question(value, wanted);
        if self.settled.include(&question) {
            return None;
        }
        let reached = follow(self, value, wanted);
        if reached.is_none() && self.temporaries.settle_what_they_enclose() {
            self.settled.settle(question);
        }
        reached
    }

    fn read_or_borrowed(
        &self,
        argument: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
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
                ArgumentWalk::new(
                    owners,
                    DropScope::LiftedFrom(value),
                    (self.early_drops, self.settled),
                )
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
        self.unless_settled(
            Question::what_holds,
            (value, wanted),
            Self::held_among_parts,
        )
    }

    fn held_among_parts(
        &self,
        value: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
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
        self.early_drops.first_search_of(call)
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
        #[cfg(test)]
        tests::InnermostVisits::count(source.argument());
        let clone = self.lenders.clones.lent_by(source);
        if let Some(clone) = clone.and_then(|clone| self.temporaries.dropped(clone)) {
            return Some(clone);
        }
        let outlived = source.lives_with_its_result() && self.temporaries.end_before_the_result();
        let argument = source.argument();
        match source.tie() {
            PositionTie::Lent | PositionTie::LentOutermost => {
                self.lent_by(argument, source.wanted())
            }
            PositionTie::Held | PositionTie::HeldBeneath if outlived => {
                self.borrowed_with_its_parts(argument, source.wanted())
            }
            PositionTie::Held | PositionTie::HeldBeneath => self.held_in(argument, source.wanted()),
        }
    }

    fn borrowed_with_its_parts(
        &self,
        argument: &'e TypedExpr,
        wanted: &WantedSlots,
    ) -> Option<ReachedValue<'e>> {
        let borrowed = self.borrowed_whole(argument);
        if argument.ty.is_reference() {
            borrowed
        } else {
            borrowed.or_else(|| self.held_in(argument, wanted))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use crate::ownership::OwnershipChecker;
    use crate::types::{InstantiationReport, TypedExpr, TypedSource};

    thread_local! {
        static VISITS: Cell<usize> = const { Cell::new(0) };
    }

    pub struct InnermostVisits;

    impl InnermostVisits {
        pub fn count(argument: &TypedExpr) {
            if argument.is_place() {
                VISITS.with(|visits| visits.set(visits.get() + 1));
            }
        }

        fn take() -> usize {
            VISITS.with(Cell::take)
        }
    }

    struct NestedCalls {
        level: &'static str,
    }

    impl NestedCalls {
        const DEPTH: usize = 6;

        fn assert_that_visits_grow_with_depth(&self) {
            let shallow = self.visits(Self::DEPTH);
            assert!(shallow > 0);
            let deep = self.visits(2 * Self::DEPTH);
            assert!(deep <= 2 * shallow, "{shallow} visits grew to {deep}");
        }

        fn visits(&self, depth: usize) -> usize {
            InnermostVisits::take();
            let mut program = TypedSource::expand(&self.source(depth)).typed();
            OwnershipChecker::check(&mut program, &InstantiationReport::default())
                .expect("the argument lends no temporary");
            InnermostVisits::take()
        }

        fn source(&self, depth: usize) -> String {
            let innermost = "(as-str y)".to_string();
            let argument = (0..depth).fold(innermost, |nested, _| self.level.replace('_', &nested));
            format!(
                "(type same (fn ((ref str)) (ref str)))
                (defn same (text) text)
                (defn hello (name) (fn () (println \"hi\" name)))
                (defn main ()
                  (local y (str \"b\"))
                  (local f (hello {argument}))
                  (f))"
            )
        }
    }

    #[test]
    fn a_call_with_a_written_tie_follows_its_argument_once() {
        NestedCalls { level: "(same _)" }.assert_that_visits_grow_with_depth();
    }

    #[test]
    fn a_template_that_drops_its_argument_early_follows_it_once() {
        NestedCalls { level: "(trim _)" }.assert_that_visits_grow_with_depth();
    }

    #[test]
    fn an_if_between_calls_follows_each_choice_once() {
        let level = "(same (if (= 1 1) _ \"k\"))";
        NestedCalls { level }.assert_that_visits_grow_with_depth();
    }
}
