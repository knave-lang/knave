use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::{
    CheckRun, DefinitionGraph, DroppedInlineSchemes, FormResult, FormResults, LearnedFacts,
    RunRules,
};

pub struct FormResultsCheck;

impl FormResultsCheck {
    pub fn check(program: &Program, printer: BindingId) -> Result<Vec<FormResult>, Diagnostics> {
        let checked = CheckRun::new(program, &DefinitionGraph::of(program), RunRules::default())
            .check::<DroppedInlineSchemes>(&LearnedFacts::default())
            .map_err(|refused| Self::errors_only(refused.diagnostics))?;
        Ok(FormResults::of(&checked.program, printer))
    }

    fn errors_only(mut diagnostics: Diagnostics) -> Diagnostics {
        diagnostics.retain(|diagnostic| diagnostic.severity().is_error());
        diagnostics
    }
}
