use rustc_hash::{FxHashMap, FxHashSet};

use super::reader_pool::ReaderPool;
use super::surveyed_reader::SurveyedReads;
use crate::core::BindingId;
use crate::types::fields::{FieldRead, FieldReader};
use crate::types::generalization::MentionedGenerics;
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_reads::ReachingReads;
use crate::types::reaching_structs::ReachingStructs;
use crate::types::ty::GenericId;
use crate::types::typed::TypedProgram;

pub(super) struct PooledReads<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    read_generics: FxHashSet<GenericId>,
}

impl<'r> PooledReads<'r> {
    pub(super) fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        readers: &[FieldReader],
    ) -> Self {
        let read_generics = (readers.iter())
            .flat_map(|reader| MentionedGenerics::of(&reader.read).into_ids())
            .collect();
        Self {
            report,
            program,
            read_generics,
        }
    }

    pub(super) fn by_pool(
        &self,
        readers: &[FieldReader],
        groups: &FxHashMap<BindingId, usize>,
    ) -> FxHashMap<ReaderPool, SurveyedReads> {
        let mut pools: FxHashMap<ReaderPool, Vec<&FieldReader>> = FxHashMap::default();
        for reader in readers {
            let pool = ReaderPool::of(reader, groups);
            pools.entry(pool).or_default().push(reader);
        }
        (pools.into_iter())
            .map(|(pool, members)| (pool, self.of(&members)))
            .collect()
    }

    fn of(&self, members: &[&FieldReader]) -> SurveyedReads {
        let reads = ReachingReads::new(self.report, self.program);
        let mut pooled: Vec<FieldRead> = Vec::new();
        for member in members {
            let Ok(found) = reads.of(member) else {
                return self.open_reads(member);
            };
            for read in found.into_reads().into_iter().map(|reached| reached.read) {
                if !pooled.contains(&read) {
                    pooled.push(read);
                }
            }
        }
        SurveyedReads::Known(pooled)
    }

    fn open_reads(&self, reader: &FieldReader) -> SurveyedReads {
        if self.receives_a_read(reader) {
            SurveyedReads::ReadFromOwner
        } else if ReachingStructs::new(self.report)
            .include_open_argument(reader.binding, reader.owner)
        {
            SurveyedReads::OpenStruct
        } else {
            SurveyedReads::NoStruct
        }
    }

    fn receives_a_read(&self, reader: &FieldReader) -> bool {
        let callers =
            ReachingStructs::new(self.report).generic_callers(reader.binding, reader.owner);
        (callers.iter()).any(|caller| self.read_generics.contains(caller))
    }
}
