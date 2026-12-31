use crate::core::PrimitiveType;
use crate::ownership::text::retyping::slot_types::SlotTypes;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_program::site::Site;
use crate::types::{Type, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda};

pub struct ClosureType<'r, 'g> {
    slots: SlotTypes<'r, 'g>,
    site: Site,
}

impl<'r, 'g> ClosureType<'r, 'g> {
    pub fn new(slots: SlotTypes<'r, 'g>, site: Site) -> Self {
        Self { slots, site }
    }

    pub fn settle(&self, closure: &mut TypedExpr) {
        let TypedExprKind::Fn(lambda) = &closure.kind else {
            return;
        };
        if let Type::Function(kind, _, result) = &closure.ty {
            let parameters = lambda
                .params
                .iter()
                .map(|parameter| parameter.ty.clone())
                .collect();
            let decided = self
                .slots
                .decided(&SlotOwner::ClosureResult(self.site), result);
            let result = Self::viewed_result(lambda, decided);
            closure.ty = Type::Function(*kind, parameters, Box::new(result));
        }
    }

    fn viewed_result(lambda: &TypedLambda, decided: Type) -> Type {
        let given = lambda.body.items.last().map(TypedBodyItem::expr);
        let gives_lent_text = given.is_some_and(|given| {
            given.ty.is_reference()
                && *given.ty.innermost_referent() == Type::Primitive(PrimitiveType::String)
        });
        let decided_a_view = *decided.innermost_referent() == Type::Primitive(PrimitiveType::Str);
        if gives_lent_text && decided_a_view {
            Type::str_ref()
        } else {
            decided
        }
    }
}
