use rustc_hash::FxHashSet;

use crate::types::{DefinitionTable, Lifetime, PassedCall, Type, TypeLifetimes, TypedExpr};

pub struct ResultLifetimes<'p> {
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> ResultLifetimes<'p> {
    pub fn new(definitions: &'p DefinitionTable<'p>) -> Self {
        Self { definitions }
    }

    pub fn are_shared_between_references_of(&self, result: &TypedExpr) -> bool {
        let called =
            PassedCall::of(result).and_then(|call| self.definitions.called_definition(call.callee));
        match called.map(|definition| &definition.value.ty) {
            Some(Type::Function(_, _, declared)) => {
                !Self::gives_each_reference_its_own_lifetime(declared)
            }
            _ => false,
        }
    }

    fn gives_each_reference_its_own_lifetime(declared: &Type) -> bool {
        let lifetimes = TypeLifetimes::of(declared).all();
        let distinct: FxHashSet<Lifetime> = lifetimes.iter().copied().collect();
        distinct.len() == lifetimes.len()
    }
}
