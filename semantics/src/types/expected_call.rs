use super::forms::UnknownResolution;
use super::recur_target::RecurTarget;
use super::ty::Type;
use super::written_parameters::WrittenExtent;

pub(super) struct ExpectedCall<'a> {
    parameters: &'a [Type],
    result: Option<&'a Type>,
    written: Option<&'a [WrittenExtent]>,
}

impl<'a> ExpectedCall<'a> {
    pub(super) fn of_result(parameters: &'a [Type], result: Option<&'a Type>) -> Self {
        Self {
            parameters,
            result,
            written: None,
        }
    }

    pub(super) fn of_recur(target: &'a RecurTarget) -> Self {
        Self {
            parameters: &target.parameters,
            result: None,
            written: Some(&target.written),
        }
    }

    pub(super) fn written_at(&self, position: usize) -> Option<WrittenExtent> {
        self.written.map(|written| written[position])
    }

    pub(super) fn parameters(&self) -> &'a [Type] {
        self.parameters
    }

    pub(super) fn expects_borrow(&self, context: &impl UnknownResolution) -> bool {
        self.result
            .is_some_and(|result| context.resolve(result).is_reference())
    }
}
