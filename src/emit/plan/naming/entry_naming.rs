use std::collections::BTreeSet;

use super::item_descriptions::ItemDescriptions;
use super::main_body_name::MainBodyName;
use crate::core::BindingId;
use crate::emit::entry_point::EntryPoint;
use crate::emit::plan::planned_definitions::PlannedDefinitions;
use crate::types::{ProgramReach, Type, TypedProgram};

pub struct EntryNaming<'d> {
    program: &'d TypedProgram,
    definitions: &'d PlannedDefinitions<'d>,
    descriptions: &'d ItemDescriptions<'d>,
}

impl<'d> EntryNaming<'d> {
    pub fn new(
        program: &'d TypedProgram,
        definitions: &'d PlannedDefinitions<'d>,
        descriptions: &'d ItemDescriptions<'d>,
    ) -> Self {
        Self {
            program,
            definitions,
            descriptions,
        }
    }

    pub fn entry_point(&self, reach: &ProgramReach) -> EntryPoint {
        let body_name = (reach.main)
            .filter(|main| self.returns_a_result(*main))
            .map(|main| MainBodyName::beside(self.entry_module_names(main, reach)).unused());
        EntryPoint::new(reach.main, body_name)
    }

    fn returns_a_result(&self, main: BindingId) -> bool {
        let enums = self.program.declarations.types().enums();
        let main_type = (self.definitions.get(main)).map(|definition| &definition.value.ty);
        match main_type {
            Some(Type::Function(_, _, result)) => enums.result_error(result).is_some(),
            _ => false,
        }
    }

    fn entry_module_names(&self, main: BindingId, reach: &ProgramReach) -> BTreeSet<String> {
        (reach.reached.iter().copied())
            .filter(|binding| *binding != main)
            .filter(|binding| !self.program.synthetic_bindings.contains(binding))
            .map(|binding| self.descriptions.describe(binding))
            .filter(|item| item.module == self.program.entry)
            .map(|item| item.name)
            .collect()
    }
}
