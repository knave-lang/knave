use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::closures::CalledClosure;
use crate::types::{PassedCall, TemplateBorrows, TypedExpr, TypedExprKind, TypedLambda};

pub struct NestedLambdas<'e, 't> {
    parent: &'e TypedExpr,
    templates: &'t TemplateBorrows,
}

impl<'e, 't> NestedLambdas<'e, 't> {
    pub fn inside(parent: &'e TypedExpr, templates: &'t TemplateBorrows) -> Self {
        Self { parent, templates }
    }

    pub fn with_owners(&self) -> Vec<(&'e TypedLambda, ParameterOwner)> {
        self.parent
            .children()
            .into_iter()
            .flat_map(|child| self.lambdas_in(child))
            .collect()
    }

    fn lambdas_in(&self, child: &'e TypedExpr) -> Vec<(&'e TypedLambda, ParameterOwner)> {
        let nested = NestedLambdas::inside(child, self.templates).with_owners();
        match &child.kind {
            TypedExprKind::Fn(lambda) => {
                let own = (lambda.as_ref(), self.owner_of(lambda));
                std::iter::once(own).chain(nested).collect()
            }
            _ => nested,
        }
    }

    fn owner_of(&self, lambda: &TypedLambda) -> ParameterOwner {
        let Some(call) = PassedCall::of(self.parent) else {
            return ParameterOwner::Closure;
        };
        if Self::is_of(call.callee, lambda) {
            ParameterOwner::Loop
        } else if self.is_inlined_by(call, lambda) {
            ParameterOwner::Template
        } else {
            ParameterOwner::Closure
        }
    }

    fn is_inlined_by(&self, call: PassedCall<'e>, lambda: &TypedLambda) -> bool {
        (call.arguments.iter())
            .position(|argument| Self::is_of(&argument.value, lambda))
            .is_some_and(|position| {
                (self.templates).read_template(call.callee, false, |parsed, _| {
                    (parsed.called_arguments(position))
                        .is_some_and(|passed| CalledClosure::new(lambda, passed.len()).is_inlined())
                })
            })
    }

    fn is_of(value: &TypedExpr, lambda: &TypedLambda) -> bool {
        matches!(&value.kind, TypedExprKind::Fn(own) if std::ptr::eq(own.as_ref(), lambda))
    }
}
