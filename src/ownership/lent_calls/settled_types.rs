use crate::types::{CopyRules, Type, TypedDefinition, TypedProgram};

pub struct SettledTypes<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
}

impl<'p> SettledTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn definition(&self, definition: &TypedDefinition) -> TypedDefinition {
        let mut settled = definition.clone();
        if let Type::Function(_, parameters, _) = &mut settled.value.ty {
            *parameters = self.parameters(definition);
        }
        settled
    }

    pub fn parameters(&self, definition: &TypedDefinition) -> Vec<Type> {
        let written = definition.value.ty.parameters().unwrap_or_default();
        let signatures = &self.program.ownership.written_signatures;
        if signatures.contains(definition.binding) {
            return written.to_vec();
        }
        (written.iter())
            .map(|parameter| self.settled(parameter))
            .collect()
    }

    fn settled(&self, parameter: &Type) -> Type {
        let instantiations = &self.program.ownership.single_instantiations;
        match (parameter, instantiations.settled(parameter)) {
            (Type::Ref(_, inner), Type::Ref(_, settled))
                if matches!(**inner, Type::Generic(_)) && self.copy.is_copy(&settled) =>
            {
                *settled
            }
            (_, settled) => settled,
        }
    }
}
