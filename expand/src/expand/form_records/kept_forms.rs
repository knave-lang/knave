mod kept_names;

use std::rc::Rc;

use crate::core::{BindingId, Declaration, DefinitionForm};
use crate::diagnostic::Diagnostic;
use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;
pub(in crate::expand) use kept_names::KeptNames;

#[derive(Default)]
pub(in crate::expand) struct KeptForms {
    kept: Option<Vec<KeptForm>>,
}

pub(in crate::expand) struct KeptForm {
    pub(in crate::expand) writer: BudgetId,
    pub(in crate::expand) form: Form,
    pub(in crate::expand) definer: Definer,
}

pub(in crate::expand) enum Definer {
    Kernel(DefinitionForm),
    Macro(BindingId, Vec<DeclaredByMacro>),
    FailedMacro,
}

pub(in crate::expand) struct DeclaredByMacro {
    pub(in crate::expand) name: Rc<str>,
    pub(in crate::expand) declaration: Declaration,
}

impl KeptForm {
    pub(in crate::expand) fn is_import(&self) -> bool {
        matches!(self.definer, Definer::Kernel(DefinitionForm::Use))
    }

    pub(in crate::expand) fn declaring(self, names: Vec<DeclaredByMacro>) -> Self {
        let definer = match self.definer {
            Definer::Macro(binding, _) => Definer::Macro(binding, names),
            other => other,
        };
        Self { definer, ..self }
    }
}

impl KeptForms {
    pub(in crate::expand) fn keeping() -> Self {
        Self {
            kept: Some(Vec::new()),
        }
    }

    pub(in crate::expand) fn attempt(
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

    pub(in crate::expand) fn keep(&mut self, attempt: Option<KeptForm>) {
        if let Some(kept) = &mut self.kept {
            kept.extend(attempt);
        }
    }

    pub(in crate::expand) fn keep_if_first(&mut self, attempt: Option<KeptForm>) {
        let mut kept = self.kept.iter().flatten();
        let first = attempt.filter(|attempt| !kept.any(|kept| kept.writer == attempt.writer));
        self.keep(first);
    }

    pub(in crate::expand) fn keep_registered<T>(
        &mut self,
        attempt: Option<KeptForm>,
        registered: &Result<T, Diagnostic>,
    ) {
        self.keep(attempt.filter(|attempt| attempt.is_import() || registered.is_err()));
    }

    pub(in crate::expand) fn take(&mut self) -> Vec<KeptForm> {
        self.kept.take().unwrap_or_default()
    }
}
