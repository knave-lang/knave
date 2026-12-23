use crate::core::{Expr, Lambda};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::source::Span;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    ClosureArguments, ClosureLiteral, CopiedOption, CopiedOptions, CopyValues, ExpectedFunction,
    ExpressionForm, FunctionValueWrapping, FunctionValues, IteratedArgument, IteratedArguments,
    MismatchReports, ParameterSharing,
};
use crate::types::function_shape::FunctionShape;
use crate::types::passing::SharedVariables;
use crate::types::problems::MismatchContext;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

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
        ClosureLiteral::new(lambda, span, Some(expectation)).type_against(self, None)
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

impl MismatchReports for TypeChecker {
    fn continue_after(&mut self, diagnostic: Diagnostic) -> Result<(), Diagnostic> {
        let is_mismatch = diagnostic.code() == Some(&DiagnosticCode::MISMATCHED_TYPES);
        if !(is_mismatch && self.schemes.mode.is_trial()) {
            return Err(diagnostic);
        }
        self.reports.diagnostics.push(diagnostic);
        Ok(())
    }

    fn result_after(&mut self, arguments: &[Expr], result: Type) -> Type {
        let is_refused = |argument: &Expr| {
            (self.reports.diagnostics.in_source_order().into_iter())
                .any(|error| error.primary().span() == argument.span())
        };
        if self.schemes.mode.is_trial() && arguments.iter().any(is_refused) {
            self.unifier.fresh()
        } else {
            result
        }
    }
}

impl CopiedOptions for TypeChecker {
    fn returned_parameter_positions(&self, arguments: &[Expr]) -> &[usize] {
        (self.scope.frame()).map_or(&[], |frame| frame.returned_parameter_positions(arguments))
    }

    fn default_beside_lent_copy(
        &self,
        parameters: &[Type],
        position: usize,
        option: &TypedExpr,
    ) -> Option<usize> {
        CopiedOption::of(self, option)?.default_position(self, parameters, position)
    }

    fn copy_out_if_allowed_beside(
        &mut self,
        default: &TypedExpr,
        option: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        match CopiedOption::of(self, &option) {
            Some(copied) if copied.copies_beside(self, default) => copied.copy_out(self, option),
            _ => Ok(option),
        }
    }
}

impl CopyValues for TypeChecker {
    fn holds_copy_value(&self, value: &Type) -> bool {
        self.passing_facts().holds_copy_value(value)
    }
}

impl ParameterSharing for TypeChecker {
    fn shared_variables(&self, parameters: &[Type]) -> SharedVariables {
        SharedVariables::of(parameters, &self.unifier, &self.declarations.traits().table)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::{
        TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedProgram, TypedSource,
    };

    struct ClosureArgumentSource {
        program: TypedProgram,
    }

    impl ClosureArgumentSource {
        const PASSED_CLOSURE: &str = "(type apply (fn ((fn ((ref i64)) i64) (ref i64)) i64))
(defn apply (f n) (f n))

(defn main ()
  (local n 4)
  (println (apply (fn (m) (+ m 1)) (ref n))))";

        fn new() -> Self {
            Self {
                program: TypedSource::expand(Self::PASSED_CLOSURE).typed(),
            }
        }

        fn parameter(&self, name: &str) -> &TypedBinder {
            self.program
                .entry_module()
                .definitions
                .iter()
                .flat_map(|definition| Self::closures_within(&definition.value))
                .flat_map(|closure| &closure.params)
                .find(|parameter| self.program.bindings.get(parameter.binding).name() == name)
                .unwrap_or_else(|| panic!("a closure takes the parameter `{name}`"))
        }

        fn closures_within(value: &TypedExpr) -> Vec<&TypedLambda> {
            let nested = value.children().into_iter().flat_map(Self::closures_within);
            match &value.kind {
                TypedExprKind::Fn(lambda) => {
                    std::iter::once(lambda.as_ref()).chain(nested).collect()
                }
                _ => nested.collect(),
            }
        }
    }

    #[test]
    fn a_closure_argument_parameter_is_written_by_the_callee_signature() {
        let source = ClosureArgumentSource::new();

        let parameter = source.parameter("m");

        assert!(parameter.annotated);
    }
}
