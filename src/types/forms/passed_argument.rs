use super::{ArgumentListTyping, CalleeParameterFacts, CalleePassings};
use crate::core::{Expr, ExprKind};
use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::expectation::Expectation;
use crate::types::function_shape::FunctionShape;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct PassedArgument<'a> {
    parameter: &'a Type,
    argument: &'a Expr,
    site: ArgumentSite<'a>,
}

impl<'a> PassedArgument<'a> {
    pub(super) fn new(parameter: &'a Type, argument: &'a Expr, site: ArgumentSite<'a>) -> Self {
        Self {
            parameter,
            argument,
            site,
        }
    }

    pub(super) fn infer<C: ArgumentListTyping>(
        &self,
        context: &mut C,
    ) -> Result<TypedExpr, Diagnostic> {
        let parameter = self.parameter;
        let argument = self.argument;
        let ExprKind::Fn(lambda) = argument.kind() else {
            let expected = parameter.clone().without_reference();
            let value = if context.contains_box_object(&expected) {
                context.type_child_guided_by(argument, &Expectation::plain(&expected))?
            } else {
                context.type_child(argument)?
            };
            let value = if self.declares_a_function(context) {
                context.copy_bound_function(value)
            } else {
                value
            };
            let value = context.wrap_function_value(parameter, value)?;
            return context.iterate_argument(parameter, &self.site, value);
        };
        match context.shallow(parameter) {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                let shape = FunctionShape {
                    parameters,
                    result: *result,
                };
                context.type_closure_argument(lambda, argument.span(), &shape)
            }
            _ => context.type_child(argument),
        }
    }

    fn declares_a_function(&self, context: &impl CalleeParameterFacts) -> bool {
        matches!(self.parameter, Type::Function(..))
            && match self.site.callee.map(|callee| &callee.kind) {
                Some(TypedExprKind::Leaf(TypedLeaf::Global(function, _))) => {
                    context.written_at(*function, self.site.position)
                }
                _ => true,
            }
    }

    pub(super) fn pass<C: CalleePassings>(
        &self,
        context: &mut C,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        context.pass_call_argument(&self.site, self.parameter, value)
    }
}
