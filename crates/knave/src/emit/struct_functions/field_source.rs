use crate::emit::written_values::FunctionSource;
use crate::types::TypedExpr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FieldSource {
    Function(FunctionSource),
    TemplateClosure(*const TypedExpr),
}

impl FieldSource {
    pub(super) fn is_closure(self) -> bool {
        matches!(
            self,
            Self::Function(FunctionSource::Closure(_)) | Self::TemplateClosure(_)
        )
    }
}
