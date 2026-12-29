use super::built_temporaries::BuiltTemporaries;
use super::drop_point::DropPoint;
use super::drop_scope::DropScope;
use super::followed_read::FollowedRead;
use super::lenders::Lenders;
use super::local_owners::LocalOwners;
use super::memory::Memory;
use super::passed::Passed;
use super::question::Question;
use super::reached_value::ReachedValue;
use super::read::{Binding, BoundRead, Read};
use super::reads::Reads;
use crate::ownership::bound_locals::BoundLocals;
use crate::ownership::result_source::ResultSource;
use crate::types::{TypedExpr, TypedExprKind};

pub(super) struct ArgumentWalk<'w, 'b, 'p, 'e, M> {
    lenders: &'w Lenders<'p>,
    owners: LocalOwners<'w, 'b, 'p, 'e>,
    reads: Reads<'w, 'b, 'p, 'e>,
    temporaries: BuiltTemporaries<'w, 'b, 'p, 'e>,
    passed: Passed,
    memory: &'w M,
}

impl<'w, 'b, 'p, 'e, M: Memory> ArgumentWalk<'w, 'b, 'p, 'e, M> {
    pub(super) fn new(
        owners: LocalOwners<'w, 'b, 'p, 'e>,
        scope: DropScope<'e>,
        memory: &'w M,
    ) -> Self {
        let reads = owners.reads_in(scope);
        Self {
            lenders: reads.lenders(),
            owners,
            reads,
            temporaries: reads.temporaries(),
            passed: Passed::AS_IT_IS,
            memory,
        }
    }

    pub(super) fn first_temporary(
        &self,
        sources: impl IntoIterator<Item = ResultSource<'e>>,
    ) -> Option<ReachedValue<'e>> {
        (sources.into_iter()).find_map(|source| self.follow(Read::Source(source)))
    }

    fn follow(&self, read: Read<'e>) -> Option<ReachedValue<'e>> {
        match self.question_of(&read) {
            Some(question) => (self.memory).answer_once(question, || self.reached_by(read)),
            None => self.reached_by(read),
        }
    }

    fn question_of(&self, read: &Read<'e>) -> Option<Question> {
        Some(Question {
            read: FollowedRead::of(read)?,
            asked_in_a_call: (self.reads.drop_points())
                .map(|points| points.asked_with(self.passed)),
            views: self.temporaries.views(),
            text: self.temporaries.text(),
        })
    }

    fn reached_by(&self, read: Read<'e>) -> Option<ReachedValue<'e>> {
        (self.dropped_at(&read)).or_else(|| self.reached_past(read))
    }

    fn reached_past(&self, read: Read<'e>) -> Option<ReachedValue<'e>> {
        let past = self.past(&read);
        let step = read.step();
        (self.reads.after(read).into_iter())
            .find_map(|next| past.follow(next))
            .map(|reached| reached.past(step))
    }

    fn past(&self, read: &Read<'e>) -> Self {
        Self {
            reads: self.reads.past(read),
            temporaries: self.temporaries.past(read),
            passed: read.passing(self.passed),
            ..*self
        }
    }

    fn dropped_at(&self, read: &Read<'e>) -> Option<ReachedValue<'e>> {
        match read {
            Read::Source(source) => self.dropped_clone(source),
            Read::Whole(argument) => self.owners.borrowed_by(argument),
            Read::Borrowed(argument) => self.dropped_borrow(argument),
            Read::Behind((reference, _)) => self.owners.field_of_a_parameter(reference),
            Read::DroppedEarly(call) => self.dropped_early_by(call),
            Read::Built(_) | Read::Bound(_) | Read::Chosen(..) => {
                self.first_dropped_at(&self.drop_points_of(read))
            }
            Read::Lent(_)
            | Read::Referent(_)
            | Read::Held(_)
            | Read::Call(..)
            | Read::Parts(..) => None,
        }
    }

    fn dropped_clone(&self, source: &ResultSource<'e>) -> Option<ReachedValue<'e>> {
        #[cfg(test)]
        tests::InnermostVisits::count(source.argument());
        let clone = self.lenders.clones.lent_by(source)?;
        self.temporaries.dropped(clone)
    }

    fn dropped_borrow(&self, argument: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        match &argument.kind {
            TypedExprKind::Borrow(_, value) if value.ty.is_reference() => {
                let is_dropped = value.ty != argument.ty && self.reads.end_with(value);
                is_dropped
                    .then(|| self.temporaries.dropped(value))
                    .flatten()
            }
            TypedExprKind::Borrow(_, value) => self.dropped_value(value),
            _ if argument.ty.is_reference() => None,
            _ => self.dropped_value(argument),
        }
    }

    fn dropped_value(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        (self.owners.owned_parameter(value)).or_else(|| self.temporaries.dropped(value))
    }

    fn drop_points_of(&self, read: &Read<'e>) -> Vec<DropPoint<'w, 'p, 'e>> {
        let Some(points) = self.reads.past(read).drop_points() else {
            return Vec::new();
        };
        match read {
            Read::Built((value, _)) => points.at_the_owner(value),
            Read::Chosen(block, _) => points.at_the_end_of(block, self.passed),
            Read::Bound(BoundRead {
                binding: Binding::Pattern(taken),
                local,
                ..
            }) => points.at_the_head_of(*taken, local),
            Read::Bound(BoundRead { bound, .. }) => points.at_the_statement_of(bound),
            _ => Vec::new(),
        }
    }

    fn first_dropped_at(&self, points: &[DropPoint<'w, 'p, 'e>]) -> Option<ReachedValue<'e>> {
        points.iter().find_map(|point| {
            let memory = self.memory.of_the_walk_at(point);
            (point.values().iter()).find_map(|(value, wanted)| {
                let owners = LocalOwners::at_a_drop_point(point, self.lenders);
                ArgumentWalk::new(owners, DropScope::LiftedFrom(value), &memory)
                    .follow(Read::of(value, wanted.clone()))
            })
        })
    }

    fn dropped_early_by(&self, call: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let points = self.reads.drop_points()?;
        if !points.end_before_the_result() {
            return None;
        }
        (self.memory).search_once(call, || {
            let sources = self.lenders.sources.dropped_early(call);
            (!sources.is_empty()).then(|| self.first_within(call, sources))?
        })
    }

    fn first_within(
        &self,
        call: &'e TypedExpr,
        sources: Vec<ResultSource<'e>>,
    ) -> Option<ReachedValue<'e>> {
        let in_the_call = BoundLocals::in_value(call, self.lenders.parts);
        let locals = (&in_the_call, &in_the_call);
        let owners = LocalOwners::of_a_call(self.lenders, locals);
        ArgumentWalk::new(owners, DropScope::Call, &self.memory.of_another_walk())
            .first_temporary(sources)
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

        fn assert_that_depth_adds_no_visit(&self) {
            let [shallow, deep] = self.visits_at_two_depths();
            assert_eq!(shallow, deep);
        }

        fn assert_that_each_level_adds_one_search(&self) {
            let [shallow, deep] = self.visits_at_two_depths();
            assert_eq!(deep - shallow, Self::DEPTH);
        }

        fn visits_at_two_depths(&self) -> [usize; 2] {
            let visits = [Self::DEPTH, 2 * Self::DEPTH].map(|depth| self.visits(depth));
            assert!(visits[0] > 0);
            visits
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
        NestedCalls { level: "(same _)" }.assert_that_depth_adds_no_visit();
    }

    #[test]
    fn a_template_follows_its_argument_once() {
        NestedCalls { level: "(trim _)" }.assert_that_depth_adds_no_visit();
    }

    #[test]
    fn an_if_between_calls_follows_each_choice_once() {
        let level = "(same (if (= 1 1) _ \"k\"))";
        NestedCalls { level }.assert_that_depth_adds_no_visit();
    }

    #[test]
    fn a_template_that_drops_its_argument_early_is_searched_once() {
        let level = "(same (unwrap (get (hash-map 1 _) 1)))";
        NestedCalls { level }.assert_that_each_level_adds_one_search();
    }
}
