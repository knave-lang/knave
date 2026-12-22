use super::forms::UnknownResolution;
use super::ty::Type;

pub(super) struct ExpectedCall<'a> {
    parameters: &'a [Type],
    result: Option<&'a Type>,
}

impl<'a> ExpectedCall<'a> {
    pub(super) fn of_result(parameters: &'a [Type], result: Option<&'a Type>) -> Self {
        Self { parameters, result }
    }

    pub(super) fn of_any_result(parameters: &'a [Type]) -> Self {
        Self::of_result(parameters, None)
    }

    pub(super) fn parameters(&self) -> &'a [Type] {
        self.parameters
    }

    pub(super) fn expects_borrow(&self, context: &impl UnknownResolution) -> bool {
        self.result
            .is_some_and(|result| context.resolve(result).is_reference())
    }
}
