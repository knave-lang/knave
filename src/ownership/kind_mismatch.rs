use super::moving_owner_problems::MovingOwnerProblems;
use super::owner_walk::{MovedBindings, StandingProblems};
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::owners::{MovingOwner, MovingOwners};
use crate::types::{ProgramDefinitions, TypedExpr, TypedModule, TypedProgram};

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
    pub fn explain_standing(
        mismatches: Vec<Self>,
        program: &TypedProgram,
        owners: &MovingOwners,
    ) -> Diagnostics {
        let definitions = ProgramDefinitions::new(program);
        (mismatches.into_iter())
            .filter_map(|mismatch| Some((definitions.find(mismatch.definition)?, mismatch)))
            .filter(|(definition, mismatch)| {
                StandingProblems::in_definition(program, definition, owners)
                    .include_pass_of(&mismatch.passed)
            })
            .map(|(definition, mismatch)| {
                let bindings = MovedBindings::in_function(program, definition);
                let moved = bindings.behind_value(&mismatch.passed);
                mismatch.explained(owners.cause(definition, moved))
            })
            .collect()
    }

    fn explained(self, cause: Option<MovingOwner>) -> Diagnostic {
        MovingOwnerProblems::explained(self.diagnostic, cause.as_ref())
    }
}
