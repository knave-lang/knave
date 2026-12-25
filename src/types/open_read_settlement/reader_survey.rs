use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::field_copies::{CopyPlan, CopyingDefinitions};
use crate::types::fields::FieldReader;
use crate::types::pinning::InstantiationReport;
use crate::types::problems::InferredBoundProblems;
use crate::types::reaching_read_set::ReachingReadSet;
use crate::types::reaching_reads::ReachingReads;
use crate::types::reader_shape::ReaderShape;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;
use crate::types::written_refusal::{ReadRefusal, UseRefusal, WrittenRefusal};

pub(super) struct ReaderSurvey<'s> {
    report: &'s InstantiationReport,
    typed: &'s TypedProgram,
    copies: SurveyedCopies<'s>,
}

pub(super) struct SurveyedCopies<'s> {
    pub(super) misfits: FxHashSet<BindingId>,
    pub(super) definitions: &'s CopyingDefinitions,
    pub(super) plan: &'s CopyPlan,
}

pub(super) enum ReaderRead {
    Agreed(Type),
    Pinned(BindingId),
    Unreached,
    Copied,
    Waiting(Diagnostic),
    RefusedWhileOpen(Diagnostic),
    Refused(Diagnostic),
}

impl<'s> ReaderSurvey<'s> {
    pub(super) fn new(
        report: &'s InstantiationReport,
        typed: &'s TypedProgram,
        copies: SurveyedCopies<'s>,
    ) -> Self {
        Self {
            report,
            typed,
            copies,
        }
    }

    pub(super) fn read(&self, reader: &FieldReader, pinned: Option<BindingId>) -> ReaderRead {
        if self.is_copied(reader) {
            return ReaderRead::Copied;
        }
        if self.awaits_a_call(reader) {
            return ReaderRead::Unreached;
        }
        if self.copies.definitions.withholds(reader) {
            return self.withheld_read(reader);
        }
        match pinned {
            Some(owner) => ReaderRead::Pinned(owner),
            None => self.reaching_read(reader),
        }
    }

    fn is_copied(&self, reader: &FieldReader) -> bool {
        self.copies.plan.serves(reader.binding) && !self.copies.misfits.contains(&reader.binding)
    }

    fn awaits_a_call(&self, reader: &FieldReader) -> bool {
        self.copies.definitions.copies(reader) && !self.copies.misfits.contains(&reader.binding)
    }

    fn withheld_read(&self, reader: &FieldReader) -> ReaderRead {
        match self.copies.definitions.disputed().open_read(reader) {
            Some(read) => ReaderRead::RefusedWhileOpen(Self::open_struct(reader, read)),
            None if self
                .copies
                .definitions
                .disputed()
                .holds_differing_read(reader) =>
            {
                ReaderRead::Unreached
            }
            None => self.agreed_read(reader),
        }
    }

    fn agreed_read(&self, reader: &FieldReader) -> ReaderRead {
        let reads = ReachingReads::new(self.report, self.typed).of(reader);
        match reads.as_ref().map(ReachingReadSet::distinct).as_deref() {
            Ok([reached]) => ReaderRead::Agreed(reached.read.read.clone()),
            _ => ReaderRead::Unreached,
        }
    }

    fn reaching_read(&self, reader: &FieldReader) -> ReaderRead {
        let Some(read) = reader.inferred_at.first() else {
            return ReaderRead::Unreached;
        };
        let problems = InferredBoundProblems::new(&reader.field, read);
        let Ok(reads) = ReachingReads::new(self.report, self.typed).of(reader) else {
            return ReaderRead::Waiting(Self::open_struct(reader, read));
        };
        match reads.distinct().as_slice() {
            [] => ReaderRead::Unreached,
            [_] if ReaderShape::new(self.typed).changes_a_field(reader) => {
                let changes = WrittenRefusal::Use(UseRefusal::ChangesField);
                ReaderRead::Refused(problems.unkept(changes, None))
            }
            [reached] => ReaderRead::Agreed(reached.read.read.clone()),
            _ if let Some(open) = self.copies.definitions.disputed().open_read(reader) => {
                ReaderRead::RefusedWhileOpen(Self::open_struct(reader, open))
            }
            _ if reads.reads_function() => {
                let function = WrittenRefusal::Read(ReadRefusal::Function);
                ReaderRead::Refused(problems.unkept(function, None))
            }
            _ => ReaderRead::Refused(problems.differing_reads(&reads.shown(self.typed))),
        }
    }

    fn open_struct(reader: &FieldReader, read: Span) -> Diagnostic {
        let problems = InferredBoundProblems::new(&reader.field, read);
        problems.unkept(WrittenRefusal::Read(ReadRefusal::OpenStruct), None)
    }
}
