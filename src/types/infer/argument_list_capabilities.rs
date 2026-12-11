use super::ExpectedFunction;
use crate::core::{Expr, Lambda};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    ClosureArguments, FunctionValueWrapping, FunctionValues, GuidedChildTyping, IteratedArgument,
    IteratedArguments, ParameterSharing,
};
use crate::types::function_shape::FunctionShape;
use crate::types::passing::SharedVariables;
use crate::types::problems::MismatchContext;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

impl GuidedChildTyping for TypeChecker {
    fn type_child_guided_by(
        &mut self,
        child: &Expr,
        expected: &Type,
    ) -> Result<TypedExpr, Diagnostic> {
        self.infer_expecting(child, expected, &MismatchContext::Plain)
    }
}

impl ClosureArguments for TypeChecker {
    fn type_closure_argument(
        &mut self,
        lambda: &Lambda,
        span: Span,
        parameter: &FunctionShape,
    ) -> Result<TypedExpr, Diagnostic> {
        let expectation = ExpectedFunction {
            parameters: &parameter.parameters,
            result: &parameter.result,
            context: MismatchContext::Plain,
            written: true,
        };
        let (kind, ty) = self.infer_lambda(lambda, span, Some(expectation))?;
        Ok(TypedExpr { kind, ty, span })
    }
}

impl FunctionValues for TypeChecker {
    fn contains_box_object(&mut self, ty: &Type) -> bool {
        FunctionValueWrapping::new(self).contains_box_object(ty)
    }

    fn wrap_function_value(
        &mut self,
        parameter: &Type,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        FunctionValueWrapping::new(self).wrap_function_value(parameter, value)
    }
}

impl IteratedArguments for TypeChecker {
    fn iterate_argument(
        &mut self,
        parameter: &Type,
        site: &ArgumentSite<'_>,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        IteratedArgument::new(parameter, site).iterate_collection(self, value)
    }
}

impl ParameterSharing for TypeChecker {
    fn shared_variables(&self, parameters: &[Type]) -> SharedVariables {
        SharedVariables::of(parameters, &self.unifier, &self.declarations.traits().table)
    }
}
