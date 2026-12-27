use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{OpaqueTypes, Type, TypedLambda, TypedProgram};

pub struct LateDrops<'a> {
    opaque: OpaqueTypes<'a>,
    destroyed: &'a FxHashSet<BindingId>,
}

impl<'a> LateDrops<'a> {
    pub fn new(program: &'a TypedProgram, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self {
            opaque: OpaqueTypes::new(program.declarations.types().rust_types()),
            destroyed,
        }
    }

    pub fn in_body(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        (lambda.body.let_bindings().into_iter())
            .filter(|(binder, _)| self.may_use_borrows(&binder.ty))
            .map(|(binder, _)| binder.binding)
            .collect()
    }

    fn may_use_borrows(&self, dropped: &Type) -> bool {
        match dropped {
            Type::Function(..) | Type::TraitObject(..) => true,
            Type::Ref(..) | Type::Mut(..) => false,
            Type::Named(name, _) if self.destroyed.contains(name) => true,
            _ => {
                self.opaque.is_opaque(dropped)
                    || (dropped.parts().into_iter()).any(|part| self.may_use_borrows(part))
            }
        }
    }
}
