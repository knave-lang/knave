use rustc_hash::FxHashMap;

use super::held_closure_kinds::HeldClosureKinds;
use crate::types::{GenericId, Type, TypedArgument, TypedExpr};

#[derive(Default)]
pub(in crate::ownership) struct HeldTypeArguments {
    bound: FxHashMap<GenericId, Type>,
}

impl HeldTypeArguments {
    pub(super) fn given(
        parameters: &[Type],
        arguments: &[TypedArgument],
        held_type: impl Fn(&TypedExpr) -> Option<Type>,
    ) -> Self {
        let mut bound = Self::default();
        for (parameter, argument) in parameters.iter().zip(arguments) {
            if let Some(held) = held_type(&argument.value) {
                bound.bind(parameter, &held);
            }
        }
        bound
    }

    pub(in crate::ownership) fn bind(&mut self, declared: &Type, used: &Type) {
        match declared {
            Type::Generic(generic) => self.join(*generic, used),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.bind(inner, used.referent()),
            _ if declared.shares_head_with(used.referent()) => {
                for (declared, used) in declared.parts().into_iter().zip(used.referent().parts()) {
                    self.bind(declared, used);
                }
            }
            _ => {}
        }
    }

    pub(in crate::ownership) fn raise_in(&self, holder: &mut Type, declared: &Type) {
        if !self.bound.is_empty() {
            let used = HeldClosureKinds::all_fn(declared).substitute(&self.bound);
            HeldClosureKinds::of(&used).raise_in(holder);
        }
    }

    fn join(&mut self, generic: GenericId, used: &Type) {
        self.bound
            .entry(generic)
            .and_modify(|bound| HeldClosureKinds::of(used).raise_in(bound))
            .or_insert_with(|| used.clone());
    }
}
