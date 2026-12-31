use super::rust_leaf::RustLeaf;
use crate::core::ClosureKind;
use crate::source::Span;
use crate::types::forms::UnknownResolution;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct SyntheticSignature<'a> {
    pub(in crate::types) template: &'a str,
    pub(in crate::types) parameters: Vec<Type>,
    pub(in crate::types) result: Type,
}

impl SyntheticSignature<'_> {
    pub(in crate::types) fn resolve<C: UnknownResolution>(self, context: &C) -> Self {
        Self {
            template: self.template,
            parameters: self
                .parameters
                .into_iter()
                .map(|parameter| context.resolve(&parameter))
                .collect(),
            result: context.resolve(&self.result),
        }
    }

    pub(in crate::types) fn build_callee(self, span: Span) -> TypedExpr {
        let ty = Type::Function(ClosureKind::Fn, self.parameters, Box::new(self.result));
        RustLeaf::new(self.template).typed(ty, span)
    }
}
