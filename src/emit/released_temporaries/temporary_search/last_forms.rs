use crate::types::{TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct LastForms;

impl LastForms {
    pub fn of_control(control: &TypedControl) -> Vec<&TypedExpr> {
        Self::that_build_a_value(control.results())
    }

    pub fn of_block(block: &TypedBlock) -> Vec<&TypedExpr> {
        Self::that_build_a_value(block.tail())
    }

    fn that_build_a_value<'e>(
        forms: impl IntoIterator<Item = &'e TypedExpr>,
    ) -> Vec<&'e TypedExpr> {
        (forms.into_iter())
            .filter(|form| Self::builds_a_value(form))
            .collect()
    }

    fn builds_a_value(form: &TypedExpr) -> bool {
        matches!(
            form.kind,
            TypedExprKind::Variant(..) | TypedExprKind::Struct(TypedStructExpr::New(..))
        )
    }
}
