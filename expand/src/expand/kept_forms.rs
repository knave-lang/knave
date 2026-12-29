mod kept_names;

use std::rc::Rc;

use super::budget_arena::BudgetId;
use crate::core::{BindingId, Declaration, DefinitionForm};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;
pub(super) use kept_names::KeptNames;

#[derive(Default)]
pub(super) struct KeptForms {
    kept: Option<Vec<KeptForm>>,
}

pub(super) struct KeptForm {
    pub(super) writer: BudgetId,
    pub(super) form: Form,
    pub(super) definer: Definer,
}

pub(super) enum Definer {
    Kernel(DefinitionForm),
    Macro(BindingId, Vec<DeclaredByMacro>),
    FailedMacro,
}

pub(super) struct DeclaredByMacro {
    pub(super) name: Rc<str>,
    pub(super) declaration: Declaration,
}

impl KeptForm {
    pub(super) fn is_import(&self) -> bool {
        matches!(self.definer, Definer::Kernel(DefinitionForm::Use))
    }

    pub(super) fn declaring(self, names: Vec<DeclaredByMacro>) -> Self {
        let definer = match self.definer {
            Definer::Macro(binding, _) => Definer::Macro(binding, names),
            other => other,
        };
        Self { definer, ..self }
    }
}

impl KeptForms {
    pub(super) fn keeping() -> Self {
        Self {
            kept: Some(Vec::new()),
        }
    }

    pub(super) fn attempt(
        &self,
        writer: BudgetId,
        definer: Definer,
        form: &Form,
    ) -> Option<KeptForm> {
        self.kept.as_ref().map(|_| KeptForm {
            writer,
            form: form.clone(),
            definer,
        })
    }

    pub(super) fn keep(&mut self, attempt: Option<KeptForm>) {
        if let Some(kept) = &mut self.kept {
            kept.extend(attempt);
        }
    }

    pub(super) fn keep_if_first(&mut self, attempt: Option<KeptForm>) {
        let mut kept = self.kept.iter().flatten();
        let first = attempt.filter(|attempt| !kept.any(|kept| kept.writer == attempt.writer));
        self.keep(first);
    }

    pub(super) fn keep_registered<T>(
        &mut self,
        attempt: Option<KeptForm>,
        registered: &Result<T, Diagnostic>,
    ) {
        self.keep(attempt.filter(|attempt| attempt.is_import() || registered.is_err()));
    }

    pub(super) fn take(&mut self) -> Vec<KeptForm> {
        self.kept.take().unwrap_or_default()
    }
}
