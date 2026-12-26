use crate::types::fields::{FieldRead, FieldReader};
use crate::types::inferred_read::ReadStage;
use crate::types::reader_shape::ReaderShape;

pub(super) struct SurveyedReader<'r> {
    reader: &'r FieldReader,
    reads: &'r SurveyedReads,
    pinned: bool,
}

pub(super) enum SurveyedReads {
    Known(Vec<FieldRead>),
    OpenArgument,
    AlreadyCopied,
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
        match self.reads {
            SurveyedReads::OpenArgument | SurveyedReads::AlreadyCopied => self.is_written(),
            reads => reads.hold_open_struct(),
        }
    }

    pub(super) fn needs_a_copy_per_struct(&self) -> bool {
        self.may_choose() && self.reads.need_a_copy_per_struct()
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
        let mut reads = self.reader.inferred_at.reads();
        self.agreed().is_some() && reads.any(|read| read.stage() != ReadStage::Settled)
    }

    fn may_choose(&self) -> bool {
        !self.pinned && !self.is_written()
    }

    fn is_written(&self) -> bool {
        !self.reader.inferred_at.is_inferred()
    }
}

impl SurveyedReads {
    pub(super) fn need_a_copy_per_struct(&self) -> bool {
        match self {
            Self::Known(reads) => reads.len() > 1,
            Self::OpenArgument | Self::AlreadyCopied => true,
            _ => false,
        }
    }

    pub(super) fn hold_open_struct(&self) -> bool {
        matches!(self, Self::OpenStruct)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{SurveyedReader, SurveyedReads};
    use crate::core::BindingId;
    use crate::types::fields::FieldReader;
    use crate::types::inferred_at::InferredAt;
    use crate::types::ty::{GenericId, Type};

    #[test]
    fn a_written_reader_that_the_plan_already_copies_is_open() {
        let written = FieldReader {
            binding: BindingId::from_index(0),
            owner: GenericId::new(0),
            read: Type::unit(),
            field: Rc::from("size"),
            trait_binding: BindingId::from_index(1),
            inferred_at: InferredAt::default(),
        };
        assert!(SurveyedReader::new(&written, &SurveyedReads::AlreadyCopied).is_open());
    }
}
