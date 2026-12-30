use std::cell::OnceCell;

use super::trait_method_names::{RenamedMethods, TraitMethodNames};
use crate::core::ModuleId;
use crate::emit::trait_scope::TraitScope;
use crate::emit::trait_scopes::TraitScopes;
use crate::types::{TypedDefinition, TypedProgram};

pub struct PlannedTraits<'p> {
    program: &'p TypedProgram,
    scopes: TraitScopes<'p>,
    bodies: Vec<&'p TypedDefinition>,
    renamed_methods: OnceCell<RenamedMethods>,
}

impl<'p> PlannedTraits<'p> {
    pub(in crate::emit) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            scopes: TraitScopes::new(program),
            bodies: Vec::new(),
            renamed_methods: OnceCell::new(),
        }
    }

    pub(in crate::emit) fn add_body(&mut self, module: ModuleId, body: &'p TypedDefinition) {
        self.scopes.record_uses(module, &body.value);
        self.bodies.push(body);
    }

    pub(in crate::emit) fn scope(&self, module: ModuleId) -> TraitScope<'_> {
        self.scopes.of_module(module)
    }

    pub(in crate::emit) fn method_names(&self) -> TraitMethodNames<'_> {
        let renamed = (self.renamed_methods)
            .get_or_init(|| RenamedMethods::of(self.program, &self.scopes, &self.bodies));
        TraitMethodNames::new(self.program, renamed)
    }
}
