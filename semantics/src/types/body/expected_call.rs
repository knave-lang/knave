use super::recur_target::RecurTarget;
use crate::types::forms::UnknownResolution;
use crate::types::signatures::WrittenExtent;
use crate::types::ty::Type;

pub(in crate::types) struct ExpectedCall<'a> {
    parameters: &'a [Type],
    result: Option<&'a Type>,
    written: Option<&'a [WrittenExtent]>,
}

impl<'a> ExpectedCall<'a> {
    pub(in crate::types) fn of_result(parameters: &'a [Type], result: Option<&'a Type>) -> Self {
        Self {
            parameters,
            result,
            written: None,
        }
    }

    pub(in crate::types) fn of_recur(target: &'a RecurTarget) -> Self {
        Self {
            parameters: &target.parameters,
            result: None,
            written: Some(&target.written),
        }
    }

    pub(in crate::types) fn written_at(&self, position: usize) -> Option<WrittenExtent> {
        self.written.map(|written| written[position])
    }

    pub(in crate::types) fn parameters(&self) -> &'a [Type] {
        self.parameters
    }

    pub(in crate::types) fn expects_borrow(&self, context: &impl UnknownResolution) -> bool {
        self.result
            .is_some_and(|result| context.resolve(result).is_reference())
    }
}
