use crate::core::BindingId;
use crate::types::access::FormContext;
use crate::types::group_recording::GroupRecording;
use crate::types::scheme_environment::SchemeEnvironment;

pub(in crate::types) trait ComponentContext {
    fn session(&mut self) -> impl FormContext;
    fn schemes(&self) -> &SchemeEnvironment;
    fn schemes_mut(&mut self) -> &mut SchemeEnvironment;
    fn group_recording(&mut self) -> GroupRecording<'_>;
    fn enter_member(&mut self, member: BindingId);
}
