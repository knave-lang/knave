use super::{ImplArguments, ImplUses, Implementations, InstantiationSearch};
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::TypedProgram;
use crate::types::typed_trait_impl::TypedTraitImpl;

pub(in crate::types) struct ImplArgumentSearch<'p> {
    program: &'p TypedProgram,
}

impl<'p> ImplArgumentSearch<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::types) fn for_field_readers(&self) -> ImplArguments {
        let mut impls = self.program.declarations.traits().impls().iter();
        if impls.any(|implementation| self.reads_a_field(implementation)) {
            self.found()
        } else {
            ImplArguments::default()
        }
    }

    fn reads_a_field(&self, implementation: &TypedTraitImpl) -> bool {
        let field_traits = self
            .program
            .declarations
            .traits()
            .rust_paths()
            .field_traits();
        let params = implementation.params.iter();
        let mut bounds = params.flat_map(|param| &param.bounds);
        bounds.any(|bound| field_traits.bindings().is_field_bound(bound))
    }

    fn found(&self) -> ImplArguments {
        let implementations = Implementations::new(self.program);
        let reached = ProgramDefinitions::new(self.program).reached();
        let mut search =
            InstantiationSearch::from(reached, self.program, &implementations).through_every_use();
        search.run();
        (ImplUses::new(self.program, &implementations).in_instances(search.instances()))
            .passed_in(&search.passed_instances())
    }
}
