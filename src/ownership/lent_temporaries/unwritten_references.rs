use super::lenders::Lenders;
use super::read::Read;
use super::reads::Reads;
use crate::ownership::result_source::ResultSource;

pub(super) struct UnwrittenReferences<'w, 'b, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    reads: Reads<'w, 'b, 'p, 'e>,
}

impl<'w, 'b, 'p, 'e> UnwrittenReferences<'w, 'b, 'p, 'e> {
    pub(super) fn new(lenders: &'w Lenders<'p>, reads: Reads<'w, 'b, 'p, 'e>) -> Self {
        Self { lenders, reads }
    }

    pub(super) fn count_from(&self, source: ResultSource<'e>) -> usize {
        usize::from(self.lead_from(source))
    }

    fn lead_from(&self, source: ResultSource<'e>) -> bool {
        let mut pending = vec![(self.reads, Read::Source(source))];
        while let Some((reads, read)) = pending.pop() {
            if self.include(&read) {
                return true;
            }
            let past = reads.past(&read);
            pending.extend((reads.after(read).into_iter()).map(|next| (past, next)));
        }
        false
    }

    fn include(&self, read: &Read) -> bool {
        matches!(read, Read::Behind((reference, wanted))
            if wanted.take_the_reference()
                && self.lenders.holders.is_typed_with_an_unwritten_reference(reference))
    }
}
