use rustc_hash::FxHashMap;

use super::read_generics::ReadGenerics;
use super::reader_pool::ReaderPool;
use super::surveyed_reader::SurveyedReads;
use crate::core::BindingId;
use crate::types::fields::{FieldRead, FieldReader};
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_reads::ReachingReads;
use crate::types::reaching_structs::{ReachedStruct, ReachingStructs};
use crate::types::typed::TypedProgram;

type Pools<'f> = FxHashMap<ReaderPool, Vec<&'f FieldReader>>;

pub(super) struct PooledReads<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    read_generics: ReadGenerics,
    unsettled_reads: ReadGenerics,
}

impl<'r> PooledReads<'r> {
    pub(super) fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        readers: &[FieldReader],
    ) -> Self {
        let read_generics = ReadGenerics::of(readers);
        Self {
            report,
            program,
            unsettled_reads: read_generics.clone(),
            read_generics,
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
            if !self.settle_unlike_reads(&pools, &surveyed) {
                return surveyed;
            }
        }
    }

    fn surveyed(&self, pools: &Pools) -> FxHashMap<ReaderPool, SurveyedReads> {
        (pools.iter())
            .map(|(pool, members)| (*pool, self.of(members)))
            .collect()
    }

    fn settle_unlike_reads(
        &mut self,
        pools: &Pools,
        surveyed: &FxHashMap<ReaderPool, SurveyedReads>,
    ) -> bool {
        if !surveyed.values().any(SurveyedReads::hold_open_struct) {
            return false;
        }
        let unlike = (pools.iter()).filter(|(pool, _)| surveyed[*pool].are_unlike());
        let members: Vec<&FieldReader> = unlike.flat_map(|(_, members)| members).copied().collect();
        self.unsettled_reads.remove_reads_of(&members)
    }

    fn of(&self, members: &[&FieldReader]) -> SurveyedReads {
        let mut pooled = Vec::new();
        let mut holds_open_argument = false;
        for member in members {
            match self.reads_of(member) {
                SurveyedReads::Known(reads) => Self::pool(&mut pooled, reads),
                SurveyedReads::OpenArgument => holds_open_argument = true,
                unsettled => return unsettled,
            }
        }
        if holds_open_argument {
            SurveyedReads::OpenArgument
        } else {
            SurveyedReads::Known(pooled)
        }
    }

    fn pool(pooled: &mut Vec<FieldRead>, reads: Vec<FieldRead>) {
        for read in reads {
            if !pooled.contains(&read) {
                pooled.push(read);
            }
        }
    }

    fn reads_of(&self, reader: &FieldReader) -> SurveyedReads {
        match ReachingReads::new(self.report, self.program).of(reader) {
            Ok(found) => {
                let reached = found.into_reads().into_iter();
                SurveyedReads::Known(reached.map(|reached| reached.read).collect())
            }
            Err(_) if self.receives_a_read(reader) => SurveyedReads::ReadFromOwner,
            Err(_) => self.open_reads(reader),
        }
    }

    fn open_reads(&self, reader: &FieldReader) -> SurveyedReads {
        let structs = || ReachingStructs::new(self.report);
        match structs().of(reader.binding, reader.owner) {
            Some(reached) if self.settle_arguments(&reached) => SurveyedReads::OpenArgument,
            None if !structs().include_open_argument(reader.binding, reader.owner) => {
                SurveyedReads::NoStruct
            }
            _ => SurveyedReads::OpenStruct,
        }
    }

    fn settle_arguments(&self, reached: &[ReachedStruct]) -> bool {
        let mut arguments = reached.iter().flat_map(|(_, arguments)| arguments);
        !arguments.any(|argument| self.unsettled_reads.leave_open(argument))
    }

    fn receives_a_read(&self, reader: &FieldReader) -> bool {
        let callers =
            ReachingStructs::new(self.report).generic_callers(reader.binding, reader.owner);
        (callers.iter()).any(|caller| self.read_generics.contain(*caller))
    }
}
