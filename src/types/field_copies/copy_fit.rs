use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_sites::{CopySites, UsedFunction};
use super::copying_reader::CopyingReader;
use super::reached_calls::ReachedCalls;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct CopyFit<'p> {
    program: &'p TypedProgram,
    readers: FxHashMap<BindingId, &'p TypedDefinition>,
}

impl<'p> CopyFit<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        let copies = &program.ownership.field_copies;
        let readers = (ProgramDefinitions::new(program).iter())
            .filter(|definition| copies.is_copied(definition.binding))
            .map(|definition| (definition.binding, definition));
        Self {
            program,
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
        (CopySites::of(&caller.value).into_iter())
            .filter(|used| self.is_undecided(used))
            .map(|used| used.function)
            .collect()
    }

    fn is_undecided(&self, used: &UsedFunction) -> bool {
        let reader = self.readers.get(&used.function);
        reader
            .is_some_and(|reader| !CopyingReader::new(self.program, reader).lacks_field_at(used.ty))
    }
}
