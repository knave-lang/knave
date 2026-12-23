use crate::types::{CopyRules, SingleInstantiations, Type, TypedProgram};

pub struct InstantiatedCopies<'a> {
    copy: CopyRules<'a>,
    instantiations: &'a SingleInstantiations,
}

impl<'a> InstantiatedCopies<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        Self {
            copy: CopyRules::new(&program.declarations, &program.generics),
            instantiations: &program.ownership.single_instantiations,
        }
    }

    pub fn rules(&self) -> &CopyRules<'a> {
        &self.copy
    }

    pub fn is_copy(&self, value: &Type) -> bool {
        (self.copy.path_rules()).hold_when(value, |part| self.is_instantiated_at_copy(part))
    }

    fn is_instantiated_at_copy(&self, part: &Type) -> Option<bool> {
        let Type::Generic(generic) = part else {
            return None;
        };
        if self.instantiations.is_undecided(*generic) {
            return Some(true);
        }
        let instance = self.instantiations.type_of(*generic)?;
        Some(self.copy.is_copy(instance))
    }
}
