use std::cell::OnceCell;

use super::program_templates::ProgramTemplates;
use crate::core::RustDrop;
use crate::types::destructors::Destructors;
use crate::types::typed::TypedProgram;

pub(in crate::types) struct ProgramDrops<'p> {
    program: &'p TypedProgram,
    may_show: OnceCell<bool>,
}

impl<'p> ProgramDrops<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            may_show: OnceCell::new(),
        }
    }

    pub(super) fn may_show(&self) -> bool {
        *(self.may_show).get_or_init(|| {
            self.implements_a_destructor() || self.declares_a_rust_type_with_an_unstated_drop()
        })
    }

    fn implements_a_destructor(&self) -> bool {
        let destructors = Destructors::new(self.program.declarations.traits());
        destructors.implementations().next().is_some()
    }

    fn declares_a_rust_type_with_an_unstated_drop(&self) -> bool {
        let bindings = &self.program.bindings;
        let rust_types = self.program.declarations.types().rust_types();
        let templates = ProgramTemplates::new(self.program);
        (bindings.ids())
            .filter(|binding| {
                (rust_types.get(*binding))
                    .is_some_and(|rust_type| rust_type.drop == RustDrop::Unstated)
            })
            .filter_map(|binding| bindings.get(binding).kind().defining_module())
            .any(|module| !templates.is_a_prelude_module(module))
    }
}
