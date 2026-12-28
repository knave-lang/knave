use crate::types::passing::ParameterCallRequest;
use crate::types::pending_mode_check::PendingModeCheck;

pub(in crate::types) trait DeferredCallChecks {
    fn check_mode_later(&mut self, check: PendingModeCheck);
    fn label_parameter_call_later(&mut self, request: ParameterCallRequest);
}
