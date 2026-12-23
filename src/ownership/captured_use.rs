use super::moved_use::MovedUse;
use super::moved_value_problems::MovedValueProblems;
use super::moved_values::MoveSite;
use super::mutation::ChangedValues;
use crate::diagnostic::Diagnostic;
use crate::types::Type;

pub struct CapturedUse<'u> {
    captured: &'u str,
    is_shared_by_identity: bool,
}

impl<'u> CapturedUse<'u> {
    pub fn of(moved_use: &MovedUse<'u>, changed: &ChangedValues) -> Option<Self> {
        let MoveSite::Captured { place, .. } = moved_use.site() else {
            return None;
        };
        let used = moved_use.place();
        Some(Self {
            captured: place.written(),
            is_shared_by_identity: changed.is_changed(used.root)
                || matches!(used.root_type, Type::Function(..)),
        })
    }

    pub fn explained(&self, moved: Diagnostic) -> Diagnostic {
        if self.is_shared_by_identity {
            MovedValueProblems::only_closure_help(moved, self.captured)
        } else {
            MovedValueProblems::captured_clone_help(moved, self.captured)
        }
    }
}
