use rustc_hash::{FxHashMap, FxHashSet};

use super::reached_calls::ReachedCalls;
use super::read_generics::ReadGenerics;
use super::reader_pool::ReaderPool;
use super::surveyed_reader::SurveyedReads;
use crate::core::BindingId;
use crate::types::fields::{FieldRead, FieldReader};
use crate::types::reaching_read::ReachingRead;
use crate::types::reaching_structs::ReachedStruct;

type Pools<'f> = FxHashMap<ReaderPool, Vec<&'f FieldReader>>;

pub(super) struct PooledReads<'r> {
    calls: &'r ReachedCalls<'r>,
    read_generics: ReadGenerics,
    unsettled_reads: ReadGenerics,
}

impl<'r> PooledReads<'r> {
    pub(super) fn new(calls: &'r ReachedCalls<'r>, readers: &[FieldReader]) -> Self {
        let read_generics = ReadGenerics::of(readers);
        Self {
            calls,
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
        match self.calls.all_reads().of(reader) {
            Ok(found) => self.resolved_reads(reader, found.into_reads()),
            Err(_) => self.open_reads(reader),
        }
    }

    fn resolved_reads(&self, reader: &FieldReader, found: Vec<ReachingRead>) -> SurveyedReads {
        if self.is_copied_by_calls(reader, &found) {
            SurveyedReads::OpenArgument
        } else {
            SurveyedReads::Known(found.into_iter().map(|reached| reached.read).collect())
        }
    }

    fn is_copied_by_calls(&self, reader: &FieldReader, found: &[ReachingRead]) -> bool {
        reader.inferred_at.is_inferred()
            && (self.calls.take_copies_of(reader.binding)
                || self.differ_as_passed(reader)
                || self.is_shared_only_by_unreached_calls(reader, found))
    }

    fn is_shared_only_by_unreached_calls(
        &self,
        reader: &FieldReader,
        found: &[ReachingRead],
    ) -> bool {
        let owners: FxHashSet<BindingId> = found.iter().map(|reached| reached.owner).collect();
        owners.len() > 1 && self.reached_owners(reader).len() == 1
    }

    fn reached_owners(&self, reader: &FieldReader) -> FxHashSet<BindingId> {
        let reached = self.calls.structs().of(reader.binding, reader.owner);
        (reached.into_iter().flatten())
            .map(|(owner, _)| owner)
            .collect()
    }

    fn differ_as_passed(&self, reader: &FieldReader) -> bool {
        let passed = self.calls.all_reads().as_passed(reader);
        passed.differ()
    }

    fn open_reads(&self, reader: &FieldReader) -> SurveyedReads {
        match self.calls.structs().of(reader.binding, reader.owner) {
            _ if self.receives_a_read(reader) => SurveyedReads::ReadFromOwner,
            Some(reached) if self.settle_arguments(&reached) => SurveyedReads::OpenArgument,
            Some(_) => SurveyedReads::OpenStruct,
            None => SurveyedReads::NoStruct,
        }
    }

    fn settle_arguments(&self, reached: &[ReachedStruct]) -> bool {
        let mut arguments = reached.iter().flat_map(|(_, arguments)| arguments);
        !arguments.any(|argument| self.unsettled_reads.leave_open(argument))
    }

    fn receives_a_read(&self, reader: &FieldReader) -> bool {
        let structs = self.calls.structs();
        let callers = structs.generic_callers(reader.binding, reader.owner);
        (callers.iter()).any(|caller| self.read_generics.contain(*caller))
    }
}
