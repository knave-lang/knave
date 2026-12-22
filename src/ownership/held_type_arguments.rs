use rustc_hash::FxHashMap;

use super::held_closure_kinds::HeldClosureKinds;
use crate::types::{GenericId, Type};

#[derive(Default)]
pub(super) struct HeldTypeArguments {
    bound: FxHashMap<GenericId, Type>,
}

impl HeldTypeArguments {
    pub(super) fn bind(&mut self, declared: &Type, used: &Type) {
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

    pub(super) fn raise_in(&self, holder: &mut Type, declared: &Type) {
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
