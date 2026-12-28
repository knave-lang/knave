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
        (self.member).is_some_and(|member| self.judged.contain((member, read)))
    }

    pub(in crate::types) fn record(
        &mut self,
        reads: impl IntoIterator<Item = PossiblyPrivateRead>,
    ) {
        let member = self.member;
        let written_in_member = reads.into_iter().map(|read| read.written_in(member));
        self.found.extend(written_in_member);
    }

    pub(in crate::types) fn take(&mut self) -> Vec<PossiblyPrivateRead> {
        std::mem::take(&mut self.found)
    }
}
