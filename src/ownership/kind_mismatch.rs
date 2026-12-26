use super::moving_owner_problems::MovingOwnerProblems;
use super::owner_walk::{HeldOwners, MovedBindings};
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::owners::MovingOwners;
use crate::types::{ProgramDefinitions, TypedDefinition, TypedExpr, TypedModule, TypedProgram};

pub struct KindMismatch {
    definition: BindingId,
    passed: TypedExpr,
    diagnostic: Diagnostic,
}

pub struct KindMismatches {
    definition: BindingId,
    found: Vec<KindMismatch>,
}

impl KindMismatches {
    pub fn in_each(
        modules: &[TypedModule],
        search: impl Fn(&TypedExpr, &mut Self),
    ) -> Vec<KindMismatch> {
        (modules.iter().flat_map(|module| &module.definitions))
            .flat_map(|definition| {
                let mut mismatches = Self {
                    definition: definition.binding,
                    found: Vec::new(),
                };
                search(&definition.value, &mut mismatches);
                mismatches.found
            })
            .collect()
    }

    pub fn add(&mut self, passed: &TypedExpr, diagnostic: Diagnostic) {
        self.found.push(KindMismatch {
            definition: self.definition,
            passed: passed.clone(),
            diagnostic,
        });
    }
}

impl KindMismatch {
    pub fn explain_each(
        mismatches: Vec<Self>,
        program: &TypedProgram,
        owners: &MovingOwners,
    ) -> Diagnostics {
        (mismatches.into_iter())
            .filter_map(|mismatch| mismatch.explained(program, owners))
            .collect()
    }

    fn explained(self, program: &TypedProgram, owners: &MovingOwners) -> Option<Diagnostic> {
        let definition = ProgramDefinitions::new(program).find(self.definition)?;
        let readers = program.ownership.field_copies.checked().readers();
        let is_reported =
            !readers.contains(&self.definition) || self.moves_an_owner(definition, program, owners);
        is_reported.then(|| {
            let moved = MovedBindings::in_function(program, definition).behind_value(&self.passed);
            let cause = owners.cause(definition, moved);
            MovingOwnerProblems::explained(self.diagnostic, cause.as_ref())
        })
    }

    fn moves_an_owner(
        &self,
        definition: &TypedDefinition,
        program: &TypedProgram,
        owners: &MovingOwners,
    ) -> bool {
        HeldOwners::in_function(program, definition, owners).are_in_closure(&self.passed)
    }
}
