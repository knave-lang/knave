use crate::core::Pattern;
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedPattern;

pub(in crate::types) trait PatternLowering {
    fn lower_pattern(
        &mut self,
        pattern: &Pattern,
        matched: &Type,
    ) -> Result<TypedPattern, Diagnostic>;
}
