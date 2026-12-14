use std::rc::Rc;

use crate::core::{BindingArena, BindingId, CoreModule, Expr, ExprKind, ItemKind, Lambda, Leaf};
use crate::expand::Program;
use crate::source::Span;

pub struct ParameterCall {
    pub span: Span,
    pub arguments: usize,
    pub parameter: Rc<str>,
    pub shadows_function: bool,
}

struct CallSite {
    span: Span,
    arguments: usize,
}

pub(in crate::types) struct CalledParameters<'m> {
    program: &'m Program,
    bindings: &'m BindingArena,
}

impl<'m> CalledParameters<'m> {
    pub(in crate::types) fn new(program: &'m Program, bindings: &'m BindingArena) -> Self {
        Self { program, bindings }
    }

    pub(in crate::types) fn function_name(&self, function: BindingId) -> &'m str {
        self.bindings.get(function).name()
    }

    pub(in crate::types) fn first_call_of(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<ParameterCall> {
        let lambda = self.definition(function)?;
        let param = lambda.params.get(position)?;
        let site = Self::first_call(lambda.body.expressions(), param.binding)?;
        let parameter: Rc<str> = self.bindings.get(param.binding).name().into();
        Some(ParameterCall {
            span: site.span,
            arguments: site.arguments,
            shadows_function: self.shadows_function(param.binding),
            parameter,
        })
    }

    fn definition(&self, function: BindingId) -> Option<&'m Lambda> {
        self.program.modules.iter().find_map(|module| {
            Self::functions(module)
                .find(|(binding, _)| *binding == function)
                .map(|(_, lambda)| lambda)
        })
    }

    fn shadows_function(&self, parameter: BindingId) -> bool {
        let program = self.program;
        program
            .shadowed_names
            .shadowed_by(parameter)
            .and_then(|binding| {
                program
                    .pending_definitions
                    .value_of(&program.modules, binding)
            })
            .is_some_and(|value| matches!(value.kind(), ExprKind::Fn(_)))
    }

    fn functions(module: &CoreModule) -> impl Iterator<Item = (BindingId, &Lambda)> {
        module.items.iter().filter_map(|item| match &item.kind {
            ItemKind::Def(binding, value) => match value.kind() {
                ExprKind::Fn(lambda) => Some((*binding, lambda.as_ref())),
                _ => None,
            },
            _ => None,
        })
    }

    fn first_call<'a>(
        mut expressions: impl Iterator<Item = &'a Expr>,
        parameter: BindingId,
    ) -> Option<CallSite> {
        expressions.find_map(|expr| Self::call_within(expr, parameter))
    }

    fn call_within(expr: &Expr, parameter: BindingId) -> Option<CallSite> {
        match Self::arguments_of_call(expr, parameter) {
            Some(arguments) => Some(CallSite {
                span: expr.span(),
                arguments,
            }),
            None => Self::first_call(expr.children().into_iter(), parameter),
        }
    }

    fn arguments_of_call(expr: &Expr, parameter: BindingId) -> Option<usize> {
        match expr.kind() {
            ExprKind::Call(callee, arguments) if matches!(callee.kind(), ExprKind::Leaf(Leaf::Var(binding)) if *binding == parameter) => {
                Some(arguments.len())
            }
            _ => None,
        }
    }
}
