use rustc_hash::FxHashMap;

use super::copy_key::CopyKey;
use super::copy_name::CopyName;
use super::copy_redirect::CopyRedirect;
use super::placed_copies::PlacedCopy;
use super::shared_parameters::SharedParameters;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct CopyPlacement<'p> {
    program: &'p mut TypedProgram,
}

impl<'p> CopyPlacement<'p> {
    pub(in crate::types) fn new(program: &'p mut TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::types) fn place(&mut self) {
        let copies = self.program.ownership.field_copies.in_binding_order();
        if copies.is_empty() {
            return;
        }
        for (copy, placed) in self.placed(copies) {
            self.program
                .ownership
                .field_copies
                .placed
                .place(copy, placed);
        }
        let redirect = CopyRedirect::of(self.program);
        let modules = self.program.modules.iter_mut();
        for definition in modules.flat_map(|module| &mut module.definitions) {
            redirect.apply(&mut definition.value);
        }
    }

    fn placed(&self, copies: Vec<(CopyKey, BindingId)>) -> Vec<(BindingId, PlacedCopy)> {
        let definitions: FxHashMap<BindingId, &TypedDefinition> =
            (ProgramDefinitions::new(self.program).iter())
                .map(|definition| (definition.binding, definition))
                .collect();
        let (keys, copies): (Vec<CopyKey>, Vec<BindingId>) = copies.into_iter().unzip();
        let names = CopyName::new(self.program).of_each(&keys);
        (keys.into_iter().zip(copies).zip(names))
            .map(|((key, copy), rust_name)| {
                let shared = SharedParameters::of(definitions[&key.reader], definitions[&copy]);
                let placed = PlacedCopy {
                    reader: key.reader,
                    rust_name,
                    shared_parameters: shared,
                };
                (copy, placed)
            })
            .collect()
    }
}
