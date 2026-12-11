use super::parameter_call_request::ParameterCallRequest;
use super::parameter_call_search::CalledParameters;
use crate::diagnostic::Diagnostic;
use crate::types::problems::TypeProblems;

pub(in crate::types) struct ParameterCallLabels<'m> {
    calls: CalledParameters<'m>,
}

impl<'m> ParameterCallLabels<'m> {
    pub(in crate::types) fn new(calls: CalledParameters<'m>) -> Self {
        Self { calls }
    }

    pub(in crate::types) fn label(
        &self,
        requests: &[ParameterCallRequest],
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        let Some(request) = requests
            .iter()
            .find(|request| request.explains(&diagnostic))
        else {
            return diagnostic;
        };
        let Some(call) = self.calls.first_call_of(request.callee, request.position) else {
            return diagnostic;
        };
        TypeProblems::parameter_call(diagnostic, self.calls.function_name(request.callee), &call)
    }
}
