use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::ty::{Scheme, Type};
use super::unifier::Unifier;
use super::wrapper::FunctionValueWrapper;
use crate::core::{
    Binder, BindingArena, BindingId, BindingInfo, BindingKind, Block, BodyItem, Expr, ExprKind,
    Lambda, LambdaOrigin, Leaf, NamedFunction,
};
use crate::source::Span;

pub(super) struct AliasSources<'a> {
    pub(super) bindings: &'a mut BindingArena,
    pub(super) named_after: &'a [BindingId],
    pub(super) signature: Option<Span>,
    pub(super) component: &'a FxHashMap<BindingId, Type>,
    pub(super) schemes: &'a FxHashMap<BindingId, Scheme>,
    pub(super) unifier: &'a Unifier,
}

pub(super) struct AliasLambda<'a> {
    sources: AliasSources<'a>,
}

impl<'a> AliasLambda<'a> {
    const IGNORED_PARAMETER: &'static str = "_";

    pub(super) fn new(sources: AliasSources<'a>) -> Self {
        Self { sources }
    }

    pub(super) fn calling(mut self, name: &Expr, expected: &Type) -> Option<Expr> {
        let ExprKind::Leaf(Leaf::Var(function)) = name.kind() else {
            return None;
        };
        let arity = self.arity(*function)?;
        (self.accepts(expected, arity)).then(|| self.lambda(*function, arity, name.span()))
    }

    fn arity(&self, function: BindingId) -> Option<usize> {
        let scheme = self.sources.schemes.get(&function);
        let ty = (self.sources.component.get(&function)).or(scheme.map(|scheme| &scheme.body))?;
        match self.sources.unifier.resolve(ty) {
            Type::Function(_, parameters, _) => Some(parameters.len()),
            _ => None,
        }
    }

    fn accepts(&self, expected: &Type, arity: usize) -> bool {
        match self.sources.unifier.resolve(expected) {
            Type::Function(_, parameters, _) => parameters.len() == arity,
            expected => matches!(expected, Type::Var(_)),
        }
    }

    fn lambda(&mut self, function: BindingId, arity: usize, span: Span) -> Expr {
        let params: Vec<Binder> = (0..arity)
            .map(|position| self.parameter(position, span))
            .collect();
        let arguments = (params.iter())
            .map(|param| Self::variable(param.binding, span))
            .collect();
        let callee = Box::new(Self::variable(function, span));
        let call = Expr::new(ExprKind::Call(callee, arguments), span);
        let body = Block {
            items: vec![BodyItem::Expr(call)],
        };
        let lambda = Lambda {
            origin: LambdaOrigin::NamesFunction(NamedFunction {
                binding: function,
                signature: self.sources.signature,
            }),
            ..Lambda::new(params, body)
        };
        Expr::new(ExprKind::Fn(Rc::new(lambda)), span)
    }

    fn parameter(&mut self, position: usize, span: Span) -> Binder {
        let name = self.parameter_name(position);
        let info = BindingInfo::new(name, BindingKind::Local, None);
        Binder {
            binding: self.sources.bindings.add(info),
            annotation: None,
            span,
        }
    }

    fn parameter_name(&self, position: usize) -> Rc<str> {
        (self.sources.named_after.get(position))
            .map(|parameter| self.sources.bindings.get(*parameter).shared_name())
            .filter(|name| name.as_ref() != Self::IGNORED_PARAMETER)
            .unwrap_or_else(|| FunctionValueWrapper::UNNAMED_PARAMETER.into())
    }

    fn variable(binding: BindingId, span: Span) -> Expr {
        Expr::new(ExprKind::Leaf(Leaf::Var(binding)), span)
    }
}
