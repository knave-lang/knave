use std::rc::Rc;

use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;

#[derive(Default)]
pub(in crate::expand) struct WrittenNotes {
    kept: Option<Vec<WrittenNote>>,
}

pub(in crate::expand) struct WrittenNote {
    pub(in crate::expand) writer: BudgetId,
    pub(in crate::expand) key: Rc<str>,
    pub(in crate::expand) note: Form,
}

impl WrittenNotes {
    pub(in crate::expand) fn keeping() -> Self {
        Self {
            kept: Some(Vec::new()),
        }
    }

    pub(in crate::expand) fn add(&mut self, writer: BudgetId, key: &str, note: &Form) {
        if let Some(kept) = &mut self.kept {
            kept.push(WrittenNote {
                writer,
                key: key.into(),
                note: note.clone(),
            });
        }
    }

    pub(in crate::expand) fn take(&mut self) -> Vec<WrittenNote> {
        self.kept.take().unwrap_or_default()
    }
}
