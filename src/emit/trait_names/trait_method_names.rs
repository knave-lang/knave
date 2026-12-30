use knave_expand::mangle::NameMangler;
use rustc_hash::FxHashMap;

use super::crate_methods::CrateMethods;
use super::joint_bounds::JointBounds;
use super::mistakable_methods::MistakableMethods;
use super::new_names::NewNames;
use crate::core::BindingId;
use crate::emit::trait_scopes::TraitScopes;
use crate::types::{TypedDefinition, TypedProgram};

pub struct TraitMethodNames<'n> {
    program: &'n TypedProgram,
    renamed: &'n RenamedMethods,
}

pub struct RenamedMethods {
    names: FxHashMap<BindingId, String>,
}

impl RenamedMethods {
    pub(in crate::emit) fn of(
        program: &TypedProgram,
        scopes: &TraitScopes,
        bodies: &[&TypedDefinition],
    ) -> Self {
        let bounds = JointBounds::new(program, scopes.declared(), bodies);
        let mistakable = MistakableMethods::new(program, scopes, &bounds).all();
        let crates = CrateMethods::new(program, scopes, &bounds);
        let names = NewNames::new(program, crates).of(&mistakable);
        Self { names }
    }
}

impl<'n> TraitMethodNames<'n> {
    pub(in crate::emit) fn new(program: &'n TypedProgram, renamed: &'n RenamedMethods) -> Self {
        Self { program, renamed }
    }

    pub(in crate::emit) fn of(&self, method: BindingId) -> String {
        (self.renamed.names.get(&method)).map_or_else(|| self.written(method), String::clone)
    }

    pub(in crate::emit) fn of_body(&self, trait_binding: BindingId, body: BindingId) -> String {
        let name = self.program.bindings.get(body).name();
        let declared = self.program.declared_trait_method(trait_binding, name);
        self.of(declared.map_or(body, |method| method.binding))
    }

    pub(in crate::emit) fn renamed(self) -> impl Iterator<Item = (&'n str, &'n str)> {
        (self.renamed.names.iter())
            .map(move |(method, name)| (name.as_str(), self.program.bindings.get(*method).name()))
    }

    fn written(&self, method: BindingId) -> String {
        NameMangler::value(self.program.bindings.get(method).name())
    }
}
