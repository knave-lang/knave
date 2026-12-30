use super::forms_text::FormsText;
use super::module_text::ModuleText;
use crate::cli::evaluation_output::EvaluationOutput;

pub struct EvaluationInputs<'a> {
    pub module: &'a ModuleText,
    pub forms: &'a FormsText,
    pub output: &'a dyn EvaluationOutput,
}
