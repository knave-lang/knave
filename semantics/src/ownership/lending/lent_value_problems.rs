use crate::diagnostic::{Help, Suggestion};

pub struct LentValueProblems;

impl LentValueProblems {
    pub fn borrow_help(lent: &str, function: &str, edit: Suggestion) -> Help {
        Help::new(format!(
            "write the type of `{lent}` as a borrow, because every function that `{function}` passes it to can borrow it"
        ))
        .with_suggestion(edit)
    }
}
