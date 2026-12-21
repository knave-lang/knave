mod problem_report;
mod type_note_scope;

pub use problem_report::ProblemReport;
pub use type_note_scope::TypeNoteScope;

#[derive(Default)]
pub struct Reports {
    pub problems: ProblemReport,
    pub type_note: bool,
}
