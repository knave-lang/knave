use rustc_hash::FxHashSet;

use crate::emit::trait_method::TraitMethod;
use crate::types::{FieldGetterName, TypedProgram};

pub(super) struct WrittenNames {
    names: FxHashSet<String>,
}

impl WrittenNames {
    pub fn of(program: &TypedProgram) -> Self {
        let mut names = FxHashSet::default();
        names.extend(Self::of_trait_methods(program));
        names.extend(Self::of_field_getters(program));
        Self { names }
    }

    pub fn contain(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn of_trait_methods(program: &TypedProgram) -> impl Iterator<Item = String> {
        let methods = program.declarations.traits().methods().method_bindings();
        methods.map(|method| TraitMethod::written_name_of(program, method))
    }

    fn of_field_getters(program: &TypedProgram) -> impl Iterator<Item = String> {
        let rust_paths = program.declarations.traits().rust_paths();
        let fields = rust_paths.field_traits().bindings().iter();
        fields.map(|(field, _)| FieldGetterName::of(field))
    }
}
