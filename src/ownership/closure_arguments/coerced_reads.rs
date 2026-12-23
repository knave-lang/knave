use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::{
    DefinitionTable, Lifetime, PassedCall, Type, TypeLifetimes, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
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
        self.type_before_coercion(read).map_or(0, |before| {
            (before.depth_of_references_and_muts())
                .saturating_sub(read.ty.depth_of_references_and_muts())
        })
    }

    fn type_before_coercion<'e>(&'e self, read: &'e TypedExpr) -> Option<&'e Type> {
        match &read.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.get(binding).copied(),
            TypedExprKind::Deref(reference) => Some(reference.ty.referent()),
            TypedExprKind::Control(TypedControl::Block(block)) => block.tail().map(|tail| &tail.ty),
            _ => self.result_type(PassedCall::of(read)?.callee),
        }
    }

    fn result_type<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        let definition = self.definitions.called_definition(callee);
        if let Some(Type::Function(_, _, declared)) = definition.map(|found| &found.value.ty)
            && !Self::gives_each_reference_its_own_lifetime(declared)
        {
            return None;
        }
        match &callee.ty {
            Type::Function(_, _, result) => Some(result.as_ref()),
            _ => None,
        }
    }

    fn gives_each_reference_its_own_lifetime(declared: &Type) -> bool {
        let lifetimes = TypeLifetimes::of(declared).all();
        let distinct: FxHashSet<Lifetime> = lifetimes.iter().copied().collect();
        distinct.len() == lifetimes.len()
    }
}
