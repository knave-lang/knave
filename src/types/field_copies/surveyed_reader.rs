use crate::types::fields::{FieldRead, FieldReader};

pub(super) struct SurveyedReader<'r> {
    pub(super) reader: &'r FieldReader,
    pub(super) reads: SurveyedReads,
    pub(super) pinned: bool,
}

pub(super) enum SurveyedReads {
    Known(Vec<FieldRead>),
    OpenStruct,
    ReadFromOwner,
}

impl SurveyedReader<'_> {
    pub(super) fn differs(&self) -> bool {
        self.may_choose() && matches!(&self.reads, SurveyedReads::Known(reads) if reads.len() > 1)
    }

    pub(super) fn known_reads(&self) -> &[FieldRead] {
        match &self.reads {
            SurveyedReads::Known(reads) => reads,
            SurveyedReads::OpenStruct | SurveyedReads::ReadFromOwner => &[],
        }
    }

    pub(super) fn agreed(&self) -> Option<&FieldRead> {
        match &self.reads {
            SurveyedReads::Known(reads) if !self.pinned => match reads.as_slice() {
                [agreed] => Some(agreed),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn is_open(&self) -> bool {
        matches!(self.reads, SurveyedReads::OpenStruct)
    }

    pub(super) fn is_written(&self) -> bool {
        !self.reader.inferred_at.is_inferred()
    }

    pub(super) fn may_choose(&self) -> bool {
        !self.pinned && !self.is_written()
    }
}
