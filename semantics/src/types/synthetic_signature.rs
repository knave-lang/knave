use super::forms::UnknownResolution;
use super::rust_leaf::RustLeaf;
use super::ty::Type;
use super::typed::TypedExpr;
use crate::core::ClosureKind;
use crate::source::Span;

pub(super) struct SyntheticSignature<'a> {
    pub(super) template: &'a str,
    pub(super) parameters: Vec<Type>,
    pub(super) result: Type,
}

impl SyntheticSignature<'_> {
    pub(super) fn resolve<C: UnknownResolution>(self, context: &C) -> Self {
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

    pub(super) fn build_callee(self, span: Span) -> TypedExpr {
        let ty = Type::Function(ClosureKind::Fn, self.parameters, Box::new(self.result));
        RustLeaf::new(self.template).typed(ty, span)
    }
}
