use knave_expand::mangle::NameMangler;

use super::fresh_lifetimes::FreshLifetimes;
use crate::core::BindingId;
use crate::types::{Type, TypedProgram};

pub(super) struct ItemLifetimes<'a> {
    program: &'a TypedProgram,
}

impl<'a> ItemLifetimes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn of_implementor(&self, implementor: &Type) -> Option<String> {
        let Type::Named(binding, _) = implementor else {
            return None;
        };
        if !self.program.has_lifetime_parameter(*binding) {
            return None;
        }
        Some(
            self.written_lifetime(*binding)
                .map_or_else(|| self.unused_name(&[]), |lifetime| self.name_of(lifetime)),
        )
    }

    pub(super) fn unused_name(&self, lifetimes: &[BindingId]) -> String {
        FreshLifetimes::unused_name(&self.names_of(lifetimes))
    }

    pub(super) fn names_of(&self, lifetimes: &[BindingId]) -> Vec<String> {
        (lifetimes.iter())
            .map(|binding| self.name_of(*binding))
            .collect()
    }

    pub(super) fn name_of(&self, lifetime: BindingId) -> String {
        NameMangler::lifetime(self.program.bindings.get(lifetime).name())
    }

    fn written_lifetime(&self, binding: BindingId) -> Option<BindingId> {
        let types = self.program.declarations.types();
        match types.structs().get(binding) {
            Some(definition) => definition.lifetimes.first().copied(),
            None => (types.enums().get(binding))
                .and_then(|definition| definition.lifetimes.first().copied()),
        }
    }
}
