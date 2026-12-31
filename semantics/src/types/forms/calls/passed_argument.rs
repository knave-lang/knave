use crate::core::{Expr, ExprKind, Lambda};
use crate::diagnostic::Diagnostic;
use crate::types::body::{Expectation, ExpectedOrigin};
use crate::types::collections::ArgumentSite;
use crate::types::facts::BuiltinFunctions;
use crate::types::forms::{ArgumentListTyping, CalleePassings, CalleeTexts, ExpectedFunction};
use crate::types::problems::MismatchContext;
use crate::types::signatures::WrittenExtent;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedExpr};

pub(in crate::types::forms) struct PassedArgument<'a> {
    parameter: &'a Type,
    argument: &'a Expr,
    site: ArgumentSite<'a>,
    written: Option<WrittenExtent>,
}

impl<'a> PassedArgument<'a> {
    pub(in crate::types::forms) fn new(
        parameter: &'a Type,
        argument: &'a Expr,
        site: ArgumentSite<'a>,
    ) -> Self {
        Self {
            parameter,
            argument,
            site,
            written: None,
        }
    }

    pub(in crate::types::forms) fn written(self, written: Option<WrittenExtent>) -> Self {
        Self { written, ..self }
    }

    pub(in crate::types::forms) fn infer<C: ArgumentListTyping>(
        &self,
        context: &mut C,
    ) -> Result<TypedExpr, Diagnostic> {
        match self.argument.kind() {
            ExprKind::Fn(lambda) => self.infer_closure(context, lambda),
            _ => self.infer_value(context),
        }
    }

    fn infer_closure<C: ArgumentListTyping>(
        &self,
        context: &mut C,
        lambda: &Lambda,
    ) -> Result<TypedExpr, Diagnostic> {
        match context.shallow(self.parameter) {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                let expected = ExpectedFunction {
                    parameters: &parameters,
                    result: &result,
                    context: MismatchContext::Plain,
                    origin: ExpectedOrigin::CalleeParameter,
                    extent_of_parts: self.written_extent(context).of_parts(self.parameter),
                };
                context.type_closure_argument(lambda, self.argument.span(), expected)
            }
            _ => context.type_child(self.argument),
        }
    }

    fn infer_value<C: ArgumentListTyping>(&self, context: &mut C) -> Result<TypedExpr, Diagnostic> {
        let value = self.type_value(context)?;
        let value = BuiltinFunctions::fit_parameter(value, &context.shallow(self.parameter));
        let value = if self.writes_a_function(context) {
            context.copy_bound_function(value)
        } else {
            value
        };
        let value = context.wrap_function_value(self.parameter, value)?;
        context.iterate_argument(self.parameter, &self.site, value)
    }

    fn type_value<C: ArgumentListTyping>(&self, context: &mut C) -> Result<TypedExpr, Diagnostic> {
        let expected = self.parameter.referent().clone();
        if context.contains_box_object(&expected) {
            context.type_child_guided_by(self.argument, &Expectation::plain(&expected))
        } else {
            context.type_child(self.argument)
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

    pub(in crate::types::forms) fn pass<C: CalleePassings>(
        &self,
        context: &mut C,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        context.pass_call_argument(&self.site, self.parameter, value)
    }
}
