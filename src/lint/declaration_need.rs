use super::declared_functions::DeclaredFunctions;
use super::needless_type_fixture::NeedlessTypeFixture;
use crate::core::{CoreModule, ModulePath};
use crate::expand::Program;

pub struct DeclarationNeed {
    declarations: &'static [&'static str],
    marker_function: &'static str,
}

impl DeclarationNeed {
    pub fn of(declarations: &'static [&'static str], marker_function: &'static str) -> Self {
        Self {
            declarations,
            marker_function,
        }
    }

    pub fn is_broken_in(&self, program: &Program) -> bool {
        self.program_defines_its_marker_function(program)
            && self.all_declarations_are_removed(program)
    }

    fn program_defines_its_marker_function(&self, program: &Program) -> bool {
        program
            .project_modules()
            .flat_map(CoreModule::definitions)
            .any(|(binding, _)| program.bindings.get(binding).name() == self.marker_function)
    }

    fn all_declarations_are_removed(&self, program: &Program) -> bool {
        let names: Vec<String> = self
            .declarations
            .iter()
            .map(|name| name.to_string())
            .collect();
        let module = ModulePath::new(NeedlessTypeFixture::MODULE);
        DeclaredFunctions::new(program)
            .named_in(&module, &names)
            .is_empty()
    }
}
