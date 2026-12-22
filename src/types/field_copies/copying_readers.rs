use rustc_hash::{FxHashMap, FxHashSet};

use super::copying_definitions::CopyingDefinitions;
use super::literal_reads::LiteralReads;
use super::surveyed_reader::{SurveyedReader, SurveyedReads};
use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::{FieldRead, FieldReader};
use crate::types::graph::DefinitionGraph;
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_reads::ReachingReads;
use crate::types::reaching_structs::ReachingStructs;
use crate::types::typed::TypedProgram;

pub(in crate::types) struct CopyingReaders<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    groups: FxHashMap<BindingId, usize>,
}

impl<'r> CopyingReaders<'r> {
    pub(in crate::types) fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        graph: &DefinitionGraph,
    ) -> Self {
        Self {
            report,
            program,
            groups: graph.component_indexes(),
        }
    }

    pub(in crate::types) fn of(
        &self,
        readers: &[FieldReader],
        is_pinned: impl Fn(&FieldReader) -> bool,
    ) -> CopyingDefinitions {
        let surveyed: Vec<SurveyedReader> = (readers.iter())
            .map(|reader| SurveyedReader {
                reader,
                reads: self.pooled_reads(reader, readers),
                pinned: is_pinned(reader),
            })
            .collect();
        let blocked = Self::blocked(&surveyed);
        let literal = self.reading_literals(&surveyed);
        let starts = Self::differing(&surveyed).chain(Self::disagreeing(&surveyed));
        let spreads = starts.map(|start| self.spread(start.reader, readers));
        let copying = spreads
            .filter(|spread| spread.is_disjoint(&blocked) && spread.is_disjoint(&literal))
            .flatten()
            .collect();
        CopyingDefinitions { copying, blocked }
    }

    fn pooled_reads(&self, reader: &FieldReader, readers: &[FieldReader]) -> SurveyedReads {
        if Self::reads_from_a_read(reader, readers) {
            return SurveyedReads::ReadFromOwner;
        }
        let reads = ReachingReads::new(self.report, self.program);
        let mut pooled: Vec<FieldRead> = Vec::new();
        for member in readers
            .iter()
            .filter(|other| self.pools_with(reader, other))
        {
            let Ok(found) = reads.of(member) else {
                return self.open_reads(member, readers);
            };
            for read in found.into_reads().into_iter().map(|reached| reached.read) {
                if !pooled.contains(&read) {
                    pooled.push(read);
                }
            }
        }
        SurveyedReads::Known(pooled)
    }

    fn open_reads(&self, reader: &FieldReader, readers: &[FieldReader]) -> SurveyedReads {
        if (readers.iter()).any(|outer| self.passes_read(outer, reader)) {
            SurveyedReads::ReadFromOwner
        } else {
            SurveyedReads::OpenStruct
        }
    }

    fn passes_read(&self, outer: &FieldReader, reader: &FieldReader) -> bool {
        let passed =
            ReachingStructs::new(self.report).generic_callers(reader.binding, reader.owner);
        (passed.into_iter()).any(|generic| outer.read.mentions(generic))
    }

    fn reads_from_a_read(reader: &FieldReader, readers: &[FieldReader]) -> bool {
        (readers.iter()).any(|outer| {
            outer.binding == reader.binding
                && outer.owner != reader.owner
                && outer.read.mentions(reader.owner)
        })
    }

    fn pools_with(&self, reader: &FieldReader, other: &FieldReader) -> bool {
        self.is_grouped_with(reader, other)
            && other.owner == reader.owner
            && other.trait_binding == reader.trait_binding
    }

    fn is_grouped_with(&self, reader: &FieldReader, other: &FieldReader) -> bool {
        let group = self.groups.get(&reader.binding);
        reader.binding == other.binding
            || (group.is_some() && group == self.groups.get(&other.binding))
    }

    fn blocked(surveyed: &[SurveyedReader]) -> FxHashSet<BindingId> {
        let open = || surveyed.iter().filter(|found| found.is_open());
        let open_reads: FxHashSet<Span> = open()
            .flat_map(|found| found.reader.inferred_at.spans())
            .collect();
        let shares_an_open_read = |found: &&SurveyedReader| {
            let mut reads = found.reader.inferred_at.spans();
            reads.any(|read| open_reads.contains(&read))
        };
        open()
            .chain(surveyed.iter().filter(shares_an_open_read))
            .map(|found| found.reader.binding)
            .collect()
    }

    fn reading_literals(&self, surveyed: &[SurveyedReader]) -> FxHashSet<BindingId> {
        let literals = LiteralReads::new(self.program);
        (surveyed.iter())
            .filter(|found| found.differs() && literals.differ(found))
            .map(|found| found.reader.binding)
            .collect()
    }

    fn differing<'s>(
        surveyed: &'s [SurveyedReader<'s>],
    ) -> impl Iterator<Item = &'s SurveyedReader<'s>> {
        surveyed.iter().filter(|found| found.differs())
    }

    fn disagreeing<'s>(
        surveyed: &'s [SurveyedReader<'s>],
    ) -> impl Iterator<Item = &'s SurveyedReader<'s>> {
        surveyed.iter().filter(|found| {
            found.may_choose()
                && (found.agreed()).is_some_and(|read| Self::is_disputed(found, read, surveyed))
        })
    }

    fn is_disputed(found: &SurveyedReader, read: &FieldRead, surveyed: &[SurveyedReader]) -> bool {
        let same_field = || {
            (surveyed.iter())
                .filter(|other| other.reader.trait_binding == found.reader.trait_binding)
                .filter_map(|other| Some((other, other.agreed()?)))
        };
        let written = same_field().find(|(other, _)| other.is_written());
        match written {
            Some((_, kept)) => kept != read,
            None => same_field().any(|(_, other)| other != read),
        }
    }

    fn spread(&self, start: &FieldReader, readers: &[FieldReader]) -> FxHashSet<BindingId> {
        let mut spread = FxHashSet::default();
        let mut pending = vec![start.binding];
        while let Some(copying) = pending.pop() {
            if spread.insert(copying) {
                let owned = readers.iter().filter(|reader| reader.binding == copying);
                for reader in owned {
                    pending.extend(self.callers_passing(reader, readers));
                    let group = readers
                        .iter()
                        .filter(|other| self.pools_with(reader, other));
                    pending.extend(group.map(|member| member.binding));
                    let receivers = readers
                        .iter()
                        .filter(|other| self.passes_read(reader, other));
                    pending.extend(receivers.map(|receiver| receiver.binding));
                }
            }
        }
        spread
    }

    fn callers_passing(&self, reader: &FieldReader, readers: &[FieldReader]) -> Vec<BindingId> {
        let callers =
            ReachingStructs::new(self.report).passing_callers(reader.binding, reader.owner);
        (readers.iter())
            .filter(|caller| callers.contains(&(caller.binding, caller.owner)))
            .map(|caller| caller.binding)
            .collect()
    }
}
