use crate::diagnostic::Diagnostic;

pub struct CapturedUseProblems;

impl CapturedUseProblems {
    pub fn clone_help(diagnostic: Diagnostic, name: &str) -> Diagnostic {
        diagnostic.with_help(format!(
            "bind `(clone {name})` to a local before the closure, and read that local in the closure"
        ))
    }

    pub fn only_closure_help(diagnostic: Diagnostic, name: &str) -> Diagnostic {
        diagnostic.with_help(format!("use `{name}` in only one closure"))
    }

    pub fn capture_note(diagnostic: Diagnostic, used: &str, taken: &str) -> Diagnostic {
        diagnostic.with_note(format!(
            "the closure that uses `{used}` first leaves the block or function that makes it, so it takes `{taken}` when it is made"
        ))
    }

    pub fn undivided_note(diagnostic: Diagnostic, type_name: &str) -> Diagnostic {
        diagnostic.with_note(format!(
            "`{type_name}` has a destructor, so no part can move out of a value of it, and the closure takes the whole value"
        ))
    }
}
