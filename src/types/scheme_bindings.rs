use rustc_hash::FxHashMap;

use super::ty::{GenericId, Type};
use super::typed::TypedDefinition;

pub struct SchemeBindings<'d> {
    definition: &'d TypedDefinition,
}

impl<'d> SchemeBindings<'d> {
    pub fn new(definition: &'d TypedDefinition) -> Self {
        Self { definition }
    }

    pub fn of(&self, instantiated: &Type) -> Vec<(String, Type)> {
        let mut bindings = self.by_generic(instantiated);
        self.definition
            .scheme
            .params
            .iter()
            .filter_map(|param| Some((param.name.to_string(), bindings.remove(&param.id)?)))
            .collect()
    }

    pub fn of_parameter(&self, instantiated: &Type, parameter: GenericId) -> Option<Type> {
        self.by_generic(instantiated).remove(&parameter)
    }

    pub fn by_generic(&self, instantiated: &Type) -> FxHashMap<GenericId, Type> {
        let mut bindings = FxHashMap::default();
        Self::collect(&self.definition.scheme.body, instantiated, &mut bindings);
        bindings
    }

    fn collect(pattern: &Type, instantiated: &Type, bindings: &mut FxHashMap<GenericId, Type>) {
        match (pattern, instantiated) {
            (Type::Generic(generic), ty) => {
                bindings.entry(*generic).or_insert_with(|| ty.clone());
            }
            (Type::Named(owner, arguments), Type::Named(other, other_arguments))
                if owner == other =>
            {
                for (argument, other_argument) in arguments.iter().zip(other_arguments) {
                    Self::collect(argument, other_argument, bindings);
                }
            }
            (Type::Function(_, parameters, result), Type::Function(_, other, other_result)) => {
                for (parameter, other_parameter) in parameters.iter().zip(other) {
                    Self::collect(parameter, other_parameter, bindings);
                }
                Self::collect(result, other_result, bindings);
            }
            (Type::Ref(_, inner), Type::Ref(_, other))
            | (Type::Mut(_, inner), Type::Mut(_, other)) => {
                Self::collect(inner, other, bindings);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SchemeBindings;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    #[test]
    fn a_type_with_another_head_binds_no_parameter() {
        let typed = TypedProgramFixture::new(
            "(defenum (crate-of a) (full a) empty)
            (defenum (sack-of a) (filled a) flat)
            (type weigh (where (a) (fn ((crate-of a)) i64)))
            (defn weigh (held) 1)
            (type toss (fn ((sack-of i64)) i64))
            (defn toss (held) 1)
            (defn main ())",
        );
        let passed = &typed.definition("toss").scheme.body;
        let bindings = SchemeBindings::new(typed.definition("weigh")).by_generic(passed);
        assert!(bindings.is_empty());
    }
}
