use super::judged_reads::JudgedReads;
use super::possibly_private_read::PossiblyPrivateRead;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub(in crate::types) struct PossiblyPrivateReads {
    judged: JudgedReads,
    member: Option<BindingId>,
    found: Vec<PossiblyPrivateRead>,
}

impl PossiblyPrivateReads {
    pub(in crate::types) fn new(judged: JudgedReads) -> Self {
        Self {
            judged,
            ..Self::default()
        }
    }

    pub(in crate::types) fn enter_member(&mut self, member: BindingId) {
        self.member = Some(member);
    }

    pub(in crate::types) fn is_judged(&self, read: Span) -> bool {
        self.judged.contain((self.member, read))
    }

    pub(in crate::types) fn record(
        &mut self,
        reads: impl IntoIterator<Item = PossiblyPrivateRead>,
    ) {
        for read in reads {
            if !self.is_judged(read.label().span) {
                self.found.push(read.written_in(self.member));
            }
        }
    }

    pub(in crate::types) fn take(&mut self) -> Vec<PossiblyPrivateRead> {
        std::mem::take(&mut self.found)
    }
}
