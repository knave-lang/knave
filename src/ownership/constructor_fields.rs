use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, FieldLabel};
use crate::types::{
    TypedBodyItem, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct ConstructorFields {
    by_constructor: FxHashMap<BindingId, Vec<Option<Rc<str>>>>,
}

impl ConstructorFields {
    pub fn of(program: &TypedProgram) -> Self {
        let by_constructor = program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| {
                let TypedExprKind::Fn(lambda) = &definition.value.kind else {
                    return None;
                };
                let [TypedBodyItem::Expr(built)] = lambda.body.items.as_slice() else {
                    return None;
                };
                let TypedExprKind::Struct(TypedStructExpr::New(_, fields)) = &built.kind else {
                    return None;
                };
                let names = lambda
                    .params
                    .iter()
                    .map(|param| Self::field_holding(fields, param.binding))
                    .collect();
                Some((definition.binding, names))
            })
            .collect();
        Self { by_constructor }
    }

    pub fn stored_at(&self, constructor: BindingId, position: usize) -> Option<Rc<str>> {
        (self.by_constructor.get(&constructor)?.get(position)).and_then(Clone::clone)
    }

    fn field_holding(fields: &[(FieldLabel, TypedExpr)], param: BindingId) -> Option<Rc<str>> {
        fields
            .iter()
            .find(|(_, value)| {
                matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding)) if binding == param)
            })
            .map(|(label, _)| Rc::clone(&label.name))
    }
}
