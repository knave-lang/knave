use rustc_hash::FxHashSet;

use super::format_problems::FormatProblems;
use super::missed_module::MissedModule;
use super::shape_reader::ModuleLookup;
use super::use_form::UseForm;
use crate::diagnostic::Diagnostics;
use crate::reader::Form;

#[derive(Default)]
pub struct MissingModuleWarnings {
    warned_modules: FxHashSet<MissedModule>,
}

impl MissingModuleWarnings {
    pub fn warnings_for(&mut self, forms: &[Form], lookup: &ModuleLookup) -> Diagnostics {
        let mut warnings = Diagnostics::default();
        for use_form in forms.iter().filter_map(UseForm::of) {
            self.warn_once_if_missing(&use_form, lookup, &mut warnings);
        }
        warnings
    }

    fn warn_once_if_missing(
        &mut self,
        use_form: &UseForm,
        lookup: &ModuleLookup,
        warnings: &mut Diagnostics,
    ) {
        let Some(missed) = lookup.missed_module(&use_form.module) else {
            return;
        };
        if self.warned_modules.insert(missed) {
            warnings.push(FormatProblems::unknown_shape_module(use_form));
        }
    }
}
