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
