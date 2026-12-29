use crate::types::passing::{SharedGroup, SharedMemberPassing, SharedVariableGroup};
use crate::types::typed::TypedExpr;

pub(in crate::types) trait SharedPassingRules {
    fn shared_variable_group<'g>(
        &'g self,
        group: &'g SharedGroup,
        callee: Option<&'g TypedExpr>,
    ) -> SharedVariableGroup<'g>;
    fn shared_member_passing<'g>(
        &'g self,
        callee: Option<&'g TypedExpr>,
    ) -> SharedMemberPassing<'g>;
}
