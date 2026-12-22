use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use super::unifier::Unifier;
use super::wrapper::FunctionValueWrapper;

pub(super) struct FunctionAlias<'a> {
    unifier: &'a Unifier,
    wrapper: FunctionValueWrapper<'a>,
}

impl<'a> FunctionAlias<'a> {
    pub(super) fn new(unifier: &'a Unifier, wrapper: FunctionValueWrapper<'a>) -> Self {
        Self { unifier, wrapper }
    }

    pub(super) fn define(mut self, value: TypedExpr) -> TypedExpr {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = value.kind else {
            return value;
        };
        let Type::Function(_, parameters, result) = self.unifier.resolve(&value.ty) else {
            return value;
        };
        let prepared = self.wrapper.prepare(&parameters, value, function);
        prepared.finish_definition(&result)
    }
}
