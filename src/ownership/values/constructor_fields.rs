use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, FieldLabel};
use crate::types::{
    TypedBodyItem, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub(super) struct ConstructorFields {
    names: FxHashMap<BindingId, Vec<Option<Rc<str>>>>,
}

impl ConstructorFields {
    pub(super) fn of(program: &TypedProgram) -> Self {
        let definitions = (program.modules.iter()).flat_map(|module| &module.definitions);
        Self {
            names: definitions
                .filter_map(|definition| Some((definition.binding, Self::stored_by(definition)?)))
                .collect(),
        }
    }

    fn stored_by(definition: &TypedDefinition) -> Option<Vec<Option<Rc<str>>>> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let [TypedBodyItem::Expr(built)] = lambda.body.items.as_slice() else {
            return None;
        };
        let TypedExprKind::Struct(TypedStructExpr::New(_, fields)) = &built.kind else {
            return None;
        };
        let names = (lambda.params.iter()).map(|param| Self::field_holding(fields, param.binding));
        Some(names.collect())
    }

    fn field_holding(fields: &[(FieldLabel, TypedExpr)], param: BindingId) -> Option<Rc<str>> {
        fields
            .iter()
            .find(|(_, value)| {
                matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding)) if binding == param)
            })
            .map(|(label, _)| Rc::clone(&label.name))
    }

    pub(super) fn stored_at(&self, function: BindingId, position: usize) -> Option<Rc<str>> {
        self.names.get(&function)?.get(position).cloned().flatten()
    }
}
