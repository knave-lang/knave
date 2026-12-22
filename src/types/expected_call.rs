use super::forms::UnknownResolution;
use super::ty::Type;

pub(super) struct ExpectedCall<'a> {
    pub(super) parameters: &'a [Type],
    pub(super) result: Option<&'a Type>,
}

impl<'a> ExpectedCall<'a> {
    pub(super) fn of_any_result(parameters: &'a [Type]) -> Self {
        Self {
            parameters,
            result: None,
        }
    }

    pub(super) fn expects_borrow(&self, context: &impl UnknownResolution) -> bool {
        self.result
            .is_some_and(|result| context.resolve(result).is_reference())
    }
}
