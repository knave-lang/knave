use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_sites::CopySites;
use super::copying_reader::CopyingReader;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::Type;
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

    pub(in crate::types) fn misfits(&self) -> FxHashSet<BindingId> {
        if self.readers.is_empty() {
            return FxHashSet::default();
        }
        (ProgramDefinitions::new(self.program).iter())
            .filter(|caller| !self.readers.contains_key(&caller.binding))
            .flat_map(|caller| CopySites::of(&caller.value))
            .filter(|used| self.is_undecided(used.function, used.ty))
            .map(|used| used.function)
            .collect()
    }

    fn is_undecided(&self, reader: BindingId, site: &Type) -> bool {
        let reader = self.readers.get(&reader);
        reader.is_some_and(|reader| !CopyingReader::new(self.program, reader).lacks_field_at(site))
    }
}
