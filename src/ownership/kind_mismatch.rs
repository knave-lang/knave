use super::moving_owner_problems::MovingOwnerProblems;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::owners::MovingOwners;
use crate::types::{ProgramDefinitions, TypedExpr, TypedExprKind, TypedModule, TypedProgram};

pub struct KindMismatch {
    definition: BindingId,
    moved: Vec<BindingId>,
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
            moved: Self::moved_by(passed),
            diagnostic,
        });
    }

    fn moved_by(passed: &TypedExpr) -> Vec<BindingId> {
        match &passed.kind {
            TypedExprKind::Fn(lambda) => lambda.facts.moved_capture_bindings(),
            _ => passed.place_root().into_iter().collect(),
        }
    }
}

impl KindMismatch {
    pub fn explained(self, program: &TypedProgram, owners: &MovingOwners) -> Option<Diagnostic> {
        let definition = ProgramDefinitions::new(program).find(self.definition)?;
        let readers = program.ownership.field_copies.checked().readers();
        let is_reported =
            !readers.contains(&self.definition) || owners.are_held_by(definition, &self.moved);
        is_reported.then(|| {
            let cause = owners.cause(definition, &self.moved);
            MovingOwnerProblems::explained(self.diagnostic, cause.as_ref())
        })
    }
}
