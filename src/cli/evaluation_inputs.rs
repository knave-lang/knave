use super::evaluation_output::EvaluationOutput;
use super::forms_text::FormsText;
use super::module_text::ModuleText;

pub struct EvaluationInputs<'a> {
    pub module: &'a ModuleText,
    pub forms: &'a FormsText,
    pub output: &'a dyn EvaluationOutput,
}
