use crate::core::BindingId;
use crate::types::obligations::Implementor;
use crate::types::obligations::IndexedImplementors;
use crate::types::ty::{Bound, Scheme, Type};

pub struct LoweredRows {
    implementors: IndexedImplementors,
    supertraits: Vec<Bound>,
}

impl LoweredRows {
    pub fn new(implementors: Vec<Implementor>, supertraits: Vec<Bound>) -> Self {
        Self {
            implementors: IndexedImplementors::new(implementors),
            supertraits,
        }
    }

    pub fn implementors(&self) -> &IndexedImplementors {
        &self.implementors
    }

    pub fn add(&mut self, implementor: Implementor) {
        self.implementors.push(implementor);
    }

    pub fn remove_struct(&mut self, struct_binding: BindingId) {
        self.implementors.retain(|implementor| {
            !matches!(implementor.scheme.body, Type::Named(named, _) if named == struct_binding)
        });
    }

    pub fn set_scheme(&mut self, body: &Type, scheme: Scheme) {
        self.implementors.set_scheme(body, scheme);
    }

    pub fn supertraits(&self) -> &[Bound] {
        &self.supertraits
    }

    pub fn is_open(&self) -> bool {
        self.implementors
            .iter()
            .any(|implementor| !implementor.scheme.params.is_empty())
    }
}
