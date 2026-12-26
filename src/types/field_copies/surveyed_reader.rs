use crate::types::fields::{FieldRead, FieldReader};
use crate::types::reader_shape::ReaderShape;

pub(super) struct SurveyedReader<'r> {
    reader: &'r FieldReader,
    reads: &'r SurveyedReads,
    pinned: bool,
}

pub(super) enum SurveyedReads {
    Known(Vec<FieldRead>),
    OpenStruct,
    NoStruct,
    ReadFromOwner,
}

impl<'r> SurveyedReader<'r> {
    pub(super) fn new(reader: &'r FieldReader, reads: &'r SurveyedReads) -> Self {
        Self {
            reader,
            reads,
            pinned: false,
        }
    }

    pub(super) fn with_pinned_owner(self) -> Self {
        Self {
            pinned: true,
            ..self
        }
    }

    pub(super) fn reader(&self) -> &'r FieldReader {
        self.reader
    }

    pub(super) fn is_open(&self) -> bool {
        matches!(self.reads, SurveyedReads::OpenStruct)
    }

    pub(super) fn differs(&self) -> bool {
        self.may_choose() && matches!(self.reads, SurveyedReads::Known(reads) if reads.len() > 1)
    }

    pub(super) fn disagrees_with(&self, surveyed: &[SurveyedReader]) -> bool {
        self.may_choose() && (self.agreed()).is_some_and(|read| self.is_disputed(read, surveyed))
    }

    fn is_disputed(&self, read: &FieldRead, surveyed: &[SurveyedReader]) -> bool {
        let same_field = || {
            (surveyed.iter())
                .filter(|other| other.reader.trait_binding == self.reader.trait_binding)
                .filter_map(|other| Some((other, other.agreed()?)))
        };
        let written = same_field().find(|(other, _)| other.is_written());
        match written {
            Some((_, kept)) => kept != read,
            None => same_field().any(|(_, other)| other != read),
        }
    }

    fn agreed(&self) -> Option<&FieldRead> {
        match self.reads {
            SurveyedReads::Known(reads) if !self.pinned => match reads.as_slice() {
                [agreed] => Some(agreed),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn cannot_share_its_change(
        &self,
        surveyed: &[SurveyedReader],
        shapes: &ReaderShape,
    ) -> bool {
        let settles_in_the_function = |other: &SurveyedReader| {
            other.reader.binding == self.reader.binding && other.is_settling()
        };
        self.may_choose()
            && !surveyed.iter().any(settles_in_the_function)
            && shapes.change_refusal(self.reader).is_some()
    }

    fn is_settling(&self) -> bool {
        self.agreed().is_some() && self.reader.inferred_at.unsettled_spans().next().is_some()
    }

    fn may_choose(&self) -> bool {
        !self.pinned && !self.is_written()
    }

    fn is_written(&self) -> bool {
        !self.reader.inferred_at.is_inferred()
    }
}
