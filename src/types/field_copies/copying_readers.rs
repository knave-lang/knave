use rustc_hash::{FxHashMap, FxHashSet};

use super::copying_definitions::CopyingDefinitions;
use super::disputed_reads::DisputedReads;
use super::pooled_reads::PooledReads;
use super::read_generics::ReadGenerics;
use super::reader_pool::ReaderPool;
use super::reader_spread::ReaderSpread;
use super::surveyed_reader::{SurveyedReader, SurveyedReads};
use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::FieldReader;
use crate::types::graph::DefinitionGraph;
use crate::types::pinning::InstantiationReport;
use crate::types::reader_shape::ReaderShape;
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
        let read_owners = ReadGenerics::read_from_another_owner(readers);
        let reads_of = |reader: &FieldReader| {
            if read_owners.contain(reader.owner) {
                &SurveyedReads::ReadFromOwner
            } else {
                &pools[&ReaderPool::of(reader, &self.groups)]
            }
        };
        let surveyed: Vec<SurveyedReader> = (readers.iter())
            .map(|reader| {
                let found = SurveyedReader::new(reader, reads_of(reader));
                if is_pinned(reader) {
                    found.with_pinned_owner()
                } else {
                    found
                }
            })
            .collect();
        let open_reads = Self::spans(surveyed.iter().filter(|found| found.is_open()));
        let blocked = Self::blocked(&surveyed, &open_reads);
        let shapes = ReaderShape::new(self.program);
        let differing: Vec<&SurveyedReader> = (surveyed.iter())
            .filter(|found| {
                found.needs_a_copy_per_struct()
                    || found.disagrees_with(&surveyed)
                    || found.cannot_share_its_change(&surveyed, &shapes)
            })
            .collect();
        let starts = (differing.iter())
            .map(|start| start.reader().binding)
            .collect();
        let spread = ReaderSpread::of(self.report, readers, &self.groups);
        let copying = spread.copying(&starts, &blocked);
        let withheld = &spread.copying_unless_blocked(&starts) - &copying;
        let disputed = DisputedReads::new(open_reads, Self::spans(differing.into_iter()));
        CopyingDefinitions::new(copying, withheld, disputed)
    }

    fn spans<'s>(found: impl Iterator<Item = &'s SurveyedReader<'s>>) -> FxHashSet<Span> {
        found
            .flat_map(|found| found.reader().inferred_at.spans())
            .collect()
    }

    fn blocked(surveyed: &[SurveyedReader], open_reads: &FxHashSet<Span>) -> FxHashSet<BindingId> {
        let shares_an_open_read = |found: &&SurveyedReader| {
            let mut reads = found.reader().inferred_at.spans();
            found.is_open() || reads.any(|read| open_reads.contains(&read))
        };
        (surveyed.iter().filter(shares_an_open_read))
            .map(|found| found.reader().binding)
            .collect()
    }
}
