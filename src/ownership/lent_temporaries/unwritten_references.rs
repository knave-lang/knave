use super::followed_read::FollowedRead;
use super::memory::Memory;
use super::passed::Passed;
use super::question::Question;
use super::read::Read;
use super::reads::Reads;
use super::stored_views::StoredViews;
use super::text_references::TextReferences;
use crate::ownership::result_source::ResultSource;
use crate::types::TypedExpr;

pub(super) struct UnwrittenReferences<'w, 'b, 'p, 'e, M> {
    reads: Reads<'w, 'b, 'p, 'e>,
    memory: &'w M,
}

impl<'w, 'b, 'p, 'e, M: Memory> UnwrittenReferences<'w, 'b, 'p, 'e, M> {
    pub(super) fn new(reads: Reads<'w, 'b, 'p, 'e>, memory: &'w M) -> Self {
        Self { reads, memory }
    }

    pub(super) fn count_from(&self, source: ResultSource<'e>) -> usize {
        usize::from(self.first_from(Read::Source(source)).is_some())
    }

    fn first_from(&self, read: Read<'e>) -> Option<&'e TypedExpr> {
        match self.question_of(&read) {
            Some(question) => (self.memory).answer_once(question, || self.first_at_or_past(read)),
            None => self.first_at_or_past(read),
        }
    }

    fn question_of(&self, read: &Read<'e>) -> Option<Question> {
        Some(Question {
            read: FollowedRead::of(read)?,
            asked_in_a_call: (self.reads.drop_points())
                .map(|points| points.asked_with(Passed::AS_IT_IS)),
            views: StoredViews::Lent,
            text: TextReferences::Lent,
        })
    }

    fn first_at_or_past(&self, read: Read<'e>) -> Option<&'e TypedExpr> {
        self.unwritten_at(&read).or_else(|| {
            let past = Self::new(self.reads.past(&read), self.memory);
            (self.reads.after(read).into_iter()).find_map(|next| past.first_from(next))
        })
    }

    fn unwritten_at(&self, read: &Read<'e>) -> Option<&'e TypedExpr> {
        let Read::Behind((reference, wanted)) = read else {
            return None;
        };
        let is_unwritten = wanted.take_the_reference()
            && (self.reads.lenders().holders).is_typed_with_an_unwritten_reference(reference);
        is_unwritten.then_some(*reference)
    }
}
