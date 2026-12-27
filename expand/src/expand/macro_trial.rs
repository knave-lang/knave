use super::Expander;
use super::expansion::Expansion;
use super::expansion_limit::ExpansionLimit;
use super::state_before_trial::StateBeforeTrial;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub(super) struct MacroTrial<'e, 'x> {
    expander: &'e mut Expander<'x>,
    binding: BindingId,
}

impl<'e, 'x> MacroTrial<'e, 'x> {
    pub(super) fn new(expander: &'e mut Expander<'x>, binding: BindingId) -> Self {
        Self { expander, binding }
    }

    pub(super) fn value_expansion(self, form: Form) -> Result<Option<Form>, Diagnostic> {
        let call_site = form.span();
        let before = StateBeforeTrial::keeping_lowered_definitions(self.expander);
        let expansion = self.expander.run_macro(self.binding, form, None);
        before.restore_problems(self.expander);
        match expansion {
            Ok(output) => {
                let placed = self
                    .expander
                    .place_expansion(self.binding, call_site, output);
                Ok(Some(placed))
            }
            Err(failure) if ExpansionLimit::stopped(&failure) => Err(failure),
            Err(_) => Ok(None),
        }
    }

    pub(super) fn discarded_expansion(self, form: Form) -> Result<Expansion, Diagnostic> {
        let before = StateBeforeTrial::keeping_lowered_definitions(self.expander);
        let expansion = self.expander.run_macro(self.binding, form, None);
        before.restore(self.expander);
        expansion
    }
}
