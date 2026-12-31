use super::moved_use::MovedUse;
use super::moved_values::MoveSite;
use super::mutation::ChangedValues;
use super::taken_whole::TakenWhole;
use crate::diagnostic::Diagnostic;
use crate::types::Type;
use captured_use_problems::CapturedUseProblems;

mod captured_use_problems;

pub struct CapturedUse<'u> {
    captured: &'u str,
    whole: Option<&'u TakenWhole>,
    is_shared_by_identity: bool,
}

impl<'u> CapturedUse<'u> {
    pub fn of(moved_use: &MovedUse<'u>, changed: &ChangedValues) -> Option<Self> {
        let MoveSite::Captured { place, whole, .. } = moved_use.site() else {
            return None;
        };
        let used = moved_use.place();
        Some(Self {
            captured: place.written(),
            whole: whole.as_ref(),
            is_shared_by_identity: changed.is_changed(used.root)
                || matches!(used.root_type, Type::Function(..)),
        })
    }

    pub fn explained(&self, moved: Diagnostic) -> Diagnostic {
        let noted = self.noted(moved);
        if self.is_shared_by_identity {
            CapturedUseProblems::only_closure_help(noted, self.taken())
        } else {
            CapturedUseProblems::clone_help(noted, self.captured)
        }
    }

    fn noted(&self, moved: Diagnostic) -> Diagnostic {
        let noted = CapturedUseProblems::capture_note(moved, self.captured, self.taken());
        match self.whole {
            Some(whole) => CapturedUseProblems::undivided_note(noted, &whole.type_name),
            None => noted,
        }
    }

    fn taken(&self) -> &'u str {
        self.whole
            .map_or(self.captured, |whole| whole.place.written())
    }
}
