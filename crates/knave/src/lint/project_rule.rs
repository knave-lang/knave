use crate::project::LintThreshold;
use crate::reader::Form;

pub struct ProjectRule {
    pub name: Form,
    pub threshold: Option<LintThreshold>,
}
