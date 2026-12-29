use crate::core::BindingArena;
use crate::ownership::function_value::{FunctionParts, FunctionValue};
use crate::ownership::parameter_adjustments::{Adjustment, ParameterAdjustments};
use crate::source::Span;
use crate::types::{FunctionValueWrapper, Type, TypedExpr};

pub(super) enum FunctionFit {
    Exact,
    Wrapped(Vec<Adjustment>),
    Mismatch(usize),
}

pub(super) struct MatchedFunction {
    function: FunctionValue,
    expected: Type,
    fit: FunctionFit,
}

impl MatchedFunction {
    pub(super) fn of(
        function: FunctionValue,
        expected: &Type,
        adjustments: &ParameterAdjustments,
    ) -> Option<Self> {
        let lent = adjustments.with_lent_views(expected)?;
        Self::of_owned_views(function, &lent, adjustments)
    }

    pub(super) fn of_owned_views(
        function: FunctionValue,
        expected: &Type,
        adjustments: &ParameterAdjustments,
    ) -> Option<Self> {
        expected.parameters()?;
        Some(Self {
            fit: Self::fit_of(&function, expected, adjustments),
            function,
            expected: expected.clone(),
        })
    }

    fn fit_of(
        function: &FunctionValue,
        expected: &Type,
        adjustments: &ParameterAdjustments,
    ) -> FunctionFit {
        let parameters = expected.parameters().unwrap_or_default();
        match adjustments.of_each(parameters, function.parts().parameters()) {
            Err(parameter) => FunctionFit::Mismatch(parameter),
            Ok(each) if function.needs_wrapper(expected, &each) => FunctionFit::Wrapped(each),
            Ok(_) => FunctionFit::Exact,
        }
    }

    pub(super) fn fit(&self) -> &FunctionFit {
        &self.fit
    }

    pub(super) fn parts(&self) -> &FunctionParts {
        self.function.parts()
    }

    pub(super) fn expected(&self) -> &Type {
        &self.expected
    }

    pub(super) fn reports_mismatch(&self) -> bool {
        self.function.reports_mismatch()
    }

    pub(super) fn wrapped(
        &self,
        adjustments: &[Adjustment],
        bindings: &mut BindingArena,
        span: Span,
    ) -> TypedExpr {
        let Type::Function(_, parameters, result) = &self.expected else {
            unreachable!("a wrapped function has a function type")
        };
        let parts = self.parts();
        let mut prepared = FunctionValueWrapper::new(bindings).prepare(
            parameters,
            parts.value(span),
            parts.binding(),
        );
        for (argument, adjustment) in prepared.arguments.iter_mut().zip(adjustments) {
            argument.borrow = adjustment.borrow();
        }
        prepared.finish(result, parts.result())
    }
}
