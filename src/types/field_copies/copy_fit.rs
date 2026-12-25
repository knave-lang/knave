use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_plan::CopyPlan;
use super::copy_site::CopySite;
use super::copy_sites::{CopySites, UsedFunction};
use super::copying_reader::CopyingReader;
use super::reached_calls::ReachedCalls;
use super::site_readings::SiteReadings;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct CopyFit<'p> {
    program: &'p TypedProgram,
    plan: &'p CopyPlan,
    readers: FxHashMap<BindingId, &'p TypedDefinition>,
}

impl<'p> CopyFit<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram, plan: &'p CopyPlan) -> Self {
        let copies = &program.ownership.field_copies;
        let readers = (ProgramDefinitions::new(program).iter())
            .filter(|definition| copies.is_copied(definition.binding))
            .map(|definition| (definition.binding, definition));
        Self {
            program,
            plan,
            readers: readers.collect(),
        }
    }

    pub(in crate::types) fn misfits(&self, calls: &ReachedCalls) -> FxHashSet<BindingId> {
        if self.readers.is_empty() {
            return FxHashSet::default();
        }
        (ProgramDefinitions::new(self.program).iter())
            .filter(|caller| !self.readers.contains_key(&caller.binding))
            .map(|caller| (caller.binding, self.misfits_in(caller)))
            .filter(|(caller, misfits)| !misfits.is_empty() && calls.are_made_by(*caller))
            .flat_map(|(_, misfits)| misfits)
            .collect()
    }

    fn misfits_in(&self, caller: &TypedDefinition) -> Vec<BindingId> {
        let copies = self.program.ownership.field_copies.started();
        let mut readings = SiteReadings::default();
        (CopySites::of(&caller.value).into_iter())
            .filter(|used| self.readers.contains_key(&copies.reader_of(used.function)))
            .filter(|used| {
                let site = CopySite {
                    caller: copies.key_of(caller.binding).cloned(),
                    type_text: None,
                    reader: copies.reader_of(used.function),
                    span: used.span,
                };
                let reading = readings.next(&site);
                self.is_undecided(used) && self.plan.sites().taken_at(&site, reading).is_none()
            })
            .map(|used| used.function)
            .collect()
    }

    fn is_undecided(&self, used: &UsedFunction) -> bool {
        let reader = self.readers.get(&used.function);
        reader
            .is_some_and(|reader| !CopyingReader::new(self.program, reader).lacks_field_at(used.ty))
    }
}
