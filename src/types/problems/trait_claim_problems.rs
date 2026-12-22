use crate::core::{DefinitionForm, KernelForm};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct TraitClaimProblems<'a> {
    definer: &'a str,
    trait_name: &'a str,
}

impl<'a> TraitClaimProblems<'a> {
    pub(in crate::types) fn new(definer: &'a str, trait_name: &'a str) -> Self {
        Self {
            definer,
            trait_name,
        }
    }

    pub(in crate::types) fn on_program_type(
        &self,
        name: &str,
        form: DefinitionForm,
        span: Span,
    ) -> Diagnostic {
        let trait_name = self.trait_name;
        self.not_derived(name, form, span).with_help(format!(
            "remove `{name}` from this `{}`, or list a type that Rust implements `{trait_name}` for",
            self.definer
        ))
    }

    pub(in crate::types) fn inside_another_type(
        &self,
        name: &str,
        form: DefinitionForm,
        span: Span,
    ) -> Diagnostic {
        let trait_name = self.trait_name;
        self.not_derived(name, form, span)
            .with_help(format!(
                "remove the type that holds `{name}` from this `{}`",
                self.definer
            ))
            .with_help(format!(
                "if Rust implements `{trait_name}` whatever type is in place of `{name}`, \
                 write a type parameter there, as in `(where (a) (vec a))`"
            ))
    }

    fn not_derived(&self, name: &str, form: DefinitionForm, span: Span) -> Diagnostic {
        let trait_name = self.trait_name;
        let form_name = KernelForm::Definition(form).name();
        Diagnostic::error(
            DiagnosticCode::TRAIT_CLAIM_ON_PROGRAM_TYPE,
            format!("`{name}` does not derive `{trait_name}`"),
            Label::new(
                span,
                format!("this {form_name} does not derive `{trait_name}`"),
            ),
        )
    }
}
