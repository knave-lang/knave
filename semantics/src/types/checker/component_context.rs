use super::TypeChecker;
use crate::core::BindingId;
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

    fn enter_member(&mut self, member: BindingId) {
        let copies = &mut self.collected.copies;
        copies.calls.enter(copies.copied.key_of(member));
        let reads = self.deferred.open_annotations.reads_mut();
        (reads.possibly_private_mut()).enter_member(copies.copied.reader_of(member));
    }
}
