use rustc_hash::FxHashMap;

use super::field_changes::FieldChanges;
use super::field_reader::FieldReader;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::pinning::InstantiationReport;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::reaching_structs::ReachingStructs;
use crate::types::ty::GenericId;
use crate::types::typed::TypedProgram;

#[derive(Default)]
pub(in crate::types) struct ChangingReaders {
    changes: FxHashMap<(GenericId, BindingId), Span>,
}

impl ChangingReaders {
    pub(in crate::types) fn of(
        report: &InstantiationReport,
        program: &TypedProgram,
        readers: &[FieldReader],
    ) -> Self {
        let mut changing = Self::default();
        for reader in readers {
            if let Some(change) = Self::own_change(program, reader) {
                changing.record(report, reader, change);
            }
        }
        changing
    }

    pub(in crate::types) fn any_among(program: &TypedProgram, readers: &[FieldReader]) -> bool {
        (readers.iter()).any(|reader| Self::own_change(program, reader).is_some())
    }

    fn own_change(program: &TypedProgram, reader: &FieldReader) -> Option<Span> {
        let definition = ProgramDefinitions::new(program).find(reader.binding)?;
        let places =
            FieldChanges::new(reader, &program.ownership.parameter_modes).places(&definition.value);
        places.first().map(|place| place.span)
    }

    fn record(&mut self, report: &InstantiationReport, reader: &FieldReader, change: Span) {
        let callers = ReachingStructs::new(report).passing_callers(reader.binding, reader.owner);
        let owners = callers.into_iter().map(|(_, owner)| owner);
        for owner in owners.chain([reader.owner]) {
            (self.changes)
                .entry((owner, reader.trait_binding))
                .or_insert(change);
        }
    }

    pub(in crate::types) fn contain(&self, reader: &FieldReader) -> bool {
        self.change_by(reader).is_some()
    }

    pub(in crate::types) fn change_by(&self, reader: &FieldReader) -> Option<Span> {
        (self.changes.get(&(reader.owner, reader.trait_binding))).copied()
    }
}
