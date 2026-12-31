use super::Expander;
use super::mismatch_help::MismatchHelpForm;
use super::text_view::TextViewForm;
use crate::core::{CoreModule, DefinitionForm};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub(super) struct RowForm<'e, 'x, 'f> {
    expander: &'e mut Expander<'x>,
    definition: DefinitionForm,
    form: &'f Form,
}

impl<'e, 'x, 'f> RowForm<'e, 'x, 'f> {
    pub(super) fn new(
        expander: &'e mut Expander<'x>,
        definition: DefinitionForm,
        form: &'f Form,
    ) -> Self {
        Self {
            expander,
            definition,
            form,
        }
    }

    pub(super) fn lower(self, core: &mut CoreModule) -> Result<(), Diagnostic> {
        match self.definition {
            DefinitionForm::MismatchHelp => {
                MismatchHelpForm::new(self.expander, self.form).lower(core)
            }
            DefinitionForm::TextView => TextViewForm::new(self.expander, self.form).lower(core),
            _ => unreachable!("only a row form is pending as a row"),
        }
    }
}
