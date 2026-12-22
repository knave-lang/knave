use crate::types::{TemplateTies, Type, TypedExpr};

pub trait CallTies {
    fn of(&self, callee: &TypedExpr) -> Option<TemplateTies>;

    fn opaque_result_captures(
        &self,
        callee: &TypedExpr,
        can_keep_a_closure: &dyn Fn(&Type) -> bool,
    ) -> Vec<usize>;

    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize;
}
