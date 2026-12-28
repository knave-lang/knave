use rustc_hash::FxHashMap;

use super::type_argument::TypeArgument;
use crate::ownership::regions::UserRust;
use crate::types::{GenericId, SchemeBindings, Type, TypedDefinition};

pub struct InstantiatedCall<'c> {
    definition: &'c TypedDefinition,
    instantiated: &'c Type,
}

impl<'c> InstantiatedCall<'c> {
    pub fn new(definition: &'c TypedDefinition, instantiated: &'c Type) -> Self {
        Self {
            definition,
            instantiated,
        }
    }

    pub fn type_arguments(&self, user_rust: UserRust<'_>) -> FxHashMap<GenericId, TypeArgument> {
        (SchemeBindings::new(&self.definition.scheme)
            .by_generic(&self.with_emitted_parameters())
            .into_iter())
        .map(|(generic, argument)| (generic, TypeArgument::of(&argument, user_rust)))
        .collect()
    }

    fn with_emitted_parameters(&self) -> Type {
        let (Type::Function(_, declared, _), Type::Function(kind, passed, result)) =
            (&self.definition.scheme.body, self.instantiated)
        else {
            return self.instantiated.clone();
        };
        let emitted = (declared.iter().zip(passed))
            .map(|(declared, passed)| Self::passed_as(declared, passed))
            .collect();
        Type::Function(*kind, emitted, result.clone())
    }

    fn passed_as(declared: &Type, passed: &Type) -> Type {
        match declared {
            Type::Ref(_, declared) => Type::shared(Self::lent_as(declared, passed.referent())),
            Type::Mut(_, declared) => Type::mutable(Self::lent_as(declared, passed.referent())),
            _ => passed.clone(),
        }
    }

    fn lent_as(declared: &Type, lent: &Type) -> Type {
        match (declared, lent) {
            (Type::Named(slice, _), Type::Named(_, items)) => Type::Named(*slice, items.clone()),
            _ => lent.clone(),
        }
    }
}
