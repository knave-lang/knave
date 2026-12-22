use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_key::CopyKey;
use super::copy_pins::{CopyPins, SitedType};
use super::copy_plan::CopyPlan;
use super::copy_sites::CopySites;
use super::copying_reader::CopyingReader;
use super::planned_copy::PlannedCopy;
use crate::core::BindingId;
use crate::types::pinning::InstantiationReport;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct CopyPlanner<'p> {
    report: &'p InstantiationReport,
    program: &'p TypedProgram,
    readers: FxHashMap<BindingId, &'p TypedDefinition>,
    pins: FxHashMap<CopyKey, CopyPins>,
    pending: Vec<CopyKey>,
}

impl<'p> CopyPlanner<'p> {
    pub(in crate::types) fn new(
        report: &'p InstantiationReport,
        program: &'p TypedProgram,
        copying: &FxHashSet<BindingId>,
    ) -> Self {
        let readers = (ProgramDefinitions::new(program).iter())
            .filter(|definition| copying.contains(&definition.binding))
            .map(|definition| (definition.binding, definition));
        Self {
            report,
            program,
            readers: readers.collect(),
            pins: FxHashMap::default(),
            pending: Vec::new(),
        }
    }

    pub(in crate::types) fn plan(mut self) -> CopyPlan {
        self.follow_callers();
        while let Some(key) = self.pending.pop() {
            self.follow_copy(&key);
        }
        let mut copies: Vec<PlannedCopy> = (self.pins.iter())
            .map(|(key, pins)| self.reader(key.reader).copy(key.clone(), pins))
            .collect();
        copies.sort_by_cached_key(|copy| copy.key.declaration_order());
        CopyPlan::new(self.readers.into_keys().collect(), copies)
    }

    fn follow_callers(&mut self) {
        let copies = self.program.ownership.field_copies.copies();
        for caller in ProgramDefinitions::new(self.program).iter() {
            if copies.contains(&caller.binding) {
                self.follow(caller, &FxHashMap::default(), |_| false);
            } else if !self.readers.contains_key(&caller.binding) {
                let single = self.report.one_type(caller.binding).unwrap_or_default();
                self.follow(caller, &single, |_| true);
            }
        }
    }

    fn follow_copy(&mut self, key: &CopyKey) {
        let mut known = self.reader(key.reader).substitution(key);
        known.extend(self.pins[key].agreed());
        let differing = self.pins[key].differing();
        self.follow(self.readers[&key.reader], &known, |generic| {
            differing.contains(&generic)
        });
    }

    fn follow(
        &mut self,
        caller: &'p TypedDefinition,
        known: &FxHashMap<GenericId, Type>,
        varies: impl Fn(GenericId) -> bool,
    ) {
        for (callee, site) in CopySites::of(&caller.value) {
            if !self.readers.contains_key(&callee) {
                continue;
            }
            let site = site.substitute(known);
            let reader = self.reader(callee);
            if let Some(key) = reader.key_at(&site) {
                let pins = (reader.pins_at(&site).into_iter())
                    .filter_map(|(generic, passed)| {
                        Some((generic, SitedType::of(passed, &varies)?))
                    })
                    .collect();
                self.add(key, pins);
            }
        }
    }

    fn add(&mut self, key: CopyKey, site: FxHashMap<GenericId, SitedType>) {
        let is_new = !self.pins.contains_key(&key);
        let loosened = self.pins.entry(key.clone()).or_default().join(site);
        if is_new || loosened {
            self.pending.push(key);
        }
    }

    fn reader(&self, reader: BindingId) -> CopyingReader<'p> {
        CopyingReader::new(self.program, self.readers[&reader])
    }
}
