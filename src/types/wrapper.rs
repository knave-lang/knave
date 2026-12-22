use std::rc::Rc;

use super::ty::Type;
use super::typed::{
    Borrow, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf,
};
use super::wrapped_function::WrappedFunction;
use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind};
use crate::source::Span;

pub struct FunctionValueWrapper<'a> {
    bindings: &'a mut BindingArena,
    named_after: &'a [BindingId],
}

impl<'a> FunctionValueWrapper<'a> {
    const IGNORED_PARAMETER: &'static str = "_";
    const UNNAMED_PARAMETER: &'static str = "argument";

    pub fn new(bindings: &'a mut BindingArena) -> Self {
        Self {
            bindings,
            named_after: &[],
        }
    }

    pub(super) fn naming_after(self, named_after: &'a [BindingId]) -> Self {
        Self {
            named_after,
            ..self
        }
    }

    pub fn prepare(
        &mut self,
        expected_parameters: &[Type],
        value: TypedExpr,
        function: BindingId,
    ) -> PreparedFunctionValue {
        let span = value.span;
        let wraps = WrappedFunction {
            binding: function,
            ty: value.ty.clone(),
        };
        let mut params = Vec::new();
        let mut arguments = Vec::new();
        for (position, expected) in expected_parameters.iter().enumerate() {
            let name = self.parameter_name(position);
            let binding = (self.bindings).add(BindingInfo::new(name, BindingKind::Local, None));
            let local = TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Local(binding)),
                ty: expected.clone(),
                span,
            };
            params.push(TypedBinder {
                binding,
                ty: expected.clone(),
                span,
                annotated: false,
                written_view: false,
            });
            arguments.push(TypedArgument {
                value: local,
                borrow: Borrow::None,
            });
        }
        PreparedFunctionValue {
            params,
            arguments,
            value,
            span,
            wraps,
        }
    }

    fn parameter_name(&self, position: usize) -> Rc<str> {
        (self.named_after.get(position))
            .map(|parameter| self.bindings.get(*parameter).shared_name())
            .filter(|name| name.as_ref() != Self::IGNORED_PARAMETER)
            .unwrap_or_else(|| Self::UNNAMED_PARAMETER.into())
    }
}

pub struct PreparedFunctionValue {
    pub params: Vec<TypedBinder>,
    pub arguments: Vec<TypedArgument>,
    value: TypedExpr,
    span: Span,
    wraps: WrappedFunction,
}

impl PreparedFunctionValue {
    pub fn span(&self) -> Span {
        self.span
    }

    pub(super) fn finish_definition(self, result: &Type) -> TypedExpr {
        let mut definition = self.finish(result, result);
        if let TypedExprKind::Fn(lambda) = &mut definition.kind {
            let lambda = Rc::make_mut(lambda);
            lambda.named_function = lambda.wraps.take().map(|wrapped| wrapped.binding);
        }
        definition
    }

    pub fn finish(self, expected_result: &Type, found_result: &Type) -> TypedExpr {
        let parameters: Vec<Type> = self.params.iter().map(|param| param.ty.clone()).collect();
        let call = TypedExpr {
            kind: TypedExprKind::Call(Box::new(self.value), self.arguments),
            ty: found_result.clone(),
            span: self.span,
        };
        let lambda = TypedLambda {
            params: self.params,
            body: TypedBlock {
                items: vec![TypedBodyItem::Expr(call)],
            },
            wraps: Some(self.wraps),
            named_function: None,
            kind: crate::types::ClosureKind::Fn,
            facts: crate::types::ClosureFacts::default(),
        };
        TypedExpr {
            kind: TypedExprKind::Fn(Rc::new(lambda)),
            ty: Type::Function(
                crate::types::ClosureKind::Fn,
                parameters,
                Box::new(expected_result.clone()),
            ),
            span: self.span,
        }
    }
}
