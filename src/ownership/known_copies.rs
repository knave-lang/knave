use crate::types::{CopyRules, SingleInstantiations, Type, TypedProgram};

pub struct KnownCopies<'a> {
    rules: CopyRules<'a>,
    instantiations: &'a SingleInstantiations,
}

impl<'a> KnownCopies<'a> {
    pub fn of(program: &'a TypedProgram) -> Self {
        Self {
            rules: CopyRules::new(&program.declarations, &program.generics),
            instantiations: &program.ownership.single_instantiations,
        }
    }

    pub fn rules(&self) -> &CopyRules<'a> {
        &self.rules
    }

    pub fn include(&self, value: &Type) -> bool {
        self.rules.is_copy(&self.instantiations.known_type(value))
    }
}
