use rustc_hash::FxHashMap;

use super::generic_id::GenericId;
use super::ty::{Scheme, Type};

pub struct SchemeBindings<'s> {
    scheme: &'s Scheme,
}

impl<'s> SchemeBindings<'s> {
    pub fn new(scheme: &'s Scheme) -> Self {
        Self { scheme }
    }

    pub fn of(&self, instantiated: &Type) -> Vec<(String, Type)> {
        let mut bindings = self.by_generic(instantiated);
        self.scheme
            .params
            .iter()
            .filter_map(|param| Some((param.name.to_string(), bindings.remove(&param.id)?)))
            .collect()
    }

    pub fn of_parameter(&self, instantiated: &Type, parameter: GenericId) -> Option<Type> {
        self.by_generic(instantiated).remove(&parameter)
    }

    pub fn by_generic(&self, instantiated: &Type) -> FxHashMap<GenericId, Type> {
        Self::generics_bound_by(&self.scheme.body, instantiated)
    }

    pub fn generics_bound_by(declared: &Type, instantiated: &Type) -> FxHashMap<GenericId, Type> {
        let mut bindings = FxHashMap::default();
        Self::collect(declared, instantiated, &mut bindings);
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
    use crate::typed_fixtures::TypedProgramFixture;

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
        let bindings = SchemeBindings::new(&typed.definition("weigh").scheme).by_generic(passed);
        assert!(bindings.is_empty());
    }
}
