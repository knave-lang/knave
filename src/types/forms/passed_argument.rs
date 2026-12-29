use super::{ArgumentListTyping, CalleePassings, CalleeTexts, ExpectedFunction};
use crate::core::{Expr, ExprKind};
use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::expectation::Expectation;
use crate::types::problems::MismatchContext;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedExpr};
use crate::types::written_parameters::WrittenExtent;

pub(super) struct PassedArgument<'a> {
    parameter: &'a Type,
    argument: &'a Expr,
    site: ArgumentSite<'a>,
    written: Option<WrittenExtent>,
}

impl<'a> PassedArgument<'a> {
    pub(super) fn new(parameter: &'a Type, argument: &'a Expr, site: ArgumentSite<'a>) -> Self {
        Self {
            parameter,
            argument,
            site,
            written: None,
        }
    }

    pub(super) fn written(self, written: Option<WrittenExtent>) -> Self {
        Self { written, ..self }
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
            let value = if self.writes_a_function(context) {
                context.copy_bound_function(value)
            } else {
                value
            };
            let value = context.wrap_function_value(parameter, value)?;
            return context.iterate_argument(parameter, &self.site, value);
        };
        match context.shallow(parameter) {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                let expected = ExpectedFunction {
                    parameters: &parameters,
                    result: &result,
                    context: MismatchContext::Plain,
                    written: true,
                    written_parts: self.written_extent(context).of_parts(parameter),
                };
                context.type_closure_argument(lambda, argument.span(), expected)
            }
            _ => context.type_child(argument),
        }
    }

    fn writes_a_function(&self, context: &impl CalleeTexts) -> bool {
        self.written_extent(context).writes_function(self.parameter)
            || self.callee_annotates_a_function(context)
    }

    fn callee_annotates_a_function(&self, context: &impl CalleeTexts) -> bool {
        self.site
            .callee
            .is_some_and(|callee| context.annotates_function(callee, self.site.position))
    }

    fn written_extent(&self, context: &impl CalleeTexts) -> WrittenExtent {
        match (self.written, self.site.callee) {
            (Some(written), _) => written,
            (None, Some(callee)) => context.written_parameter(callee, self.site.position),
            (None, None) => WrittenExtent::Nowhere,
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
