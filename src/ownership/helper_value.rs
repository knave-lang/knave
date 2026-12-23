use std::rc::Rc;

use super::lambda_address::LambdaAddress;
use crate::types::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
};

pub struct HelperValue;

impl HelperValue {
    pub fn closure_in(value: &TypedExpr) -> Option<&Rc<TypedLambda>> {
        let value = value.let_block_value().unwrap_or(value);
        match &value.kind {
            TypedExprKind::Fn(closure) => Some(closure),
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::closure_in(Self::value_after_effects(block)?)
            }
            _ => None,
        }
    }

    fn value_after_effects(block: &TypedBlock) -> Option<&TypedExpr> {
        let binds_nothing = (block.items.iter()).all(|item| matches!(item, TypedBodyItem::Expr(_)));
        block.tail().filter(|_| binds_nothing)
    }

    pub fn address_in(value: &TypedExpr) -> Option<LambdaAddress> {
        Self::closure_in(value).map(|closure| LambdaAddress::of(closure))
    }

    pub fn take_effects(value: &mut TypedExpr) -> Vec<TypedBodyItem> {
        let is_written_type = value.let_block_value().is_some();
        let TypedExprKind::Control(TypedControl::Block(block)) = &mut value.kind else {
            return Vec::new();
        };
        if is_written_type {
            return Self::take_effects(block.items[0].expr_mut());
        }
        let mut effects = std::mem::take(&mut block.items);
        if let Some(TypedBodyItem::Expr(result)) = effects.pop() {
            *value = result;
        }
        effects.extend(Self::take_effects(value));
        effects
    }
}
