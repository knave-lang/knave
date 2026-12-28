use rustc_hash::{FxHashMap, FxHashSet};

use super::borrow_holding_types::BorrowHoldingTypes;
use super::known_source::KnownSource;
use crate::core::BindingId;
use crate::ownership::changed_locals::ChangedLocals;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::subtree::Subtree;
use crate::types::{
    ClosureMaker, DefinitionTable, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub struct ClosureSources<'e, 't> {
    named: FxHashMap<BindingId, &'e TypedExpr>,
    types: &'t BorrowHoldingTypes<'t>,
    definitions: DefinitionTable<'t>,
}

impl<'e, 't> ClosureSources<'e, 't> {
    pub fn in_definition(
        definition: &'e TypedExpr,
        types: &'t BorrowHoldingTypes<'t>,
        definitions: DefinitionTable<'t>,
    ) -> Self {
        let changed = ChangedLocals::in_value(definition);
        let named = (definition.let_bindings())
            .map(|(binder, value)| (binder.binding, value))
            .filter(|(binding, _)| !changed.contains(*binding))
            .collect();
        Self {
            named,
            types,
            definitions,
        }
    }

    pub fn known_behind<'c>(&self, closure: &'c TypedLambda) -> Option<KnownSource>
    where
        'e: 'c,
    {
        let mut known = KnownSource::Written;
        let mut followed = FxHashSet::default();
        let mut pending = Self::captures_of(closure);
        while let Some(value) = pending.pop() {
            if !self.types.can_keep_a_closure(&value.ty) || !followed.insert(&raw const *value) {
                continue;
            }
            if self.is_result_of_a_closure_maker(value) {
                known = KnownSource::Returned;
            } else {
                pending.extend(self.givers_of(value)?);
            }
        }
        Some(known)
    }

    fn is_result_of_a_closure_maker(&self, value: &TypedExpr) -> bool {
        (self.definitions.called_function(value))
            .and_then(|called| self.definitions.definition(called.function))
            .is_some_and(|definition| ClosureMaker::has_type(&definition.scheme.body))
    }

    fn givers_of<'c>(&self, value: &'c TypedExpr) -> Option<Vec<&'c TypedExpr>>
    where
        'e: 'c,
    {
        match &value.kind {
            TypedExprKind::Fn(closure) => Some(Self::captures_of(closure)),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.named.get(binding).map(|named| vec![*named])
            }
            TypedExprKind::Control(control) => Some(control.results()),
            _ => None,
        }
    }

    fn captures_of(closure: &TypedLambda) -> Vec<&TypedExpr> {
        let own = LocalDefinitions::default().of(closure);
        (closure.body.expressions())
            .flat_map(Subtree::of)
            .filter(|read| match read.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => !own.contains(&binding),
                _ => false,
            })
            .collect()
    }
}
