use crate::types::fields::{FieldRead, FieldReader};

pub(in crate::types::field_copies) struct SurveyedReader<'r> {
    reader: &'r FieldReader,
    reads: &'r SurveyedReads,
    pinned: bool,
}

pub(in crate::types::field_copies) enum SurveyedReads {
    Known(Vec<FieldRead>),
    OpenArgument,
    AlreadyCopied,
    OpenStruct,
    NoStruct,
    ReadFromOwner,
}

impl<'r> SurveyedReader<'r> {
    pub(in crate::types::field_copies) fn new(
        reader: &'r FieldReader,
        reads: &'r SurveyedReads,
    ) -> Self {
        Self {
            reader,
            reads,
            pinned: false,
        }
    }

    pub(in crate::types::field_copies) fn with_pinned_owner(self) -> Self {
        Self {
            pinned: true,
            ..self
        }
    }

    pub(in crate::types::field_copies) fn reader(&self) -> &'r FieldReader {
        self.reader
    }

    pub(in crate::types::field_copies) fn is_open(&self) -> bool {
        match self.reads {
            SurveyedReads::OpenArgument | SurveyedReads::AlreadyCopied => self.is_written(),
            reads => reads.hold_open_struct(),
        }
    }

    pub(in crate::types::field_copies) fn needs_a_copy_per_struct(&self) -> bool {
        self.may_choose() && self.reads.need_a_copy_per_struct()
    }

    pub(in crate::types::field_copies) fn disagrees_with(
        &self,
        surveyed: &[SurveyedReader],
    ) -> bool {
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

    fn may_choose(&self) -> bool {
        !self.pinned && !self.is_written()
    }

    fn is_written(&self) -> bool {
        !self.reader.inferred_at.is_inferred()
    }
}

impl SurveyedReads {
    pub(in crate::types::field_copies) fn need_a_copy_per_struct(&self) -> bool {
        match self {
            Self::Known(reads) => reads.len() > 1,
            Self::OpenArgument | Self::AlreadyCopied => true,
            _ => false,
        }
    }

    pub(in crate::types::field_copies) fn hold_open_struct(&self) -> bool {
        matches!(self, Self::OpenStruct)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{SurveyedReader, SurveyedReads};
    use crate::core::BindingId;
    use crate::types::bounds::InferredAt;
    use crate::types::fields::FieldReader;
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
