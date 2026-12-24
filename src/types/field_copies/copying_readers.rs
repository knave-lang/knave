use rustc_hash::{FxHashMap, FxHashSet};

use super::copying_definitions::CopyingDefinitions;
use super::pooled_reads::PooledReads;
use super::reader_pool::ReaderPool;
use super::reader_spread::ReaderSpread;
use super::surveyed_reader::{SurveyedReader, SurveyedReads};
use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::{FieldRead, FieldReader};
use crate::types::generalization::MentionedGenerics;
use crate::types::graph::DefinitionGraph;
use crate::types::pinning::InstantiationReport;
use crate::types::ty::GenericId;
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
        let pools =
            PooledReads::new(self.report, self.program, readers).by_pool(readers, &self.groups);
        let read_owners = Self::read_owners(readers);
        let reads_of = |reader: &FieldReader| {
            if read_owners.contains(&(reader.binding, reader.owner)) {
                &SurveyedReads::ReadFromOwner
            } else {
                &pools[&ReaderPool::of(reader, &self.groups)]
            }
        };
        let surveyed: Vec<SurveyedReader> = (readers.iter())
            .map(|reader| SurveyedReader {
                reader,
                reads: reads_of(reader),
                pinned: is_pinned(reader),
            })
            .collect();
        let open_reads = Self::spans(surveyed.iter().filter(|found| found.is_open()));
        let blocked = Self::blocked(&surveyed, &open_reads);
        let differing: Vec<&SurveyedReader> = Self::differing(&surveyed)
            .chain(Self::disagreeing(&surveyed))
            .collect();
        let starts = (differing.iter())
            .map(|start| start.reader.binding)
            .collect();
        let spread = ReaderSpread::of(self.report, readers, &self.groups);
        let copying = spread.copying(&starts, &blocked);
        let withheld = &spread.copying_unless_blocked(&starts) - &copying;
        CopyingDefinitions {
            copying,
            withheld,
            open_reads,
            differing_reads: Self::spans(differing.into_iter()),
        }
    }

    fn read_owners(readers: &[FieldReader]) -> FxHashSet<(BindingId, GenericId)> {
        let read = readers.iter().flat_map(|reader| {
            let generics = MentionedGenerics::of(&reader.read).into_ids().into_iter();
            generics
                .filter(|generic| *generic != reader.owner)
                .map(|generic| (reader.binding, generic))
        });
        read.collect()
    }

    fn spans<'s>(found: impl Iterator<Item = &'s SurveyedReader<'s>>) -> FxHashSet<Span> {
        found
            .flat_map(|found| found.reader.inferred_at.spans())
            .collect()
    }

    fn blocked(surveyed: &[SurveyedReader], open_reads: &FxHashSet<Span>) -> FxHashSet<BindingId> {
        let shares_an_open_read = |found: &&SurveyedReader| {
            let mut reads = found.reader.inferred_at.spans();
            found.is_open() || reads.any(|read| open_reads.contains(&read))
        };
        (surveyed.iter().filter(shares_an_open_read))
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
}
