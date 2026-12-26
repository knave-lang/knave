use rustc_hash::FxHashMap;

use super::read_generics::ReadGenerics;
use super::reader_pool::ReaderPool;
use super::surveyed_reader::SurveyedReads;
use crate::core::BindingId;
use crate::types::fields::{FieldRead, FieldReader};
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_read::ReachingRead;
use crate::types::reaching_reads::ReachingReads;
use crate::types::reaching_structs::{ReachedStruct, ReachingStructs};
use crate::types::typed::TypedProgram;

type Pools<'f> = FxHashMap<ReaderPool, Vec<&'f FieldReader>>;

pub(super) struct PooledReads<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    unsettled_reads: ReadGenerics,
}

impl<'r> PooledReads<'r> {
    pub(super) fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        readers: &[FieldReader],
    ) -> Self {
        Self {
            report,
            program,
            unsettled_reads: ReadGenerics::of(readers),
        }
    }

    pub(super) fn by_pool(
        mut self,
        readers: &[FieldReader],
        groups: &FxHashMap<BindingId, usize>,
    ) -> FxHashMap<ReaderPool, SurveyedReads> {
        let mut pools: Pools = FxHashMap::default();
        for reader in readers {
            let pool = ReaderPool::of(reader, groups);
            pools.entry(pool).or_default().push(reader);
        }
        loop {
            let surveyed = self.surveyed(&pools);
            if !self.settle_copied_reads(&pools, &surveyed) {
                return surveyed;
            }
        }
    }

    fn surveyed(&self, pools: &Pools) -> FxHashMap<ReaderPool, SurveyedReads> {
        (pools.iter())
            .map(|(pool, members)| (*pool, self.of(members)))
            .collect()
    }

    fn settle_copied_reads(
        &mut self,
        pools: &Pools,
        surveyed: &FxHashMap<ReaderPool, SurveyedReads>,
    ) -> bool {
        if !surveyed.values().any(SurveyedReads::hold_open_struct) {
            return false;
        }
        let copied = (pools.iter()).filter(|(pool, _)| surveyed[*pool].need_a_copy_per_struct());
        let members: Vec<&FieldReader> = copied.flat_map(|(_, members)| members).copied().collect();
        self.unsettled_reads.remove_reads_of(&members)
    }

    fn of(&self, members: &[&FieldReader]) -> SurveyedReads {
        let mut pooled = Vec::new();
        let mut copied = None;
        for member in members {
            match self.reads_of(member) {
                SurveyedReads::Known(reads) => Self::pool(&mut pooled, reads),
                reads @ (SurveyedReads::OpenArgument | SurveyedReads::AlreadyCopied) => {
                    copied = Some(reads);
                }
                unsettled => return unsettled,
            }
        }
        copied.unwrap_or(SurveyedReads::Known(pooled))
    }

    fn pool(pooled: &mut Vec<FieldRead>, reads: Vec<FieldRead>) {
        for read in reads {
            if !pooled.contains(&read) {
                pooled.push(read);
            }
        }
    }

    fn reads_of(&self, reader: &FieldReader) -> SurveyedReads {
        match self.reads().of(reader) {
            Ok(found) if found.differ() => Self::known(found.into_reads()),
            Ok(found) => self.agreed_reads(reader, found.into_reads()),
            Err(_) => self.open_reads(reader),
        }
    }

    fn agreed_reads(&self, reader: &FieldReader, found: Vec<ReachingRead>) -> SurveyedReads {
        if self.is_copied(reader) {
            SurveyedReads::AlreadyCopied
        } else if self.differ_as_passed(reader) {
            SurveyedReads::OpenArgument
        } else {
            Self::known(found)
        }
    }

    fn known(found: Vec<ReachingRead>) -> SurveyedReads {
        SurveyedReads::Known(found.into_iter().map(|reached| reached.read).collect())
    }

    fn is_copied(&self, reader: &FieldReader) -> bool {
        let copies = &self.program.ownership.field_copies;
        copies.is_copied(reader.binding)
    }

    fn differ_as_passed(&self, reader: &FieldReader) -> bool {
        let passed = self.reads().when_passed(reader);
        passed.differ()
    }

    fn open_reads(&self, reader: &FieldReader) -> SurveyedReads {
        match ReachingStructs::new(self.report).of(reader.binding, reader.owner) {
            Some(reached) if self.settle_arguments(&reached) => SurveyedReads::OpenArgument,
            Some(_) => SurveyedReads::OpenStruct,
            None => SurveyedReads::NoStruct,
        }
    }

    fn reads(&self) -> ReachingReads<'_> {
        ReachingReads::new(self.report, self.program)
    }

    fn settle_arguments(&self, reached: &[ReachedStruct]) -> bool {
        let mut arguments = reached.iter().flat_map(|(_, arguments)| arguments);
        !arguments.any(|argument| self.unsettled_reads.leave_open(argument))
    }
}
