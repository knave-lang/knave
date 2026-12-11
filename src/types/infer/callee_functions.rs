use crate::diagnostic::Diagnostic;
use crate::types::ClosureKind;
use crate::types::checker::TypeChecker;
use crate::types::expectation::Expectation;
use crate::types::forms::CalleeFunctions;
use crate::types::function_shape::FunctionShape;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

impl CalleeFunctions for TypeChecker {
    fn expect_function(
        &mut self,
        callee: &TypedExpr,
        argument_count: usize,
    ) -> Result<FunctionShape, Diagnostic> {
        match self.unifier.shallow(&callee.ty) {
            Type::Function(_, parameters, result) => Ok(FunctionShape {
                parameters,
                result: *result,
            }),
            Type::Var(var) if self.unifier.literal_kind(var).is_none() => {
                let parameters: Vec<Type> =
                    (0..argument_count).map(|_| self.unifier.fresh()).collect();
                let result = self.unifier.fresh();
                let shape = Type::Function(
                    ClosureKind::Fn,
                    parameters.clone(),
                    Box::new(result.clone()),
                );
                self.unification()
                    .expect(Expectation::plain(&shape), &callee.ty, callee.span)?;
                Ok(FunctionShape { parameters, result })
            }
            other => Err(TypeProblems::not_a_function(
                &self.unification().describe(&other),
                callee.span,
            )),
        }
    }
}
