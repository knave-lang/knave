use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::loans::{CoercedValue, PassedValue};
use crate::ownership::subtree::Subtree;
use crate::types::{
    DefinitionTable, Lifetime, PassedCall, Type, TypeLifetimes, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub struct CoercedReads<'p> {
    definitions: &'p DefinitionTable<'p>,
    locals: FxHashMap<BindingId, &'p Type>,
}

impl<'p> CoercedReads<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        let locals = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Subtree::of(&definition.value))
            .flat_map(TypedExpr::binders)
            .map(|binder| (binder.binding, &binder.ty))
            .collect();
        Self {
            definitions,
            locals,
        }
    }

    pub fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        match &read.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self
                .locals
                .get(binding)
                .map_or(0, |bound| PassedValue::references_left_by(&read.ty, bound)),
            _ if self.shares_a_lifetime_between_references(read) => 0,
            _ => CoercedValue::of(read).dropped_references(),
        }
    }

    fn shares_a_lifetime_between_references(&self, read: &TypedExpr) -> bool {
        let called =
            PassedCall::of(read).and_then(|call| self.definitions.called_definition(call.callee));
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
