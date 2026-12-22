use crate::core::BindingId;
use crate::types::{TemplateTies, Type, TypedArgument, TypedExpr};

pub trait CallTies {
    fn of(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> Option<TemplateTies>;

    fn closures_traced_through(&self, callee: &TypedExpr) -> Vec<BindingId>;

    fn opaque_result_captures(
        &self,
        callee: &TypedExpr,
        can_keep_a_closure: &dyn Fn(&Type) -> bool,
    ) -> Vec<usize>;

    fn is_built_with_one_lifetime(&self, structure: BindingId) -> bool;

    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize;
}
