use super::TypeChecker;
use crate::types::access::FormContext;
use crate::types::component::ComponentContext;
use crate::types::group_recording::GroupRecording;
use crate::types::scheme_environment::SchemeEnvironment;

impl ComponentContext for TypeChecker {
    fn session(&mut self) -> impl FormContext {
        TypeChecker::session(self)
    }

    fn schemes(&self) -> &SchemeEnvironment {
        TypeChecker::schemes(self)
    }

    fn schemes_mut(&mut self) -> &mut SchemeEnvironment {
        TypeChecker::schemes_mut(self)
    }

    fn group_recording(&mut self) -> GroupRecording<'_> {
        TypeChecker::group_recording(self)
    }
}
